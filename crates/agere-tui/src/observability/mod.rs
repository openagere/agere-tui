//! File logging and the log-level precedence chain.

pub mod level;
pub mod logging;
pub mod memory;
pub mod rotating;
pub mod scrub;

const EIO: i32 = 5;

/// True when the error is an environmental OS/IO failure rather than an internal bug.
pub fn is_environmental(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<std::io::Error>())
        .any(|io| {
            matches!(
                io.kind(),
                std::io::ErrorKind::BrokenPipe
                    | std::io::ErrorKind::StorageFull
                    | std::io::ErrorKind::OutOfMemory
                    | std::io::ErrorKind::WouldBlock
            ) || io.raw_os_error() == Some(EIO)
                || io.raw_os_error().is_some_and(is_windows_environmental)
        })
}

#[cfg(windows)]
fn is_windows_environmental(code: i32) -> bool {
    matches!(code, 233 | 1450)
}

#[cfg(not(windows))]
fn is_windows_environmental(_code: i32) -> bool {
    false
}
