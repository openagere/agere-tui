//! Remote ATP transport (`wss://`, loopback `ws://`, `tcp+tls://`) and `atpHello` v1 handshake.

use agere_protocol::{AtpHelloRequest, AtpHelloResponse};

use super::channel::{Endpoint, Transport, TransportError};

/// Parse remote endpoint URIs (`wss://...`, loopback `ws://...`, `tcp+tls://host:port`).
pub(crate) fn parse_remote_endpoint(uri: &str) -> Option<Result<Endpoint, TransportError>> {
    if uri.starts_with("wss://") || uri.starts_with("ws://") {
        let parsed = match url::Url::parse(uri) {
            Ok(url) => url,
            Err(err) => {
                return Some(Err(TransportError::InvalidEndpoint(format!(
                    "{uri}: {err}"
                ))));
            }
        };
        let Some(host) = parsed.host_str().filter(|h| !h.is_empty()) else {
            return Some(Err(TransportError::InvalidEndpoint(
                "missing WebSocket host".into(),
            )));
        };
        if uri.starts_with("ws://") && !is_loopback_host(host) {
            return Some(Err(TransportError::InvalidEndpoint(
                "plaintext ws:// is restricted to loopback addresses".into(),
            )));
        }
        return Some(Ok(Endpoint::WebSocket(uri.to_owned())));
    }
    if let Some(addr) = uri.strip_prefix("tcp+tls://") {
        if addr.trim().is_empty() || !addr.contains(':') {
            return Some(Err(TransportError::InvalidEndpoint(
                "tcp+tls:// requires host:port".into(),
            )));
        }
        return Some(Ok(Endpoint::TcpTls(addr.to_owned())));
    }
    None
}

fn is_loopback_host(host: &str) -> bool {
    let trimmed = host.trim_start_matches('[').trim_end_matches(']');
    matches!(trimmed, "localhost" | "127.0.0.1" | "::1")
}

/// Perform the `atpHello` v1 handshake over an already-open [`Transport`].
pub async fn atp_hello_handshake(
    transport: &mut dyn Transport,
    req: &AtpHelloRequest,
) -> Result<AtpHelloResponse, TransportError> {
    let frame = serde_json::to_string(req)
        .map_err(|err| TransportError::InvalidEndpoint(format!("serialize atpHello: {err}")))?;
    transport.send_line(frame).await?;
    let line = transport.recv_line().await?.ok_or(TransportError::Closed)?;
    let resp: AtpHelloResponse = serde_json::from_str(&line)
        .map_err(|err| TransportError::InvalidEndpoint(format!("invalid atpHello reply: {err}")))?;
    if !resp.ok {
        let msg = resp.error.unwrap_or_else(|| "atpHello rejected".into());
        return Err(TransportError::InvalidEndpoint(msg));
    }
    Ok(resp)
}

#[cfg(feature = "remote")]
mod ws {
    use std::future::Future;
    use std::pin::Pin;

    use futures::stream::{SplitSink, SplitStream};
    use futures::{SinkExt, StreamExt};
    use tokio::net::TcpStream;
    use tokio_tungstenite::tungstenite::Message;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    use tokio_tungstenite::tungstenite::http::HeaderValue;
    use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

    use super::super::channel::{
        Transport, TransportError, TransportRead, TransportWrite, check_frame_len,
    };

    type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

    /// WebSocket NDJSON transport (`atp.v1` subprotocol) for remote shared ATP servers.
    pub struct WsTransport {
        sink: SplitSink<WsStream, Message>,
        stream: SplitStream<WsStream>,
    }

    impl WsTransport {
        /// Connect to `wss://...` (or loopback `ws://...`) with optional Bearer token.
        pub async fn connect(
            uri: &str,
            bearer_token: Option<&str>,
        ) -> Result<Self, TransportError> {
            let mut req = uri
                .into_client_request()
                .map_err(|err| TransportError::InvalidEndpoint(format!("{uri}: {err}")))?;
            req.headers_mut()
                .insert("Sec-WebSocket-Protocol", HeaderValue::from_static("atp.v1"));
            if let Some(token) = bearer_token.filter(|t| !t.trim().is_empty()) {
                let header = HeaderValue::from_str(&format!("Bearer {token}")).map_err(|err| {
                    TransportError::InvalidEndpoint(format!("invalid token: {err}"))
                })?;
                req.headers_mut().insert("Authorization", header);
            }
            let (ws_stream, _) = connect_async(req)
                .await
                .map_err(|err| TransportError::Io(std::io::Error::other(err)))?;
            let (sink, stream) = ws_stream.split();
            Ok(Self { sink, stream })
        }
    }

    struct WsRead(SplitStream<WsStream>);
    struct WsWrite(SplitSink<WsStream, Message>);

    impl TransportRead for WsRead {
        fn recv_line<'a>(
            &'a mut self,
        ) -> Pin<Box<dyn Future<Output = Result<Option<String>, TransportError>> + Send + 'a>>
        {
            Box::pin(async move { recv_ws_line(&mut self.0).await })
        }
    }

    impl TransportWrite for WsWrite {
        fn send_line<'a>(
            &'a mut self,
            line: String,
        ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + 'a>> {
            Box::pin(async move { send_ws_line(&mut self.0, line).await })
        }
    }

    impl Transport for WsTransport {
        fn send_line<'a>(
            &'a mut self,
            line: String,
        ) -> Pin<Box<dyn Future<Output = Result<(), TransportError>> + Send + 'a>> {
            Box::pin(async move { send_ws_line(&mut self.sink, line).await })
        }

        fn recv_line<'a>(
            &'a mut self,
        ) -> Pin<Box<dyn Future<Output = Result<Option<String>, TransportError>> + Send + 'a>>
        {
            Box::pin(async move { recv_ws_line(&mut self.stream).await })
        }

        fn into_split(self: Box<Self>) -> (Box<dyn TransportRead>, Box<dyn TransportWrite>) {
            (Box::new(WsRead(self.stream)), Box::new(WsWrite(self.sink)))
        }
    }

    async fn send_ws_line(
        sink: &mut SplitSink<WsStream, Message>,
        line: String,
    ) -> Result<(), TransportError> {
        check_frame_len(&line)?;
        sink.send(Message::Text(line))
            .await
            .map_err(|err| TransportError::Io(std::io::Error::other(err)))
    }

    async fn recv_ws_line(
        stream: &mut SplitStream<WsStream>,
    ) -> Result<Option<String>, TransportError> {
        while let Some(frame) = stream.next().await {
            match frame.map_err(|err| TransportError::Io(std::io::Error::other(err)))? {
                Message::Text(text) => {
                    check_frame_len(&text)?;
                    return Ok(Some(text.trim_end_matches(['\r', '\n']).to_owned()));
                }
                Message::Close(_) => return Ok(None),
                Message::Ping(_) | Message::Pong(_) | Message::Binary(_) | Message::Frame(_) => {}
            }
        }
        Ok(None)
    }
}

#[cfg(feature = "remote")]
pub use ws::WsTransport;

#[cfg(test)]
mod tests;
