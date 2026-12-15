//! App-server JSON-RPC client: request multiplexing and typed request errors.

pub use crate::transport::*;

pub mod connect;
pub mod multiplex;
pub mod request_error;

pub use connect::{Connect, Connected, Connection, ServerHandle};
pub use multiplex::{ChannelCloser, ChannelGuard, MuxClient};
