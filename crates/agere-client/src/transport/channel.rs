//! Vendor-neutral ATP transport trait, in-process duplex channel, and local `--connect` stream.

use std::fmt;
use std::future::Future;
use std::net::SocketAddr;
#[cfg(unix)]
use std::path::PathBuf;
use std::pin::Pin;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
#[cfg(unix)]
use tokio::net::UnixStream;
use tokio::sync::mpsc;

/// Default maximum NDJSON frame size (8 MiB).
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

/// Environment variable carrying the one-time token for `--connect` handshakes.
pub const CONNECT_TOKEN_ENV: &str = "AGERE_CONNECT_TOKEN";

/// Typed transport-level failure.
#[derive(Debug)]
pub enum TransportError {
    Closed,
    FrameTooLarge { len: usize, limit: usize },
    InvalidEndpoint(String),
    Io(std::io::Error),
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed => write!(f, "transport closed"),
            Self::FrameTooLarge { len, limit } => {
                write!(f, "frame size {len} exceeds limit {limit}")
            }
            Self::InvalidEndpoint(msg) => write!(f, "invalid endpoint: {msg}"),
            Self::Io(err) => write!(f, "transport I/O error: {err}"),
        }
    }
}

impl std::error::Error for TransportError {}

impl From<std::io::Error> for TransportError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Supported ATP transport endpoints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Endpoint {
    #[cfg(unix)]
    Unix(PathBuf),
    TcpLoopback(SocketAddr),
    WebSocket(String),
    TcpTls(String),
    InProc,
}

impl Endpoint {
    /// Parse a `--connect` URI (`unix://`, loopback `tcp://`, `wss://`, `tcp+tls://`, `inproc:`).
    pub fn parse(uri: &str) -> Result<Self, TransportError> {
        if let Some(remote) = super::remote::parse_remote_endpoint(uri) {
            return remote;
        }
        #[cfg(unix)]
        if let Some(path) = uri.strip_prefix("unix://") {
            if path.is_empty() {
                return Err(TransportError::InvalidEndpoint("empty unix path".into()));
            }
            return Ok(Self::Unix(PathBuf::from(path)));
        }
        if let Some(addr_str) = uri.strip_prefix("tcp://") {
            let addr: SocketAddr = addr_str
                .parse()
                .map_err(|e| TransportError::InvalidEndpoint(format!("{addr_str}: {e}")))?;
            if !addr.ip().is_loopback() {
                return Err(TransportError::InvalidEndpoint(
                    "plaintext tcp:// must bind to a loopback address".into(),
                ));
            }
            return Ok(Self::TcpLoopback(addr));
        }
        if uri == "inproc:" {
            return Ok(Self::InProc);
        }
        Err(TransportError::InvalidEndpoint(uri.to_owned()))
    }
}

/// Read half of an asynchronous NDJSON line transport.
pub trait TransportRead: Send {
    fn recv_line<'a>(
        &'a mut self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, TransportError>> + Send + 'a>>;
}

/// Write half of an asynchronous NDJSON line transport.
pub trait TransportWrite: Send {
    fn send_line<'a>(
        &'a mut self,
        line: String,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + 'a>>;
}

/// Asynchronous NDJSON line transport.
pub trait Transport: Send {
    fn send_line<'a>(
        &'a mut self,
        line: String,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + 'a>>;

    fn recv_line<'a>(
        &'a mut self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, TransportError>> + Send + 'a>>;

    /// Split into independent read and write halves for concurrent `Client` wiring.
    fn into_split(self: Box<Self>) -> (Box<dyn TransportRead>, Box<dyn TransportWrite>);
}

struct InProcRead(mpsc::UnboundedReceiver<String>);
struct InProcWrite(mpsc::UnboundedSender<String>);

impl TransportRead for InProcRead {
    fn recv_line<'a>(
        &'a mut self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, TransportError>> + Send + 'a>> {
        Box::pin(async move { Ok(self.0.recv().await) })
    }
}

impl TransportWrite for InProcWrite {
    fn send_line<'a>(
        &'a mut self,
        line: String,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + 'a>> {
        Box::pin(async move {
            check_frame_len(&line)?;
            self.0.send(line).map_err(|_| TransportError::Closed)
        })
    }
}

pub(super) fn check_frame_len(line: &str) -> Result<(), TransportError> {
    if line.len() > MAX_FRAME_BYTES {
        return Err(TransportError::FrameTooLarge {
            len: line.len(),
            limit: MAX_FRAME_BYTES,
        });
    }
    Ok(())
}

/// In-memory duplex transport for embedding `agere-tui` inside a Rust agent process.
pub struct InProcTransport {
    tx: mpsc::UnboundedSender<String>,
    rx: mpsc::UnboundedReceiver<String>,
}

