//! `resolve_launch` precedence: replay -> CMD (full command) -> BIN (single
//! binary) -> source-checkout default.

use std::path::PathBuf;

use agere_tui::server::{DEFAULT_APP_SERVER_ARGS, UV_PYTHON_REQUEST};
use agere_tui::startup::{bundled_app_server, resolve_launch};

fn cwd() -> Option<PathBuf> {
    Some(PathBuf::from("/work"))
}

#[test]
fn cmd_is_split_into_program_and_args_without_default_args() {
    let launch = resolve_launch(
        Some("uv run --with-editable ../harness agere-app-server".into()),
        None,
        None,
        false,
        cwd(),
    );
    assert_eq!(launch.program, "uv");
    assert_eq!(
        launch.args,
        vec!["run", "--with-editable", "../harness", "agere-app-server",]
    );
    assert_eq!(launch.cwd, cwd());
}

#[test]
fn bin_is_trimmed_with_default_args() {
    let launch = resolve_launch(
        None,
        Some("  /venv/bin/agere-app-server  ".into()),
        None,
        false,
        cwd(),
    );
    assert_eq!(launch.program, "/venv/bin/agere-app-server");
    assert_eq!(launch.args, DEFAULT_APP_SERVER_ARGS);
}

#[test]
fn cmd_preserves_quoted_paths_with_spaces() {
    let launch = resolve_launch(
        Some(r#"uv run --with-editable "/a b/harness" agere-app-server"#.into()),
        None,
        None,
        false,
        cwd(),
    );
    assert_eq!(launch.program, "uv");
    assert_eq!(
        launch.args,
        vec!["run", "--with-editable", "/a b/harness", "agere-app-server",]
    );
}

#[test]
fn cmd_unbalanced_quotes_fall_back_to_whitespace_split() {
    // shlex returns None on an unterminated quote; the launcher must degrade to
    // a whitespace split instead of panicking or dropping the command.
    let launch = resolve_launch(
        Some(r#"uv run "unterminated"#.into()),
        None,
        None,
        false,
        cwd(),
    );
    assert_eq!(launch.program, "uv");
    assert_eq!(launch.args, vec!["run", "\"unterminated"]);
}

#[test]
fn cmd_wins_over_bin() {
    let launch = resolve_launch(
        Some("uv run agere-app-server".into()),
        Some("/venv/bin/agere-app-server".into()),
        None,
        false,
        cwd(),
    );
    assert_eq!(launch.program, "uv");
    assert_eq!(launch.args.first().map(String::as_str), Some("run"));
}

#[test]
fn blank_cmd_and_bin_fall_back_to_default() {
    let launch = resolve_launch(Some("   ".into()), Some("".into()), None, false, cwd());
    assert_eq!(launch.program, "uv");
    assert_eq!(
        launch.args,
        vec![
            "run",
            "--quiet",
            "--python",
            UV_PYTHON_REQUEST,
            "agere-app-server",
            "--cli-plugins",
        ]
    );
    assert_eq!(launch.cwd, cwd());
}

#[test]
fn default_launch_pins_a_gil_build_of_a_supported_python() {
    // uv selects free-threaded Python builds without an explicit request,
    // and the locked dependencies ship no free-threaded wheels.
    let launch = resolve_launch(None, None, None, false, cwd());
    let python = launch
        .args
        .windows(2)
        .find(|pair| pair[0] == "--python")
        .map(|pair| pair[1].clone());
    assert_eq!(python.as_deref(), Some(UV_PYTHON_REQUEST));
    assert!(UV_PYTHON_REQUEST.ends_with("+gil"));
    assert!(UV_PYTHON_REQUEST.contains(">=3.12"));
}

#[test]
fn replay_bin_wins_when_replaying() {
    let launch = resolve_launch(
        Some("uv run agere-app-server".into()),
        Some("/venv/bin/agere-app-server".into()),
        Some("/tmp/replay-bin".into()),
        true,
        cwd(),
    );
    assert_eq!(launch.program, "/tmp/replay-bin");
    assert!(launch.args.is_empty());
}

#[test]
fn replay_bin_ignored_when_not_replaying() {
    let launch = resolve_launch(None, None, Some("/tmp/replay-bin".into()), false, cwd());
    assert_eq!(launch.program, "uv");
}

fn app_server_name() -> &'static str {
    if cfg!(windows) {
        "agere-app-server.exe"
    } else {
        "agere-app-server"
    }
}

#[test]
fn a_standalone_install_finds_the_app_server_in_its_onedir_next_to_the_binary() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(bundled_app_server(dir.path()), None);

    std::fs::write(dir.path().join(app_server_name()), "").unwrap();
    assert_eq!(
        bundled_app_server(dir.path()),
        Some(dir.path().join(app_server_name()))
    );

    let onedir = dir.path().join("agere-app-server-dir");
    std::fs::create_dir(&onedir).unwrap();
    std::fs::write(onedir.join(app_server_name()), "").unwrap();
    assert_eq!(
        bundled_app_server(dir.path()),
        Some(onedir.join(app_server_name()))
    );
}
