//! Agere communication & ATP protocol crate.
//!
//! With `--no-default-features`, only pure serde wire types (`protocol`) and
//! pure helpers (`utils`, `credentials`, `shell_syntax`) are compiled with zero
//! `tokio` runtime dependency.

pub use agere_protocol::atp;
#[cfg(feature = "transport")]
pub mod child_env;
#[cfg(feature = "client")]
pub mod client;
#[cfg(feature = "transport")]
pub mod clock;
pub mod credentials;
pub use agere_protocol::protocol;
#[cfg(feature = "transport")]
pub mod replay;
pub mod server;
pub mod shell_syntax;
#[cfg(feature = "transport")]
pub mod transport;
pub mod utils;
#[cfg(feature = "transport")]
pub mod work;