impl InProcTransport {
    /// Create a connected pair `(client_side, agent_side)`.
    pub fn pair() -> (Self, Self) {
        let (a_tx, b_rx) = mpsc::unbounded_channel();
        let (b_tx, a_rx) = mpsc::unbounded_channel();
        (Self { tx: a_tx, rx: a_rx }, Self { tx: b_tx, rx: b_rx })
    }
}

impl Transport for InProcTransport {
    fn send_line<'a>(
        &'a mut self,
        line: String,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + 'a>> {
        Box::pin(async move {
            check_frame_len(&line)?;
            self.tx.send(line).map_err(|_| TransportError::Closed)
        })
    }

    fn recv_line<'a>(
        &'a mut self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, TransportError>> + Send + 'a>> {
        Box::pin(async move { Ok(self.rx.recv().await) })
    }

    fn into_split(self: Box<Self>) -> (Box<dyn TransportRead>, Box<dyn TransportWrite>) {
        (
            Box::new(InProcRead(self.rx)),
            Box::new(InProcWrite(self.tx)),
        )
    }
}

struct LocalRead(Box<dyn tokio::io::AsyncBufRead + Unpin + Send>);
struct LocalWrite(Box<dyn tokio::io::AsyncWrite + Unpin + Send>);

impl TransportRead for LocalRead {
    fn recv_line<'a>(
        &'a mut self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, TransportError>> + Send + 'a>> {
        Box::pin(async move { read_stream_line(&mut self.0).await })
    }
}

impl TransportWrite for LocalWrite {
    fn send_line<'a>(
        &'a mut self,
        line: String,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + 'a>> {
        Box::pin(async move { write_stream_line(&mut self.0, &line).await })
    }
}

async fn write_stream_line(
    writer: &mut (dyn tokio::io::AsyncWrite + Unpin + Send),
    line: &str,
) -> Result<(), TransportError> {
    check_frame_len(line)?;
    writer.write_all(line.as_bytes()).await?;
    if !line.ends_with('\n') {
        writer.write_all(b"\n").await?;
    }
    writer.flush().await?;
    Ok(())
}

async fn read_stream_line(
    reader: &mut (dyn tokio::io::AsyncBufRead + Unpin + Send),
) -> Result<Option<String>, TransportError> {
    let mut buf = String::new();
    let n = reader.read_line(&mut buf).await?;
    if n == 0 {
        return Ok(None);
    }
    check_frame_len(&buf)?;
    Ok(Some(buf.trim_end_matches(['\r', '\n']).to_owned()))
}

/// Local socket transport used when Python/TS launches `agere-tui --connect <uri>`.
pub struct LocalConnectTransport {
    reader: Box<dyn tokio::io::AsyncBufRead + Unpin + Send>,
    writer: Box<dyn tokio::io::AsyncWrite + Unpin + Send>,
}

impl LocalConnectTransport {
    /// Connect to a local `unix://` or loopback `tcp://` endpoint.
    pub async fn connect(endpoint: &Endpoint) -> Result<Self, TransportError> {
        match endpoint {
            #[cfg(unix)]
            Endpoint::Unix(path) => {
                let stream = UnixStream::connect(path).await?;
                let (read_half, write_half) = stream.into_split();
                Ok(Self {
                    reader: Box::new(BufReader::new(read_half)),
                    writer: Box::new(write_half),
                })
            }
            Endpoint::TcpLoopback(addr) => {
                let stream = TcpStream::connect(addr).await?;
                let (read_half, write_half) = stream.into_split();
                Ok(Self {
                    reader: Box::new(BufReader::new(read_half)),
                    writer: Box::new(write_half),
                })
            }
            Endpoint::InProc | Endpoint::WebSocket(_) | Endpoint::TcpTls(_) => {
                Err(TransportError::InvalidEndpoint(
                    "use remote or InProcTransport for non-local endpoints".into(),
                ))
            }
        }
    }
}

impl Transport for LocalConnectTransport {
    fn send_line<'a>(
        &'a mut self,
        line: String,
    ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + 'a>> {
        Box::pin(async move { write_stream_line(&mut self.writer, &line).await })
    }

    fn recv_line<'a>(
        &'a mut self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<String>, TransportError>> + Send + 'a>> {
        Box::pin(async move { read_stream_line(&mut self.reader).await })
    }

    fn into_split(self: Box<Self>) -> (Box<dyn TransportRead>, Box<dyn TransportWrite>) {
        (
            Box::new(LocalRead(self.reader)),
            Box::new(LocalWrite(self.writer)),
        )
    }
}

#[cfg(test)]
mod tests;
