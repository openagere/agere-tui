//! `agere.startup` waits for the first frame; separate binary for the process-global startup clock.

use agere_tui::app::App;
use agere_tui::event_handler::flush_startup_telemetry;
use agere_tui::startup::{StartupRecorder, mark_first_draw};
use agere_tui::telemetry::{self, TelemetryEvent, event};
use serde_json::json;
use tokio::sync::mpsc;

#[test]
fn startup_event_is_held_until_the_first_frame_then_sent_once() {
    let _clock = StartupRecorder::new();
    let mut app = App::default();
    let (tx, mut rx) = mpsc::channel::<TelemetryEvent>(telemetry::TELEMETRY_CHANNEL_CAP);
    app.telemetry_tx = Some(tx);
    app.session.startup_telemetry = Some(telemetry::bmap(json!({"is_cold_start": false})));

    flush_startup_telemetry(&mut app);
    assert!(
        rx.try_recv().is_err(),
        "a worktree run replays Ready before its first draw"
    );

    mark_first_draw();
    flush_startup_telemetry(&mut app);
    let startup = rx.try_recv().expect("sent once the frame is painted");
    assert_eq!(startup.name, event::STARTUP);
    assert!(startup.properties["first_frame_duration_ms"].is_u64());

    flush_startup_telemetry(&mut app);
    assert!(rx.try_recv().is_err(), "sent only once");
}
