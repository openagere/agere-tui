//! Screen selection: painted cells no region claims select from the frame, and its structure is chrome.

use crossterm::event::{MouseButton, MouseEventKind};

use agere_tui::app::{App, Severity};
use agere_tui::selection::RegionId;

use crate::support::{column, redraw, rows, send_mouse};

/// The painted app, and the first cell of the notice's text.
fn painted() -> (App, (u16, u16)) {
    let mut app = App::default();
    agere_tui::ui::notice::show_sticky(
        &mut app,
        Severity::Warning,
        "Slash commands cannot be queued",
    );
    let rows = rows(&redraw(&mut app));
    let y = rows
        .iter()
        .position(|line| line.contains("Slash commands"))
        .expect("painted");
    (app, (column(&rows[y], "Slash commands"), y as u16))
}

#[test]
fn the_frames_structure_is_chrome_a_screen_selection_skips() {
    let (app, text) = painted();
    assert!(
        agere_tui::selection::screen::selectable(&app, text),
        "painted text is selectable"
    );
    let chrome = app
        .view
        .screen_selection_chrome
        .first()
        .copied()
        .expect("the frame painted structure");
    let cell = (chrome.1, chrome.0);
    assert!(
        !agere_tui::selection::screen::selectable(&app, cell),
        "structure is chrome a screen selection skips"
    );
}

#[test]
fn a_screen_selection_copies_the_text_of_the_painted_frame() {
    let (mut app, at) = painted();
    agere_tui::selection::screen::press(&mut app, at, None);
    // A screen selection stops before the cell under the pointer, so the drag ends one past "Slash".
    agere_tui::selection::drag(&mut app, (at.0 + 5, at.1));
    redraw(&mut app);
    let selection = app.selection.region.as_ref().expect("a selection");
    assert_eq!(selection.owner, RegionId::Screen);
    assert_eq!(selection.text, "Slash");
}

#[test]
fn a_click_on_the_frame_clears_the_screen_selection_and_keeps_the_press() {
    let (mut app, at) = painted();
    agere_tui::selection::screen::press(&mut app, at, None);
    send_mouse(
        &mut app,
        crate::support::mouse(MouseEventKind::Down(MouseButton::Left), at.0, at.1),
    );
    send_mouse(
        &mut app,
        crate::support::mouse(MouseEventKind::Up(MouseButton::Left), at.0, at.1),
    );
    redraw(&mut app);
    assert!(!agere_tui::selection::screen::dragging(&app));
}
