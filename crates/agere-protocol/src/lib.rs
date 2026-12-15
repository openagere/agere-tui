//! Agere Terminal Protocol (ATP) wire types and pure text/JSON helpers.
//!
//! Zero async runtime or terminal UI dependencies.

pub mod atp;
pub mod protocol;
pub mod utils;

pub use atp::*;
