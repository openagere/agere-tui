//! Unified compatibility facade over `protocol`, `transport`, and `client`.

pub use crate::protocol::types::{method, notification, server_method, CALLBACK_KINDS};
pub use crate::protocol::*;

#[cfg(all(feature = "transport", windows))]
pub use crate::transport::windows_job;
#[cfg(feature = "transport")]
pub use crate::transport::{
    callback, child, deadline, frames, lines, process, reader, signal, stderr, ActiveSession,
    ChildHandle, CliAuthMechanism, Client, Endpoint, InProcTransport, Launch,
    LocalConnectTransport, Notification, Pending, RequestFailure, Transport, TransportError,
    DEFAULT_APP_SERVER_ARGS, SESSION_STOP_GRACE, SHUTDOWN_GRACE, UV_PYTHON_REQUEST,
};

#[cfg(feature = "client")]
pub use crate::client::{
    connect, multiplex, request_error, ChannelCloser, ChannelGuard, Connect, Connected, Connection,
    MuxClient, ServerHandle,
};
