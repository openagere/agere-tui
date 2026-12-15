//! Unit tests for the built-in in-process mock server.

use std::sync::Arc;

use agere_tui::app::{App, Status};
use agere_tui::cli::StartupResume;
use agere_tui::event_handler::apply_startup_event;
use agere_tui::mock_server;
use agere_tui::server::{method, notification, AgentConfig, Client, PublicSessionState};
use agere_tui::startup::{handshake, HandshakeParams};
use serde_json::json;
use tokio::sync::mpsc;

#[tokio::test]
async fn mock_server_completes_initialize_session_turn_and_stop() {
    let transport = mock_server::spawn_inproc();
    let (client, mut notifs, _crash) = Client::from_transport(Box::new(transport));

    let init = client.request(method::INITIALIZE, json!({})).await.unwrap();
    assert_eq!(init["serverInfo"]["name"], "agere-mock");

    let started = client
        .request(method::SESSION_START, json!({}))
        .await
        .unwrap();
    let state: PublicSessionState = serde_json::from_value(started["state"].clone()).unwrap();
    assert_eq!(state.session.id, "mock-session-1");
    assert_eq!(state.event_id, 0);

    let turn = client
        .request(
            method::TURN_START,
            json!({ "sessionId": "mock-session-1", "message": [{ "type": "text", "text": "ping" }] }),
        )
        .await
        .unwrap();
    assert_eq!(turn["turn"]["id"], "mock-turn-1");

    let mut saw_completed = false;
    let mut saw_echo = false;
    for _ in 0..3 {
        let notif = notifs.recv().await.unwrap();
        if notif.method == notification::HISTORY_ENTRY_ADDED {
            let text = notif.params["entry"]["content"][0]["text"]
                .as_str()
                .unwrap_or("");
            if text == "mock echo: ping" {
                saw_echo = true;
            }
        }
        if notif.method == notification::TURN_COMPLETED {
            assert_eq!(notif.params["turn"]["finalAnswer"], "mock echo: ping");
            saw_completed = true;
        }
    }
    assert!(saw_echo && saw_completed);

    let stopped = client
        .request(method::SESSION_STOP, json!({}))
        .await
        .unwrap();
    assert_eq!(stopped["ok"], true);
}

#[tokio::test]
async fn mock_server_boots_interactive_app_to_ready_status() {
    let transport = mock_server::spawn_inproc();
    let (client, _notifs, _crash) = Client::from_transport(Box::new(transport));
    let client = Arc::new(client);
    let (events_tx, mut events_rx) = mpsc::channel(8);
    let (_trust_tx, trust_rx) = mpsc::channel::<String>(1);

    let params = HandshakeParams {
        cwd: Some(".".into()),
        show_unready_config: true,
        resume: StartupResume::None,
        agent_config: AgentConfig {
            trust_workspace: true,
            ..Default::default()
        },
        start_model: Default::default(),
        notifications: None,
        pre_initialized: None,
        trust_already_resolved: true,
    };
    handshake(client.clone(), events_tx, trust_rx, params).await;

    let mut app = App::default();
    let (config_tx, _config_rx) = mpsc::channel(4);
    while let Ok(event) = events_rx.try_recv() {
        apply_startup_event(&mut app, &client, &config_tx, event);
    }

    assert_eq!(
        app.session.startup_error, None,
        "unexpected startup error: {:?}",
        app.session.startup_error
    );
    assert!(
        matches!(app.session.status, Status::Ready),
        "expected Status::Ready"
    );
    assert_eq!(app.session.session_id.as_deref(), Some("mock-session-1"));
}

#[tokio::test]
async fn mock_server_enqueue_echoes_client_entry_id_and_monotonic_events() {
    let transport = mock_server::spawn_inproc();
    let (client, mut notifs, _crash) = Client::from_transport(Box::new(transport));

    client.request(method::INITIALIZE, json!({})).await.unwrap();
    client
        .request(method::SESSION_START, json!({}))
        .await
        .unwrap();

    let enq = client
        .request(
            method::TURN_ENQUEUE,
            json!({
                "idempotencyKey": "idem-1",
                "sessionId": "mock-session-1",
                "entries": [{
                    "entryId": "client-entry-42",
                    "role": "user",
                    "annotations": {},
                    "content": [{ "type": "text", "text": "hello world" }]
                }]
            }),
        )
        .await
        .unwrap();
    assert_eq!(enq["queueItemId"], "mock-q-1");

    let mut methods = Vec::new();
    let mut prev_eid = 0u64;
    let mut user_id = None;
    for _ in 0..5 {
        let notif = notifs.recv().await.unwrap();
        let eid = notif.params["eventId"].as_u64().unwrap();
        assert!(eid > prev_eid, "eventId must increase strictly");
        prev_eid = eid;
        if notif.method == notification::HISTORY_ENTRY_ADDED
            && notif.params["entry"]["role"] == "user"
        {
            user_id = notif.params["entry"]["id"].as_str().map(str::to_owned);
        }
        methods.push(notif.method);
    }

    assert_eq!(user_id.as_deref(), Some("client-entry-42"));
    assert_eq!(
        methods,
        vec![
            notification::TURN_QUEUE_UPDATED,
            notification::HISTORY_ENTRY_ADDED,
            notification::TURN_STARTED,
            notification::HISTORY_ENTRY_ADDED,
            notification::TURN_COMPLETED,
        ]
    );
}
