//! Process environment handed to, or kept out of, spawned children.

use std::sync::Mutex;

static PRIVATE_KEYS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Read `key` once from the process environment, scrub it so later spawns
/// never inherit it, and register `key` for explicit child-command stripping.
/// Call at single-threaded process startup before spawning threads or children.
pub fn take_private_var(key: &str) -> Option<String> {
    register_private_key(key);
    let value = std::env::var(key).ok();
    // SAFETY: startup runs single-threaded, before any thread or child process spawns (see the doc above).
    unsafe { std::env::remove_var(key) };
    value
}

/// Register a key to be removed from child commands even if it is re-inserted
/// later (for example inside tests).
pub fn register_private_key(key: &str) {
    let mut keys = PRIVATE_KEYS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if !keys.iter().any(|existing| existing == key) {
        keys.push(key.to_owned());
    }
}

/// Registered private environment variable names.
pub fn private_keys() -> Vec<String> {
    PRIVATE_KEYS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone()
}

/// Strip registered private variables from a `std::process::Command`.
pub fn strip_std_command(cmd: &mut std::process::Command) {
    for key in private_keys() {
        cmd.env_remove(&key);
    }
}

/// Strip registered private variables from a `tokio::process::Command`.
pub fn strip_tokio_command(cmd: &mut tokio::process::Command) {
    for key in private_keys() {
        cmd.env_remove(&key);
    }
}

type EnvProvider = fn() -> Option<(String, String)>;

static EXTRA_ENV_PROVIDERS: Mutex<Vec<EnvProvider>> = Mutex::new(Vec::new());

/// Register a callback providing an extra `(key, value)` environment variable
/// for spawned agent processes (for example, crash-reporting DSN handoff).
pub fn register_extra_env_provider(provider: EnvProvider) {
    let mut providers = EXTRA_ENV_PROVIDERS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let addr = provider as usize;
    if !providers.iter().any(|&existing| existing as usize == addr) {
        providers.push(provider);
    }
}

/// Extra environment variables collected from all registered providers.
pub fn extra_child_env() -> Vec<(String, String)> {
    let providers = EXTRA_ENV_PROVIDERS
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    providers
        .into_iter()
        .filter_map(|provider| provider())
        .collect()
}
