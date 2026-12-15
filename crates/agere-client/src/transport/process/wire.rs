//! Wiring a `Client` over any line transport: a child's pipes, a stream or a multiplexed channel.

use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8};
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{ready, Context, Poll, Waker};

use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::sync::{mpsc, watch};

use super::{ActiveSession, Client, Notification, Pending, MAX_PENDING_NOTIFICATIONS};

/// The client's outgoing frames; `None` closes the transport.
pub type Writer = mpsc::UnboundedSender<Option<String>>;

impl Client {
    /// A client that reads frames from `input` and queues its own on `to_writer`.
    pub fn wire<R>(
        input: R,
        to_writer: Writer,
    ) -> (Client, mpsc::Receiver<Notification>, watch::Receiver<bool>)
    where
        R: AsyncRead + Unpin + Send + 'static,
    {
        let pending = Pending::default();
        let next_id = Arc::new(AtomicU64::new(1));
        let shutdown_requested = Arc::new(AtomicBool::new(false));
        let deny_callbacks = Arc::new(AtomicBool::new(false));
        let active_session: ActiveSession = Arc::new(Mutex::new(None));
        let (notif_tx, notif_rx) = mpsc::channel::<Notification>(MAX_PENDING_NOTIFICATIONS);
        let (crash_tx, crash_rx) = watch::channel(false);
        crate::transport::reader::spawn(
            input,
            pending.clone(),
            notif_tx.clone(),
            to_writer.clone(),
            crash_tx,
            shutdown_requested.clone(),
            next_id.clone(),
            deny_callbacks.clone(),
            active_session.clone(),
        );
        let client = Client {
            next_id,
            to_writer,
            pending,
            notif_tx,
            shutdown_requested,
            deny_callbacks,
            active_session,
            replay_drained: AtomicU64::new(0),
            server_pid: AtomicU32::new(0),
            cli_auth_mechanism: AtomicU8::new(0),
            shell_syntax: AtomicU8::new(0),
            branding: OnceLock::new(),
            capabilities: OnceLock::new(),
        };
        (client, notif_rx, crash_rx)
    }

    /// A client over a connected stream to a shared app-server, which outlives it.
    pub fn over_stream<S>(
        stream: S,
    ) -> (Client, mpsc::Receiver<Notification>, watch::Receiver<bool>)
    where
        S: AsyncRead + AsyncWrite + Send + 'static,
    {
        let (input, output) = tokio::io::split(CloseOnShutdown::new(stream));
        let (to_writer, writer_rx) = mpsc::unbounded_channel::<Option<String>>();
        write_lines(output, writer_rx);
        Client::wire(input, to_writer)
    }

    /// A client wired over any boxed [`crate::transport::Transport`].
    pub fn from_transport(
        transport: Box<dyn crate::transport::Transport>,
    ) -> (Client, mpsc::Receiver<Notification>, watch::Receiver<bool>) {
        let (mut reader, mut writer) = transport.into_split();
        let (to_writer, mut writer_rx) = mpsc::unbounded_channel::<Option<String>>();
        crate::work::spawn_daemon(async move {
            while let Some(Some(line)) = writer_rx.recv().await {
                if writer.send_line(line).await.is_err() {
                    break;
                }
            }
        });
        let (mut pipe_writer, pipe_reader) = tokio::io::duplex(64 * 1024);
        crate::work::spawn_daemon(async move {
            while let Ok(Some(line)) = reader.recv_line().await {
                if pipe_writer.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
                if pipe_writer.write_all(b"\n").await.is_err() {
                    break;
                }
            }
            let _ = pipe_writer.shutdown().await;
        });
        Client::wire(pipe_reader, to_writer)
    }

    /// Connect to a `unix://` or loopback `tcp://` ATP endpoint.
    pub async fn connect_endpoint(
        endpoint: &crate::transport::Endpoint,
    ) -> anyhow::Result<(Client, mpsc::Receiver<Notification>, watch::Receiver<bool>)> {
        let transport = crate::transport::LocalConnectTransport::connect(endpoint).await?;
        Ok(Client::from_transport(Box::new(transport)))
    }

    /// Perform the `atpHello` v1 handshake on `transport`, then wire a JSON-RPC [`Client`].
    pub async fn connect_with_atp_hello(
        mut transport: Box<dyn crate::transport::Transport>,
        bearer_token: Option<&str>,
    ) -> anyhow::Result<(
        Client,
        mpsc::Receiver<Notification>,
        watch::Receiver<bool>,
        agere_protocol::AtpHelloResponse,
    )> {
        let token = bearer_token
            .filter(|t| !t.trim().is_empty())
            .map(str::to_owned);
        let auth = match token {
            Some(tok) => agere_protocol::HelloAuth {
                scheme: agere_protocol::AuthScheme::Bearer,
                token: Some(tok),
            },
            None => agere_protocol::HelloAuth::default(),
        };
        let hold_token = std::env::var("AGERE_HOLD_TOKEN")
            .ok()
            .filter(|v| !v.trim().is_empty());
        let req = agere_protocol::AtpHelloRequest {
            atp_hello: 1,
            agent_id: "agere-tui".into(),
            build: env!("CARGO_PKG_VERSION").into(),
            intent: agere_protocol::HelloIntent::Connect,
            client_pid: Some(std::process::id()),
            auth,
            hold_token,
        };
        let resp = crate::transport::atp_hello_handshake(&mut *transport, &req).await?;
        let (client, notifications, crash_rx) = Client::from_transport(transport);
        Ok((client, notifications, crash_rx, resp))
    }

