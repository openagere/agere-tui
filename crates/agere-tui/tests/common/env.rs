//! Environment mutation for tests: Rust 2024 makes it `unsafe`, so the calls live here once.
#![allow(dead_code)]

use std::ffi::OsStr;

/// Tests reach this only under `ENV_LOCK` or in a one-test process (`isolated`, nextest), so no other thread reads the environment concurrently.
pub fn set_var(key: impl AsRef<OsStr>, value: impl AsRef<OsStr>) {
    // SAFETY: see the function doc: no other thread reads the environment during the call.
    unsafe { std::env::set_var(key, value) };
}

/// Same contract as `set_var`.
pub fn remove_var(key: impl AsRef<OsStr>) {
    // SAFETY: see `set_var`.
    unsafe { std::env::remove_var(key) };
}
