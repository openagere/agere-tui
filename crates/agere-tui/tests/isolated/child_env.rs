//! Process-private environment variables are scrubbed from the process and
//! never reach the spawned app-server child.

use serde_json::{Value, json};
use std::io::{BufRead, Write};

#[test]
#[ignore]
fn child_env_echo_server() {
    let env: serde_json::Map<String, Value> = std::env::vars()
        .map(|(key, value)| (key, Value::String(value)))
        .collect();
    for line in std::io::stdin().lock().lines() {
        let msg: Value = serde_json::from_str(&line.expect("stdin line")).expect("json line");
        if msg.get("id").is_none() {
            continue;
        }
        let reply = json!({"jsonrpc": "2.0", "id": msg["id"], "result": {"env": env}});
        println!("{}", serde_json::to_string(&reply).expect("reply json"));
        std::io::stdout().flush().expect("flush stdout");
    }
}

#[tokio::test]
async fn private_env_vars_do_not_reach_app_server_child() {
    crate::env::set_var("AGERE_TEST_PRIVATE_SECRET", "top-secret");
    crate::env::set_var("AGERE_TEST_PUBLIC_VAR", "visible");

    let taken = agere_tui::child_env::take_private_var("AGERE_TEST_PRIVATE_SECRET");
    assert_eq!(taken.as_deref(), Some("top-secret"));
    assert!(std::env::var_os("AGERE_TEST_PRIVATE_SECRET").is_none());

    // Even if re-inserted later, explicit stripping on child commands blocks inheritance.
    crate::env::set_var("AGERE_TEST_PRIVATE_SECRET", "reinserted");

    let launch = agere_tui::server::Launch {
        program: std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .into_owned(),
        args: vec![
            "--ignored".into(),
            "--exact".into(),
            test_name!("child_env_echo_server"),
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
    assert!(env.get("AGERE_TEST_PRIVATE_SECRET").is_none());
    assert_eq!(
        env.get("AGERE_TEST_PUBLIC_VAR").and_then(Value::as_str),
        Some("visible")
    );

    drop(child);
    crate::env::remove_var("AGERE_TEST_PRIVATE_SECRET");
    crate::env::remove_var("AGERE_TEST_PUBLIC_VAR");
}
