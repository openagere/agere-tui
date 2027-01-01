//! Unified compatibility facade over `protocol`, `transport`, and `client`.

pub use crate::protocol::types::{CALLBACK_KINDS, method, notification, server_method};
pub use crate::protocol::*;

#[cfg(all(feature = "transport", windows))]
pub use crate::transport::windows_job;
#[cfg(feature = "transport")]
pub use crate::transport::{
    ActiveSession, ChildHandle, CliAuthMechanism, Client, DEFAULT_APP_SERVER_ARGS, Endpoint,
    InProcTransport, Launch, LocalConnectTransport, Notification, Pending, RequestFailure,
    SESSION_STOP_GRACE, SHUTDOWN_GRACE, Transport, TransportError, UV_PYTHON_REQUEST, callback,
    child, deadline, frames, lines, process, reader, signal, stderr,
};

#[cfg(feature = "client")]
pub use crate::client::{
    ChannelCloser, ChannelGuard, Connect, Connected, Connection, MuxClient, ServerHandle, connect,
    multiplex, request_error,
};
