//! How the app-server is launched, and the startup timing marks.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::server::{Launch, DEFAULT_APP_SERVER_ARGS};

/// Launch command from the process environment; see [`resolve_launch`] for the
/// precedence between replay, `AGERE_APP_SERVER_CMD`, `AGERE_APP_SERVER_BIN`, and
/// the source-checkout default.
pub fn launch_from_env(invocation_cwd: &Path) -> Launch {
    let configured_cwd = std::env::var_os("AGERE_APP_SERVER_CWD");
    let cwd = Some(resolve_launch_cwd(
        invocation_cwd,
        configured_cwd.as_deref(),
    ));
    let bin = std::env::var("AGERE_APP_SERVER_BIN")
        .ok()
        .filter(|bin| !bin.trim().is_empty())
        .or_else(|| {
            let exe = std::env::current_exe().ok()?;
            bundled_app_server(exe.parent()?).map(|path| path.to_string_lossy().into_owned())
        });
    resolve_launch(
        std::env::var("AGERE_APP_SERVER_CMD").ok(),
        bin,
        std::env::var("AGERE_REPLAY_BIN").ok(),
        std::env::var_os("AGERE_REPLAY_FIXTURE").is_some(),
        cwd,
    )
}

/// The frozen app-server a standalone install (npm, release archive) ships
/// next to `agere-tui`: `agere-app-server-dir/agere-app-server` (the PyInstaller
/// onedir layout) or a plain `agere-app-server` beside the binary.
pub fn bundled_app_server(exe_dir: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "agere-app-server.exe"
    } else {
        "agere-app-server"
    };
    [
        exe_dir.join("agere-app-server-dir").join(name),
        exe_dir.join(name),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// Decide how to launch the app-server from already-read env values. Precedence:
/// replay (`AGERE_REPLAY_BIN`) -> `AGERE_APP_SERVER_CMD` (a full command line, used
/// by the Makefile / source checkouts) -> `AGERE_APP_SERVER_BIN` (a single
/// installed binary path, used by wheel installs) -> the source-checkout default.
///
/// Split out as a pure function so it can be tested without touching process env.
pub fn resolve_launch(
    cmd: Option<String>,
    bin: Option<String>,
    replay: Option<String>,
    replaying: bool,
    cwd: Option<PathBuf>,
) -> Launch {
    if replaying {
        if let Some(replay) = replay {
            if !replay.trim().is_empty() {
                return Launch {
                    program: replay,
                    args: Vec::new(),
                    cwd,
                    env: Default::default(),
                };
            }
        }
    }
    // Full command line (program + args), parsed with POSIX shell quoting so an
    // argument path with spaces survives (e.g. `uv run --with-editable "/a b/harness"
    // agere-app-server`). The value already carries every param
    // it needs, so the always-on params are not appended here. On unbalanced quotes
    // shlex returns None; fall back to a plain whitespace split rather than fail.
    if let Some(cmd) = cmd {
        if !cmd.trim().is_empty() {
            let tokens = shlex::split(&cmd)
                .unwrap_or_else(|| cmd.split_whitespace().map(str::to_owned).collect());
            let mut parts = tokens.into_iter();
            let program = parts.next().unwrap_or_else(|| "uv".into());
            return Launch {
                program,
                args: parts.collect(),
                cwd,
                env: Default::default(),
            };
        }
    }
    // Wheel install: the value is the installed app-server path, trimmed of
    // surrounding whitespace (interior spaces preserved, unlike CMD which is
    // split). Only the always-on params follow it.
    if let Some(bin) = bin {
        if !bin.trim().is_empty() {
            return Launch {
                program: bin.trim().to_owned(),
                args: DEFAULT_APP_SERVER_ARGS
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
                cwd,
                env: Default::default(),
            };
        }
    }
    Launch {
        cwd,
        ..Launch::default()
    }
}

/// Anchor the app-server cwd before `--workdir` changes the process directory.
pub fn resolve_launch_cwd(invocation_cwd: &Path, configured: Option<&OsStr>) -> PathBuf {
    let Some(configured) = configured.filter(|path| !path.is_empty()) else {
        return invocation_cwd.to_path_buf();
    };
    let configured = PathBuf::from(configured);
    if configured.is_absolute() {
        configured
    } else {
        invocation_cwd.join(configured)
    }
}

use std::time::Instant;

/// Process-wide startup clock and first-draw instant, which `agere.startup`
/// reports against.
static PROCESS_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
static FIRST_DRAW: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

pub fn mark_first_draw() {
    let _ = FIRST_DRAW.set(crate::clock::real_now());
}

pub fn first_frame_duration_ms() -> Option<u64> {
    let start = PROCESS_START.get()?;
    Some(FIRST_DRAW.get()?.duration_since(*start).as_millis() as u64)
}

pub fn agent_ready_duration_ms() -> Option<u64> {
    Some(
        crate::clock::real_now()
            .duration_since(*PROCESS_START.get()?)
            .as_millis() as u64,
    )
}

pub struct StartupRecorder {
    enabled: bool,
    start: Instant,
    marks: Vec<(&'static str, Instant)>,
}

impl Default for StartupRecorder {
    fn default() -> Self {
        Self::new()
    }
}

impl StartupRecorder {
    pub fn new() -> Self {
        let enabled = std::env::var("AGERE_STARTUP_TIMINGS")
            .map(|v| !v.is_empty())
            .unwrap_or(false);
        let start = crate::clock::real_now();
        let _ = PROCESS_START.set(start);
        Self {
            enabled,
            start,
            marks: Vec::new(),
        }
    }

    pub fn record(&mut self, name: &'static str) {
        if self.enabled {
            self.marks.push((name, crate::clock::real_now()));
        }
    }

    pub fn flush(&self) {
        if !self.enabled {
            return;
        }
        for (name, t) in &self.marks {
            eprintln!(
                "agere-startup {}={}ms",
                name,
                t.duration_since(self.start).as_millis()
            );
        }
    }
}
