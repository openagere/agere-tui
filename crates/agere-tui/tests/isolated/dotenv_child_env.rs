//! End to end for the `.env` strip: the app-server child must not inherit
//! the keys the client's dotenv load set — the child re-derives the file
//! itself. Spawns this binary as the child through the real `Client::spawn`,
//! so the `env_remove` wiring is exercised, not assumed.

use crate::common::self_exec::{reply, self_launch};
use serde_json::{Value, json};
use std::io::BufRead;

/// Child half: answer every request with this process's environment.
#[test]
#[ignore]
fn dotenv_env_echo_server() {
    let env: serde_json::Map<String, Value> = std::env::vars()
        .map(|(key, value)| (key, Value::String(value)))
        .collect();
    for line in std::io::stdin().lock().lines() {
        let msg: Value = serde_json::from_str(&line.expect("stdin line")).expect("json line");
        if msg.get("id").is_none() {
            continue;
        }
        reply(&msg["id"], json!({"env": env}));
    }
}

#[tokio::test]
async fn client_spawn_strips_the_dotenv_set_keys() {
    let home = tempfile::tempdir().expect("temp home");
    std::fs::write(home.path().join(".env"), "DOTENV_CHILD_FILE=from-file\n").expect(".env");
    crate::env::set_var("AGERE_HOME", home.path());
    crate::env::set_var("DOTENV_CHILD_SHELL", "from-shell");
    agere_tui::credentials::dotenv::load_dotenv_values();

    let launch = self_launch(&test_name!("dotenv_env_echo_server"));
    let (client, child, _notifications, _crash) = agere_tui::server::Client::spawn(launch)
        .await
        .expect("spawn echo child");

    let env = client
        .request("test/env", json!({}))
        .await
        .expect("env echo")["env"]
        .as_object()
        .expect("env object")
        .clone();
    // The dotenv-set key never reached the child...
    assert!(
        env.get("DOTENV_CHILD_FILE").is_none(),
        "the child must re-derive .env itself: {:?}",
        env.get("DOTENV_CHILD_FILE")
    );
    // ...while a shell-set key still does.
    assert_eq!(
        env.get("DOTENV_CHILD_SHELL").and_then(Value::as_str),
        Some("from-shell")
    );
    // Interactive spawns also cap glibc arenas to 2 unless the user set one.
    assert_eq!(
        env.get("MALLOC_ARENA_MAX").and_then(Value::as_str),
        Some("2")
    );
    assert_eq!(
        env.get("AGERE_INTERNAL_MALLOC_ARENA_DEFAULT")
            .and_then(Value::as_str),
        Some("1")
    );

    // Child shares the client's AGERE_HOME.
    assert_eq!(
        env.get("AGERE_HOME").and_then(Value::as_str),
        home.path().to_str()
    );
    drop(child);
    crate::env::remove_var("AGERE_HOME");
    crate::env::remove_var("DOTENV_CHILD_FILE");
    crate::env::remove_var("DOTENV_CHILD_SHELL");
    drop(home);
}

/// A `AGERE_HOME` set by `.env` is the home the CLI hashed into the shared server's key: the
/// detached server gets it too, not python-dotenv's own reading of the file.
#[cfg(unix)]
#[test]
fn spawn_detached_keeps_the_agere_home_the_dotenv_load_set() {
    let user_home = tempfile::tempdir().expect("temp HOME");
    let agere_home = user_home.path().join(".agere");
    std::fs::create_dir(&agere_home).expect(".agere");
    let chosen = user_home.path().join("chosen-home");
    std::fs::write(
        agere_home.join(".env"),
        format!("AGERE_HOME={}\n", chosen.display()),
    )
    .expect(".env");
    crate::env::remove_var("AGERE_HOME");
    // The user's own setting would replace the default the assert below expects.
    crate::env::remove_var("MALLOC_ARENA_MAX");
    crate::env::set_var("HOME", user_home.path());
    agere_tui::credentials::dotenv::load_dotenv_values();
    assert!(agere_tui::credentials::dotenv::dotenv_set_keys().contains(&"AGERE_HOME".to_owned()));

    let seen = user_home.path().join("seen");
    let launch = agere_tui::server::Launch {
        program: "/bin/sh".into(),
        args: vec![
            "-c".into(),
            r#"printf '%s\n%s\n%s' "$AGERE_HOME" "${MALLOC_ARENA_MAX-unset}" "${AGERE_INTERNAL_MALLOC_ARENA_DEFAULT-unset}" > "$0""#.into(),
            seen.display().to_string(),
        ],
        cwd: None,
        env: Default::default(),
    };
    let mut child = agere_tui::shared_server::spawn::spawn_detached(
        &agere_tui::shared_server::spawn::SpawnParams {
            launch: &launch,
            build: "3.2.0+r.0123456789ab",
            run_dir: user_home.path(),
            agere_home: &chosen,
            cwd: user_home.path(),
        },
    )
    .expect("spawn");
    assert!(child.wait().expect("wait").success());
    // The detached server also gets the arena default and its marker, as a private server does.
    assert_eq!(
        std::fs::read_to_string(&seen).expect("seen"),
        format!("{0}\n2\n1", chosen.display())
    );
    crate::env::remove_var("AGERE_HOME");
}

#[tokio::test]
async fn client_spawn_preserves_caller_malloc_arena_max() {
    crate::env::set_var("MALLOC_ARENA_MAX", "8");
    let launch = agere_tui::server::Launch {
        program: std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        args: vec![
            "--ignored".into(),
            "--exact".into(),
            test_name!("dotenv_env_echo_server"),
            "--nocapture".into(),
        ],
        cwd: None,
        env: Default::default(),
    };
    let (client, child, _notifications, _crash) = agere_tui::server::Client::spawn(launch)
        .await
        .expect("spawn echo child");

    let env = client
        .request("test/env", json!({}))
        .await
        .expect("env echo")["env"]
        .as_object()
        .expect("env object")
        .clone();
    assert_eq!(
        env.get("MALLOC_ARENA_MAX").and_then(Value::as_str),
        Some("8")
    );
    assert!(env.get("AGERE_INTERNAL_MALLOC_ARENA_DEFAULT").is_none());

    drop(child);
    crate::env::remove_var("MALLOC_ARENA_MAX");
}
