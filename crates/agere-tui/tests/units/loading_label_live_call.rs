//! The loading line names the call still running once another call settles or a row lands.

use agere_tui::app::{App, Status};
use serde_json::{Value, json};

use crate::support::notify;

fn call(id: &str, status_text: &str) -> Value {
    json!({"id": id, "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
           "detail": {"kind": "shell", "display": {"statusText": status_text}},
           "state": {"status": "running"}})
}

fn running(calls: &[Value]) -> App {
    let mut app = App::default();
    app.set_status(Status::Ready);
    notify(
        &mut app,
        "turn/started",
        json!({"turn": {"id": "t1", "status": "running"}}),
    );
    for entry in calls {
        notify(&mut app, "history/entryAdded", json!({"entry": entry}));
    }
    app
}

fn settle(app: &mut App, id: &str) {
    let patch = json!([
        {"op": "replace", "path": "/state", "value": {"status": "completed"}},
        {"op": "replace", "path": "/generationStatus", "value": "completed"},
    ]);
    notify(
        app,
        "history/entryUpdated",
        json!({"entryId": id, "patch": patch}),
    );
}

#[test]
fn a_settled_call_hands_the_label_to_the_call_still_running() {
    let mut app = running(&[call("b", "Running command"), call("w", "Searching the web")]);
    assert_eq!(app.view.loading.label(), "Running 2 tools");

    settle(&mut app, "w");
    assert_eq!(app.view.loading.label(), "Running command");

    settle(&mut app, "b");
    assert_eq!(app.view.loading.label(), "Generating");
}

#[test]
fn a_steer_keeps_the_running_call_label() {
    let mut app = running(&[call("b", "Running command")]);
    let steer = json!({"id": "s1", "type": "message", "role": "user", "turnId": "t1",
                       "source": "turn_steer", "content": [{"type": "text", "text": "next"}]});
    notify(&mut app, "history/entryAdded", json!({"entry": steer}));
    assert_eq!(app.view.loading.label(), "Running command");
}

#[test]
fn missing_or_blank_status_text_falls_back_by_kind() {
    let blank = json!({"id": "b1", "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
                       "detail": {"kind": "shell", "display": {"statusText": "   "}},
                       "state": {"status": "running"}});
    let mut app = running(&[blank]);
    assert_eq!(app.view.loading.label(), "Running command");

    let missing_read = json!({"id": "r1", "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
                              "detail": {"kind": "file_read", "display": {}},
                              "state": {"status": "running"}});
    notify(
        &mut app,
        "history/entryAdded",
        json!({"entry": missing_read}),
    );
    assert_eq!(app.view.loading.label(), "Running 2 tools");

    settle(&mut app, "b1");
    assert_eq!(app.view.loading.label(), "Reading file");

    let connector = json!({"id": "c1", "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
                           "detail": {"kind": "tool", "toolName": "connector_web_search.web_search", "display": {"statusText": "Calling connector"}},
                           "state": {"status": "running"}});
    settle(&mut app, "r1");
    notify(&mut app, "history/entryAdded", json!({"entry": connector}));
    assert_eq!(app.view.loading.label(), "Searching the web");

    notify(
        &mut app,
        "history/entryUpdated",
        json!({"entryId": "c1", "patch": [{"op": "replace", "path": "/state/outputText", "value": "chunk"}]}),
    );
    assert_eq!(app.view.loading.label(), "Searching the web");

    settle(&mut app, "c1");
    assert_eq!(app.view.loading.label(), "Generating");
}

#[test]
fn hook_completed_and_retry_clear_restore_running_tool_or_generating() {
    let mut app = running(&[call("b", "Running command")]);
    let hook_start = json!({"id": "h1", "type": "notice", "turnId": "t1",
                            "detail": {"kind": "hook_started", "hookName": "lint"}});
    let hook_done = json!({"id": "h2", "type": "notice", "turnId": "t1",
                           "detail": {"kind": "hook_completed", "hookName": "lint"}});
    notify(&mut app, "history/entryAdded", json!({"entry": hook_start}));
    assert_eq!(app.view.loading.label(), "Running hook lint");
    notify(&mut app, "history/entryAdded", json!({"entry": hook_done}));
    assert_eq!(app.view.loading.label(), "Running command");

    let snap = |retrying: Value| json!({"sessionId": "s", "state": {"eventId": 1, "session": {"id": "s"}, "history": null, "retrying": retrying}});
    app.session.session_id = Some("s".into());
    notify(&mut app, "session/snapshot", snap(json!({"turnId": "t1"})));
    assert_eq!(app.view.loading.label(), "Retrying");
    notify(&mut app, "session/snapshot", snap(Value::Null));
    assert_eq!(app.view.loading.label(), "Running command");

    let stale = json!({"id": "old", "type": "effect", "turnId": "t0", "generationStatus": "in_progress",
                       "detail": {"kind": "shell", "display": {"statusText": "Old tool"}},
                       "state": {"status": "running"}});
    let mut idle = App::default();
    idle.session.session_id = Some("s".into());
    idle.set_status(Status::Ready);
    notify(&mut idle, "history/entryAdded", json!({"entry": stale}));
    notify(
        &mut idle,
        "turn/started",
        json!({"turn": {"id": "t1", "status": "running"}}),
    );
    notify(&mut idle, "session/snapshot", snap(json!({"turnId": "t1"})));
    notify(&mut idle, "session/snapshot", snap(Value::Null));
    assert_eq!(idle.view.loading.label(), "Generating");
}

#[test]
fn parallel_tools_and_wait_are_order_independent_and_ignore_output_chunks() {
    let wait = json!({"id": "wt", "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
                      "detail": {"kind": "tool", "toolName": "self.wait"},
                      "state": {"status": "running"}});
    let a = running(&[call("b", "Running command"), wait.clone()]);
    let b = running(&[wait, call("b", "Running command")]);
    assert_eq!(a.view.loading.label(), "Running command");
    assert_eq!(b.view.loading.label(), "Running command");

    let mut parallel = running(&[call("b1", "First"), call("b2", "Second")]);
    assert_eq!(parallel.view.loading.label(), "Running 2 tools");
    for i in 0..100 {
        let patch =
            json!([{"op": "replace", "path": "/state/outputText", "value": format!("line {i}\n")}]);
        notify(
            &mut parallel,
            "history/entryUpdated",
            json!({"entryId": "b1", "patch": patch}),
        );
    }
    assert_eq!(parallel.view.loading.label(), "Running 2 tools");
}

#[test]
fn reasoning_text_deltas_keep_thinking_until_settled() {
    let mut app = App::default();
    app.set_status(Status::Ready);
    app.view.transcript.set_show_reasoning(false);
    notify(
        &mut app,
        "turn/started",
        json!({"turn": {"id": "t1", "status": "running"}}),
    );
    let reason = json!({"id": "r1", "type": "reasoning", "turnId": "t1",
                        "generationStatus": "in_progress", "text": "step 1"});
    notify(&mut app, "history/entryAdded", json!({"entry": reason}));
    assert_eq!(app.view.loading.label(), "Thinking");

    notify(
        &mut app,
        "history/entryUpdated",
        json!({"entryId": "r1", "patch": [{"op": "replace", "path": "/text", "value": "step 1 and 2"}]}),
    );
    assert_eq!(app.view.loading.label(), "Thinking");

    let answer = json!({"id": "a1", "type": "message", "role": "assistant", "turnId": "t1",
                        "content": [{"type": "text", "text": "Done"}]});
    notify(&mut app, "history/entryAdded", json!({"entry": answer}));
    assert_eq!(app.view.loading.label(), "Generating");
}