    /// Connect to a remote `wss://` (or loopback `ws://`) ATP endpoint with `atpHello`.
    #[cfg(feature = "remote")]
    pub async fn connect_remote(
        uri: &str,
        bearer_token: Option<&str>,
    ) -> anyhow::Result<(Client, mpsc::Receiver<Notification>, watch::Receiver<bool>)> {
        let transport = crate::transport::WsTransport::connect(uri, bearer_token).await?;
        let (client, notifications, crash_rx, _resp) =
            Self::connect_with_atp_hello(Box::new(transport), bearer_token).await?;
        Ok((client, notifications, crash_rx))
    }

    /// Connect to any supported ATP endpoint, routing `wss://` through `atpHello`.
    pub async fn connect_any_endpoint(
        endpoint: &crate::transport::Endpoint,
        auth_token: Option<&str>,
    ) -> anyhow::Result<(Client, mpsc::Receiver<Notification>, watch::Receiver<bool>)> {
        match endpoint {
            crate::transport::Endpoint::WebSocket(uri) => {
                #[cfg(feature = "remote")]
                {
                    let env_token = std::env::var("AGERE_AUTH_TOKEN")
                        .ok()
                        .filter(|v| !v.trim().is_empty());
                    let resolved = auth_token
                        .filter(|v| !v.trim().is_empty())
                        .map(str::to_owned)
                        .or(env_token);
                    Client::connect_remote(uri, resolved.as_deref()).await
                }
                #[cfg(not(feature = "remote"))]
                {
                    let _ = (uri, auth_token);
                    anyhow::bail!("remote WebSocket transport requires `remote` feature")
                }
            }
            crate::transport::Endpoint::TcpTls(addr) => {
                anyhow::bail!(
                    "tcp+tls://{addr} transport is not implemented yet; use wss:// for encrypted remote connections"
                )
            }
            _ => Client::connect_endpoint(endpoint).await,
        }
    }
}

/// A stream whose shutdown also drops it, so the peer sees the hang-up while the reader half
/// lives on: a named pipe has no half-close, its shutdown only flushes. The reader then reads EOF.
///
/// A hang-up therefore ends reads at once on every OS: whatever the server sends afterwards is
/// never read, and on Linux the server may see a connection reset when it had unread data.
/// Callers must not expect to read anything after `close_stdin`; a write after it fails with
/// `BrokenPipe`.
struct CloseOnShutdown<S> {
    inner: Option<Pin<Box<S>>>,
    reader: Option<Waker>,
}

impl<S> CloseOnShutdown<S> {
    fn new(stream: S) -> Self {
        Self {
            inner: Some(Box::pin(stream)),
            reader: None,
        }
    }
}

impl<S: AsyncRead> AsyncRead for CloseOnShutdown<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let Some(inner) = this.inner.as_mut() else {
            return Poll::Ready(Ok(()));
        };
        let polled = inner.as_mut().poll_read(cx, buf);
        if polled.is_pending() {
            this.reader = Some(cx.waker().clone());
        }
        polled
    }
}

impl<S: AsyncWrite> AsyncWrite for CloseOnShutdown<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut().inner.as_mut() {
            Some(inner) => inner.as_mut().poll_write(cx, buf),
            None => Poll::Ready(Err(io::ErrorKind::BrokenPipe.into())),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut().inner.as_mut() {
            Some(inner) => inner.as_mut().poll_flush(cx),
            None => Poll::Ready(Ok(())),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let Some(inner) = this.inner.as_mut() else {
            return Poll::Ready(Ok(()));
        };
        let shut = ready!(inner.as_mut().poll_shutdown(cx));
        this.inner = None;
        if let Some(reader) = this.reader.take() {
            reader.wake();
        }
        Poll::Ready(shut)
    }
}

/// Write each queued frame as a line; `None` shuts `output` down: EOF on pipes and sockets, not named pipes.
pub fn write_lines<W>(output: W, mut frames: mpsc::UnboundedReceiver<Option<String>>)
where
    W: AsyncWrite + Unpin + Send + 'static,
{
    crate::work::spawn_daemon(async move {
        let mut output = output;
        while let Some(Some(line)) = frames.recv().await {
            if output.write_all(line.as_bytes()).await.is_err() {
                break;
            }
            if output.write_all(b"\n").await.is_err() {
                break;
            }
            let _ = output.flush().await;
        }
        let _ = output.shutdown().await;
    });
}

#[cfg(test)]
mod tests;
