//! The shared app server's client side (ADR 0023): hello, find, elect, start detached, or fall back.

mod attempt;
pub mod command;
mod connect;
mod elect;
pub mod endpoint;
mod environment;
pub mod gates;
pub mod hello;
pub mod host_ids;
pub mod key;
pub mod outcome;
#[cfg(windows)]
mod pipe;
pub mod registry;
pub mod report;
pub mod run_dir;
pub mod spawn;
mod start;
pub mod status;
pub mod stop;
pub mod telemetry;
pub mod terminate;
#[cfg(windows)]
pub mod win;

pub use attempt::refusal;
pub use connect::{Attempted, SharedConnection, connect, rendezvous_for, resolved_agere_home};
pub use elect::{descends_from, parent_pid};
pub use endpoint::SharedEndpoint;
pub use environment::{ConnectionEnvironment, connection_environment};
pub use outcome::{ConnectReport, FallbackReason, Outcome};
pub use start::{SharedLaunch, Started, start_server};
