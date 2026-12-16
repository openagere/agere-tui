//! Deleted-working-directory startup behavior.

#![cfg(unix)]

use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use agere_tui::cli::Cli;
use clap::Parser;

#[test]
fn deleted_working_directory_is_guarded_and_explicit_cwd_recovers() {
    static NONCE: AtomicU64 = AtomicU64::new(0);
    let counter = NONCE.fetch_add(1, Ordering::Relaxed);
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let deleted = std::env::temp_dir().join(format!(
        "agere-tui-deleted-cwd-{}-{nonce}-{counter}",
        std::process::id()
    ));
    fs::create_dir(&deleted).unwrap();

    let output = Command::new("/bin/sh")
        .args([
            "-c",
            "cd \"$1\" && rmdir \"$1\" && exec \"$2\"",
            "agere-tui-deleted-cwd-test",
        ])
        .arg(&deleted)
        .arg(concat!(env!("AGERE_BIN_DIR"), "/agere-tui"))
        .env_remove("AGERE_CWD")
        .env("RUST_BACKTRACE", "1")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Error: Current working directory no longer exists.\n\n\
The directory you started agere from has been deleted. Please change to an existing directory \
and try again, or use --workdir to specify a working directory.\n"
    );

    let original = std::env::current_dir().unwrap();
    let root = std::env::temp_dir().join(format!(
        "agere-tui-cwd-recovery-{}-{nonce}",
        std::process::id()
    ));
    let deleted = root.join("deleted");
    let replacement = root.join("replacement");
    fs::create_dir_all(&deleted).unwrap();
    fs::create_dir(&replacement).unwrap();
    let expected = replacement.canonicalize().unwrap();
    let requested = replacement.join("..").join("replacement");
    std::env::set_current_dir(&deleted).unwrap();
    fs::remove_dir(&deleted).unwrap();

    let cli = Cli::try_parse_from([
        std::ffi::OsStr::new("agere"),
        "--workdir".as_ref(),
        requested.as_os_str(),
    ])
    .unwrap();
    let resolved = cli.change_workdir().unwrap();

    assert_eq!(resolved, expected);
    assert_eq!(std::env::current_dir().unwrap(), expected);

    std::env::set_current_dir(original).unwrap();
    for _ in 0..3 {
        if fs::remove_dir_all(&root).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

/// `agere status` and `agere stop` read the registry only: a deleted current directory or a
/// `AGERE_CWD` that is not a directory does not stop them. The shared app server is on here (D15).
#[test]
fn status_and_stop_need_no_working_directory() {
    let root = std::env::temp_dir().join(format!(
        "agere-tui-status-no-cwd-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let home = root.join("home");
    let deleted = root.join("deleted");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir(&deleted).unwrap();
    let not_a_directory = root.join("file");
    fs::write(&not_a_directory, "").unwrap();

    for (command, cwd_env) in [
        ("status", None),
        ("stop", None),
        ("status", Some(&not_a_directory)),
    ] {
        let mut run = Command::new("/bin/sh");
        run.args([
            "-c",
            "mkdir -p \"$1\" && cd \"$1\" && rmdir \"$1\" && exec \"$2\" \"$3\"",
            "agere-tui-status-no-cwd-test",
        ])
        .arg(&deleted)
        .arg(concat!(env!("AGERE_BIN_DIR"), "/agere-tui"))
        .arg(command)
        .env("AGERE_HOME", &home)
        .env("AGERE_EXPERIMENTAL_SHARED_APP_SERVER", "1")
        .env_remove("AGERE_CWD");
        if let Some(path) = cwd_env {
            run.env("AGERE_CWD", path);
        }
        let output = run.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{command} {cwd_env:?}: {stdout} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(stdout, "No shared app server is running.\n", "{command}");
    }
    let _ = fs::remove_dir_all(&root);
}

/// D15: with the shared app server off and none registered, `agere status` is the prompt it was:
/// it needs a working directory like any session.
#[test]
fn status_is_a_prompt_while_the_shared_app_server_is_off() {
    let root = std::env::temp_dir().join(format!(
        "agere-tui-status-off-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let not_a_directory = root.join("file");
    fs::write(&not_a_directory, "").unwrap();

    for args in [&["status"][..], &["--model", "x", "status"]] {
        let output = Command::new(concat!(env!("AGERE_BIN_DIR"), "/agere-tui"))
            .args(args)
            .env("AGERE_HOME", &home)
            .env_remove("AGERE_EXPERIMENTAL_SHARED_APP_SERVER")
            .env("AGERE_CWD", &not_a_directory)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), "", "{args:?}");
        assert!(
            !stderr.contains("takes no session option"),
            "{args:?}: {stderr}"
        );
    }
    let _ = fs::remove_dir_all(&root);
}

/// D15: a server still registered keeps `agere status` a command after the shared app server is
/// turned off, so the user can see it and stop it.
#[test]
fn status_is_a_command_while_a_server_is_registered_with_the_flag_off() {
    use agere_tui::shared_server::registry::{Host, registry_dir};
    use std::os::fd::AsRawFd;

    let home = tempfile::tempdir().unwrap();
    let registry = registry_dir(home.path());
    fs::create_dir_all(&registry).unwrap();
    let host = Host::current();
    let registration = serde_json::json!({
        "process_id": std::process::id(), "role": "cli-shared", "build": "3.2.0+r.abc",
        "endpoint": home.path().join("gone.sock"), "startedAt": 0,
        "machineId": host.machine_id, "bootId": host.boot_id,
    });
    fs::write(registry.join("a.json"), registration.to_string()).unwrap();
    let lock = fs::File::create(registry.join("a.lock")).unwrap();
    // SAFETY: `lock` is open; the test holds it as the server's process would.
    assert_eq!(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );

    let output = Command::new(concat!(env!("AGERE_BIN_DIR"), "/agere-tui"))
        .arg("status")
        .env("AGERE_HOME", home.path())
        .env("AGERE_EXPERIMENTAL_SHARED_APP_SERVER", "0")
        .output()
        .unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{stdout} {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        stdout,
        format!(
            "Shared app server 3.2.0+r.abc (pid {}) is not taking connections: it is starting or stopping.\n",
            std::process::id()
        )
    );
    drop(lock);
}
