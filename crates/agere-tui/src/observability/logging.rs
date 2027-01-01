//! File logging into `$AGERE_HOME/logs/agere-tui.log`.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing::{Metadata, Subscriber};
use tracing_subscriber::Registry;
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime, SystemTime};
use tracing_subscriber::fmt::writer::MakeWriterExt as _;
use tracing_subscriber::layer::Layer;
use tracing_subscriber::prelude::*;
use tracing_subscriber::registry::LookupSpan;

use crate::observability::level;
use crate::observability::rotating::{DEFAULT_LOG_MAX_BYTES, RotatingFile};
use crate::server::stderr;
use crate::utils::paths::agere_home;

pub const LOG_FILE_NAME: &str = "agere-tui.log";

pub fn log_file() -> Option<PathBuf> {
    agere_home().map(|home| home.join("logs").join(LOG_FILE_NAME))
}

fn max_bytes() -> u64 {
    std::env::var("LOG_MAX_BYTES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_LOG_MAX_BYTES)
}

/// Installs the file logging layer.
pub fn init_file_logging(path: Option<&Path>) {
    level::apply_effective();
    let file = path
        .and_then(|path| RotatingFile::open(path, max_bytes()).ok())
        .map(file_layer);
    let _ = Registry::default().with(file).try_init();
}

/// `<rfc3339> <pid> <LEVEL> <target>: <message> <key>=<value>`
fn file_layer<S>(file: RotatingFile) -> impl Layer<S>
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    // The level is checked on the writer rather than in `Layer::enabled`: tracing
    // caches a callsite's `Interest` forever, so a level read there would freeze at
    // the level of the first record.
    // Child stderr is already filtered by the app-server's own level, and is no
    // longer inherited, so the Rust threshold must not drop it a second time.
    let writer = Mutex::new(file).with_filter(|meta: &Metadata<'_>| {
        meta.target() == stderr::TARGET || level::enabled(meta.level())
    });
    tracing_subscriber::fmt::layer()
        .with_ansi(false)
        .with_timer(TimeAndPid)
        .with_writer(writer)
}

/// Timestamp plus pid, so concurrent instances stay distinguishable.
struct TimeAndPid;

impl FormatTime for TimeAndPid {
    fn format_time(&self, writer: &mut Writer<'_>) -> fmt::Result {
        SystemTime.format_time(writer)?;
        write!(writer, " {}", std::process::id())
    }
}

/// True for fatal ERROR records tagged `fatal = true`.
pub fn is_fatal_error(metadata: &Metadata<'_>) -> bool {
    *metadata.level() == tracing::Level::ERROR && metadata.fields().field("fatal").is_some()
}
