//! Built-in in-process mock ATP server for `--mock-server` and integration tests.

use serde_json::{Value, json};

use crate::server::{InProcTransport, Transport, method, notification};

const SESSION_ID: &str = "mock-session-1";

/// Spawn an in-process mock agent and return the client-side `InProcTransport`.
pub fn spawn_inproc() -> InProcTransport {
    let (client_side, server_side) = InProcTransport::pair();
    crate::work::spawn_daemon(run_server(server_side));
    client_side
}

struct MockState {
    seq: u64,
    event_id: u64,
    history: Vec<Value>,
}

impl MockState {
    fn next_event_id(&mut self) -> u64 {
        self.event_id += 1;
        self.event_id
    }
}

async fn run_server(mut transport: InProcTransport) {
    let mut state = MockState {
        seq: 0,
        event_id: 0,
        history: Vec::new(),
    };

    while let Ok(Some(line)) = transport.recv_line().await {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let Some(req_method) = msg.get("method").and_then(Value::as_str) else {
            continue;
        };
        let id = msg.get("id").cloned();
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));

        let (result, events, should_exit) = handle_request(req_method, &params, &mut state);

        if let Some(id) = id {
            let reply = json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": result,
            });
            if transport.send_line(reply.to_string()).await.is_err() {
                break;
            }
        }
        for (notif_method, notif_params) in events {
            let notif = json!({
                "jsonrpc": "2.0",
                "method": notif_method,
                "params": notif_params,
            });
            if transport.send_line(notif.to_string()).await.is_err() {
                return;
            }
        }
        if should_exit {
            break;
        }
    }
}

