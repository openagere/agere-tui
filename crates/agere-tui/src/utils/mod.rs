//! Pure-logic helpers not tied to rendering.

// The pure helpers live in agere-util and keep their paths here.
pub use agere_client::utils::{
    clean, graphemes, is_replaying, json, now_ms, now_unix, paths, replay_now_ms, text,
    timeout_or_env,
};

pub mod bytes;
pub mod cache_store;
pub mod datetime;
pub mod env;
pub mod file_index;
pub mod file_match;
pub mod fuzzy;
pub mod history_manager;
pub mod history_persist;
pub mod input_edit;
pub mod local_file;
pub mod scroll;
pub mod settle;
pub mod startup_cache;
pub mod system_proxy;
pub mod text_diff;
pub mod tls;
pub mod transcript_cache;
