//! Ready-event cache writes use an isolated Agere home.

use std::sync::Arc;

use agere_tui::app::{App, Status};
use agere_tui::commands::CommandEvent;
use agere_tui::config;
use agere_tui::event_handler::apply_startup_event;
use agere_tui::server::Client;
use agere_tui::startup::{Attach, ConfigRead, Ready, StartupEvent};
use agere_tui::utils::startup_cache::StartupConfig;
use tokio::sync::mpsc;

#[tokio::test]
async fn apply_ready_event_drives_flush_pending() {
    let home = tempfile::tempdir().unwrap();
    crate::env::set_var("AGERE_HOME", home.path());
    let mut app = App::default();
    app.session.status = Status::Starting;
    app.waiting
        .push_back(agere_tui::commands::waiting::Waiting::Command(
            "/help".to_owned(),
        ));
    let before = app.view.transcript.revision();

    let (command_tx, _command_rx) = mpsc::channel::<CommandEvent>(8);
    app.command_tx = Some(command_tx);
    app.session.session_id = Some("rs-test".to_owned());

    let (config_tx, _config_rx) = mpsc::channel::<config::Loaded>(1);
    let client = Arc::new(Client::stub());
    let ready = Ready {
        startup_cache: StartupConfig::default(),
        config: ConfigRead::default(),
        state: serde_json::json!({
            "eventId": 0,
            "session": {"id": "rs-test"},
        }),
        attach: Attach::Started,
        runtime: serde_json::json!({"runtime": {}}),
        is_cold_start: true,
        settled: None,
        prepared: None,
        absorbed: Vec::new(),
    };

    apply_startup_event(
        &mut app,
        &client,
        &config_tx,
        StartupEvent::Ready(Box::new(ready)),
    );

    assert!(matches!(app.session.status, Status::Ready));
    assert!(agere_tui::commands::waiting::next_command(&app).is_none());
    assert!(app.view.transcript.revision() > before);
    assert!(home.path().join("ui_startup_config.json").exists());
}