fn handle_request(
    req_method: &str,
    params: &Value,
    state: &mut MockState,
) -> (Value, Vec<(&'static str, Value)>, bool) {
    match req_method {
        method::INITIALIZE => (
            json!({
                "protocolVersion": 1,
                "serverInfo": {
                    "name": "agere-mock",
                    "version": env!("CARGO_PKG_VERSION"),
                },
                "processId": std::process::id(),
                "shellCommandSyntax": "posix",
            }),
            Vec::new(),
            false,
        ),
        method::WORKSPACE_TRUST_STATUS => (json!({ "trusted": true }), Vec::new(), false),
        method::SESSION_START | method::SESSION_READ => (
            json!({
                "state": {
                    "eventId": state.event_id,
                    "session": {
                        "id": SESSION_ID,
                        "title": "Mock Session",
                        "cwd": ".",
                    },
                    "history": state.history,
                    "turns": [],
                    "turnQueue": { "paused": false, "items": [] },
                }
            }),
            Vec::new(),
            false,
        ),
        method::RUNTIME_READ => (
            json!({
                "runtime": {
                    "ready": true,
                    "contextWindow": 128_000,
                    "config": {
                        "activeModel": {
                            "alias": "mock-echo",
                            "displayName": "Mock Echo",
                            "thinking": "off",
                        },
                        "theme": "default",
                    }
                }
            }),
            Vec::new(),
            false,
        ),
        method::CONFIG_READ => (
            json!({
                "config": {
                    "activeModel": {
                        "alias": "mock-echo",
                        "displayName": "Mock Echo",
                        "thinking": "off",
                    },
                    "theme": "default",
                }
            }),
            Vec::new(),
            false,
        ),
        method::CONFIG_EFFECTIVE_READ => (json!({ "config": {} }), Vec::new(), false),
        method::SESSION_HISTORY_LIST => (
            json!({ "items": state.history, "nextCursor": Value::Null }),
            Vec::new(),
            false,
        ),
        method::TURN_START => {
            state.seq += 1;
            let turn_id = format!("mock-turn-{}", state.seq);
            let prompt = extract_turn_start_prompt(params);
            let answer = format!("mock echo: {prompt}");
            let entry = assistant_entry(state.seq, &turn_id, &answer);
            state.history.push(entry.clone());
            let events = turn_events(state, &turn_id, None, &answer, entry);
            (json!({ "turn": { "id": turn_id } }), events, false)
        }
        method::TURN_ENQUEUE => {
            state.seq += 1;
            let queue_id = format!("mock-q-{}", state.seq);
            let turn_id = format!("mock-turn-{}", state.seq);
            let prompt = extract_enqueue_prompt(params);
            let entry_id = extract_enqueue_entry_id(params);
            let answer = format!("mock echo: {prompt}");
            let user = user_entry(state.seq, &turn_id, entry_id.as_deref(), &prompt);
            let assistant = assistant_entry(state.seq, &turn_id, &answer);
            state.history.push(user.clone());
            state.history.push(assistant.clone());
            let mut events = Vec::new();
            let q_event = state.next_event_id();
            events.push((
                notification::TURN_QUEUE_UPDATED,
                json!({
                    "eventId": q_event,
                    "sessionId": SESSION_ID,
                    "queue": { "paused": false, "items": [] },
                }),
            ));
            let u_event = state.next_event_id();
            events.push((
                notification::HISTORY_ENTRY_ADDED,
                json!({ "eventId": u_event, "sessionId": SESSION_ID, "entry": user }),
            ));
            events.extend(turn_events(
                state,
                &turn_id,
                Some(&queue_id),
                &answer,
                assistant,
            ));
            (json!({ "queueItemId": queue_id }), events, false)
        }
        method::SESSION_STOP => (json!({ "ok": true }), Vec::new(), true),
        _ => (json!({ "ok": true }), Vec::new(), false),
    }
}

fn extract_turn_start_prompt(params: &Value) -> String {
    params
        .pointer("/message/0/text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn extract_enqueue_prompt(params: &Value) -> String {
    params
        .pointer("/entries/0/content/0/text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn extract_enqueue_entry_id(params: &Value) -> Option<String> {
    params
        .pointer("/entries/0/entryId")
        .or_else(|| params.pointer("/entries/0/id"))
        .and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .map(str::to_owned)
}

fn user_entry(seq: u64, turn_id: &str, entry_id: Option<&str>, text: &str) -> Value {
    let id = entry_id
        .map(str::to_owned)
        .unwrap_or_else(|| format!("mock-user-{seq}"));
    json!({
        "id": id,
        "turnId": turn_id,
        "type": "message",
        "role": "user",
        "generationStatus": "completed",
        "content": [{ "type": "text", "text": text }],
    })
}

fn assistant_entry(seq: u64, turn_id: &str, text: &str) -> Value {
    json!({
        "id": format!("mock-assistant-{seq}"),
        "turnId": turn_id,
        "type": "message",
        "role": "assistant",
        "generationStatus": "completed",
        "content": [{ "type": "text", "text": text }],
    })
}

fn turn_events(
    state: &mut MockState,
    turn_id: &str,
    queue_item_id: Option<&str>,
    answer: &str,
    entry: Value,
) -> Vec<(&'static str, Value)> {
    let started_eid = state.next_event_id();
    let entry_eid = state.next_event_id();
    let completed_eid = state.next_event_id();
    vec![
        (
            notification::TURN_STARTED,
            json!({
                "eventId": started_eid,
                "sessionId": SESSION_ID,
                "turn": {
                    "id": turn_id,
                    "status": "running",
                    "queueItemId": queue_item_id,
                }
            }),
        ),
        (
            notification::HISTORY_ENTRY_ADDED,
            json!({ "eventId": entry_eid, "sessionId": SESSION_ID, "entry": entry }),
        ),
        (
            notification::TURN_COMPLETED,
            json!({
                "eventId": completed_eid,
                "sessionId": SESSION_ID,
                "turn": {
                    "id": turn_id,
                    "status": "completed",
                    "stopReason": "end_turn",
                    "finalAnswer": answer,
                }
            }),
        ),
    ]
}
