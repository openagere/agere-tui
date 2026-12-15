//! App-server JSON-RPC transport: framing, the child process and replay.

pub use crate::protocol::*;

pub mod callback;
pub mod child;
pub mod deadline;
pub mod frames;
pub mod lines;
mod pending;
pub mod process;
pub mod reader;
pub mod signal;
pub mod stderr;
#[cfg(windows)]
pub mod windows_job;

pub use child::{ChildHandle, SESSION_STOP_GRACE, SHUTDOWN_GRACE};
pub use process::{
    ActiveSession, CliAuthMechanism, Client, Launch, Notification, Pending, RequestFailure,
    DEFAULT_APP_SERVER_ARGS, UV_PYTHON_REQUEST,
};

pub mod channel;
pub mod remote;
pub use channel::{
    Endpoint, InProcTransport, LocalConnectTransport, Transport, TransportError, TransportRead,
    TransportWrite,
};
pub use remote::atp_hello_handshake;
#[cfg(feature = "remote")]
pub use remote::WsTransport;
