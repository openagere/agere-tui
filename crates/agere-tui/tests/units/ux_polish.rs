//! Animations keep advancing while the terminal is unfocused.

use agere_tui::app::{App, Status};
use agere_tui::event_loop::tick_spin;

#[test]
fn terminal_blur_keeps_the_spin_alive() {
    let mut app = App::default();
    app.set_status(Status::Generating {
        since: agere_tui::clock::now(),
    });

    assert!(tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 1);

    app.terminal_notifier.set_focus(false);
    app.set_app_focus(false);
    assert!(!app.view.app_focus);
    assert!(tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 2);
}
