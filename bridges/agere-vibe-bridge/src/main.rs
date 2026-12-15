//! Standalone stdio ATP <-> Agere Vibe (`vibe-app-server`) protocol bridge.

mod translate;

use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use translate::{
    translate_client_request, translate_upstream_message, upstream_env, ClientToVibe,
};

type PendingRequests = Arc<Mutex<HashMap<String, (String, Option<String>)>>>;

// Standalone bridge binary outside agere-client spawns its I/O pumps directly on tokio.
#[allow(clippy::disallowed_methods)]
#[tokio::main]
async fn main() -> Result<()> {
    let cmd_str = parse_vibe_cmd();
    let mut parts = cmd_str.split_whitespace();
    let program = parts.next().context("empty vibe-app-server command")?;
    let args: Vec<&str> = parts.collect();

    let mut child = Command::new(program)
        .args(args)
        .envs(upstream_env(std::env::vars()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .with_context(|| format!("spawn `{cmd_str}`"))?;

    let mut child_stdin = child.stdin.take().context("child stdin")?;
    let child_stdout = child.stdout.take().context("child stdout")?;

    let (client_tx, mut client_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let pending_methods: PendingRequests = Arc::new(Mutex::new(HashMap::new()));

    let writer_task = tokio::spawn(async move {
        let mut stdout = tokio::io::stdout();
        while let Some(line) = client_rx.recv().await {
            if stdout.write_all(line.as_bytes()).await.is_err() {
                break;
            }
            if stdout.write_all(b"\n").await.is_err() {
                break;
            }
            let _ = stdout.flush().await;
        }
    });

    let pending_up = pending_methods.clone();
    let upstream_tx = client_tx.clone();
    let upstream_task = tokio::spawn(async move {
        let mut lines = BufReader::new(child_stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(msg) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let msg = {
                let mut pending = pending_up.lock().unwrap();
                translate_upstream_message(msg, &mut pending)
            };
            let _ = upstream_tx.send(msg.to_string());
        }
    });

    let mut stdin_lines = BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(line)) = stdin_lines.next_line().await {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(method) = msg.get("method").and_then(Value::as_str) else {
            continue;
        };
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));
        match translate_client_request(method, &params) {
            ClientToVibe::SyntheticResult(result) => {
                if let Some(id) = msg.get("id") {
                    let reply = json!({ "jsonrpc": "2.0", "id": id, "result": result });
                    let _ = client_tx.send(reply.to_string());
                }
            }
            ClientToVibe::Forward {
                method: fwd_method,
                params: fwd_params,
            } => {
                if let Some(id_key) = msg.get("id").map(ToString::to_string) {
                    let catalog_id = params
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    pending_methods
                        .lock()
                        .unwrap()
                        .insert(id_key, (method.to_owned(), catalog_id));
                }
                let mut forwarded = msg.clone();
                if let Some(obj) = forwarded.as_object_mut() {
                    obj.insert("method".into(), Value::String(fwd_method));
                    obj.insert("params".into(), fwd_params);
                }
                let wire = forwarded.to_string();
                let _ = child_stdin.write_all(wire.as_bytes()).await;
                let _ = child_stdin.write_all(b"\n").await;
                let _ = child_stdin.flush().await;
            }
        }
    }

    drop(child_stdin);
    let _ = child.wait().await;
    drop(client_tx);
    let _ = upstream_task.await;
    let _ = writer_task.await;
    Ok(())
}

fn parse_vibe_cmd() -> String {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--vibe-cmd" {
            if let Some(cmd) = args.next() {
                return cmd;
            }
        }
    }
    std::env::var("AGERE_APP_SERVER_CMD")
        .unwrap_or_else(|_| "uv run --quiet vibe-app-server --cli-plugins".to_owned())
}
