//! Terminal focus-gated animation pause.

use agere_tui::app::{App, Status};
use agere_tui::event_loop::{animations_enabled, tick_spin};
use agere_tui::server::{PublicChildSession, SessionStatus};
use agere_tui::subagents;

#[test]
fn terminal_blur_pauses_spin_while_subagent_list_keeps_it_alive() {
    let mut app = App::default();
    app.set_status(Status::Generating {
        since: agere_tui::clock::now(),
    });
    app.subagents.replace_child_session(PublicChildSession {
        id: "child-1".into(),
        status: SessionStatus::Running,
        ..Default::default()
    });
    subagents::refresh(&mut app);

    assert!(animations_enabled(&app));
    assert!(tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 1);

    app.terminal_notifier.set_focus(false);
    app.set_app_focus(false);
    assert!(!animations_enabled(&app));
    assert!(!tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 1);

    app.terminal_notifier.set_focus(true);
    app.set_app_focus_from_terminal(true);
    subagents::focus_first(&mut app);
    assert!(!app.view.app_focus);
    assert!(animations_enabled(&app));
    assert!(tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 2);
}
