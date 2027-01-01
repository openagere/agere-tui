//! How a run reaches its app-server: a private process, a `--multiplex` channel, or a shared server.

use anyhow::{Context, Result};
use tokio::sync::mpsc;

use super::{ChannelGuard, ChildHandle, Client, Launch, Notification};

/// Where a run's app-server comes from.
pub enum Connect {
    /// Spawn a dedicated app-server, as `agere -p` does.
    Spawn(Launch),
    /// A channel already opened on a shared app-server, as `agere run-server` runs do.
    Channel(Box<Connected>),
    /// Connect to a local `unix://`, loopback `tcp://`, or remote `wss://` endpoint.
    Endpoint {
        endpoint: crate::transport::Endpoint,
        auth_token: Option<String>,
    },
    /// Use an already-constructed transport (for example `InProcTransport`).
    Transport(Box<dyn crate::transport::Transport>),
}

// The Process variant holds a whole child handle and is built once per session, never in a hot loop; boxing it would only add indirection.
#[allow(clippy::large_enum_variant)]
/// Keeps the app-server alive for runs that never use the shared server (`-p`, `--prompt-file`, `run-server`).
pub enum Connection {
    Process(ChildHandle),
    Channel(ChannelGuard),
    Transport,
}

/// A connected client, the guard of its transport, and its notifications.
pub struct Connected {
    pub client: Client,
    pub connection: Connection,
    pub notifications: mpsc::Receiver<Notification>,
}

impl Connect {
    pub async fn connect(self) -> Result<Connected> {
        match self {
            Connect::Spawn(launch) => {
                let (client, child, notifications, _crash) =
                    Client::spawn(launch).await.context("spawn app-server")?;
                Ok(Connected {
                    client,
                    connection: Connection::Process(child),
                    notifications,
                })
            }
            Connect::Channel(connected) => Ok(*connected),
            Connect::Endpoint {
                endpoint,
                auth_token,
            } => {
                let (client, notifications, _crash) =
                    Client::connect_any_endpoint(&endpoint, auth_token.as_deref()).await?;
                Ok(Connected {
                    client,
                    connection: Connection::Transport,
                    notifications,
                })
            }
            Connect::Transport(transport) => {
                let (client, notifications, _crash) = Client::from_transport(transport);
                Ok(Connected {
                    client,
                    connection: Connection::Transport,
                    notifications,
                })
            }
        }
    }
}

// The Process variant holds a whole child handle and is built once per session, never in a hot loop; boxing it would only add indirection.
#[allow(clippy::large_enum_variant)]
/// The TUI loop's app-server: a private child, or a shared server it only leaves on exit.
pub enum ServerHandle {
    /// A private child, which exits on the closed connection or is killed.
    Process(ChildHandle),
    /// A shared server, which outlives this client.
    Shared,
    /// A transport-backed server (`--connect` or `--mock-server`).
    Transport,
}

impl ServerHandle {
    /// Finish with the server after `close_stdin`: reap a private child within its grace.
    pub async fn finish(self, stage: &'static str) {
        match self {
            Self::Process(child) => match child.wait_with_grace().await {
                Some(status) => tracing::debug!(stage, %status, "app-server reaped"),
                None => tracing::debug!(stage, "app-server SIGKILLed after grace"),
            },
            Self::Shared => tracing::debug!(stage, "left the shared app-server"),
            Self::Transport => tracing::debug!(stage, "left transport server"),
        }
    }
}
