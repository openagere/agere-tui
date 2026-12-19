//! Ctrl+X navigation mode: the chips, then the footer's cwd, model, thinking level, mode and context.

use agere_tui::app::{App, Status};
use agere_tui::focus::Focus;
use agere_tui::rail::nav::{self, Chrome};
use agere_tui::rail::{self, Item};
use crossterm::event::KeyCode;
use serde_json::json;

use crate::rail::with_items;
use crate::support::{ctrl, press, redraw, row, send_key};

/// A ready session with two approval policies, painted at 80x24.
pub fn ready(mut app: App) -> App {
    agere_tui::agents::apply_runtime(
        &mut app,
        &json!({"runtime": {
        "activeApprovalPolicy": {"name": "ask", "displayName": "Ask"},
        "approvalPolicies": [
            {"name": "ask", "displayName": "Ask", "description": "Ask before every tool"},
            {"name": "accept-edits", "displayName": "Accept edits"},
        ]}}),
    );
    app.session.session_id = Some("session".into());
    app.session.cwd = Some("/tmp/project".into());
    app.session.tokens = (0, 600_000);
    app.session.startup_config.active_model = "agere-medium-3.5[high]".into();
    app.session.startup_config.default_approval_policy = "ask".into();
    app.set_status(Status::Ready);
    redraw(&mut app);
    app
}

#[test]
fn without_chips_ctrl_x_lands_on_the_cwd_and_the_arrows_walk_the_footer() {
    let mut app = ready(App::default());
    send_key(&mut app, ctrl('x'));
    assert_eq!(app.focus(), Focus::Rail);
    assert_eq!(
        nav::focused(&app),
        Some(Chrome::Cwd),
        "the footer's first target"
    );

    press(&mut app, KeyCode::Right);
    assert_eq!(nav::focused(&app), Some(Chrome::Model));
    press(&mut app, KeyCode::Right);
    assert_eq!(nav::focused(&app), Some(Chrome::Thinking));
    press(&mut app, KeyCode::Char('l'));
    assert_eq!(nav::focused(&app), Some(Chrome::Mode));
    press(&mut app, KeyCode::Right);
    assert_eq!(nav::focused(&app), Some(Chrome::Context));
    press(&mut app, KeyCode::Right);
    assert_eq!(nav::focused(&app), Some(Chrome::Cwd), "a row wraps");

    press(&mut app, KeyCode::Esc);
    assert_eq!(app.focus(), Focus::Composer);
    assert_eq!(nav::focused(&app), None);
}

#[test]
fn a_target_the_frame_no_longer_paints_hands_the_arrows_to_a_painted_one() {
    let mut app = ready(App::default());
    send_key(&mut app, ctrl('x'));
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Right);
    assert_eq!(nav::focused(&app), Some(Chrome::Thinking));
    app.session.startup_config.active_model = "agere-medium-3.5".into();
    redraw(&mut app);
    assert_eq!(
        nav::focused(&app),
        Some(Chrome::Cwd),
        "the first painted target takes the focus"
    );
    press(&mut app, KeyCode::Right);
    assert_eq!(nav::focused(&app), Some(Chrome::Model));
    press(&mut app, KeyCode::Right);
    assert_eq!(
        nav::focused(&app),
        Some(Chrome::Mode),
        "the arrows still move past the gone thinking level"
    );
}

#[test]
fn without_mouse_capture_ctrl_x_is_named_once_whatever_the_rail_shows() {
    let named = |app: &mut App| {
        let buffer = redraw(app);
        let text: String = (0..buffer.area.height).map(|y| row(&buffer, y)).collect();
        text.matches("Ctrl+X").count()
    };
    let mut app = ready(App::default());
    app.session.startup_config.enable_mouse_capture = false;
    assert_eq!(named(&mut app), 1, "the composer names it without chips");

    let mut app = ready(with_items(false));
    app.session.startup_config.enable_mouse_capture = false;
    redraw(&mut app);
    assert_eq!(
        named(&mut app),
        1,
        "the rail's lead hint names it; the composer does not repeat it"
    );
}

#[tokio::test]
async fn enter_saves_the_default_only_once_the_switch_succeeds() {
    let mut app = ready(App::default());
    agere_tui::mode_picker::open(&mut app);
    press(&mut app, KeyCode::Char('j'));
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.mode_picker.pending_default.as_deref(),
        Some("accept-edits")
    );
    agere_tui::mode_picker::switched(&mut app, &crate::support::stub(), "accept-edits", false);
    assert_eq!(
        app.mode_picker.pending_default, None,
        "a refused switch saves nothing"
    );

    agere_tui::mode_picker::open(&mut app);
    press(&mut app, KeyCode::Char('s'));
    assert_eq!(app.mode_picker.pending_default, None, "s never saves");

    app.agents.desired = Some("accept-edits".into());
    agere_tui::mode_picker::open(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(
        app.mode_picker.pending_default.as_deref(),
        Some("accept-edits"),
        "a mode still switching waits for its answer before it is saved"
    );
}

#[test]
fn up_from_the_title_reaches_the_chips_and_down_comes_back() {
    let mut app = ready(with_items(false));
    send_key(&mut app, ctrl('x'));
    assert_eq!(rail::selected(&app), Some(Item::Goal), "chips come first");
    press(&mut app, KeyCode::Down);
    assert!(
        nav::focused(&app).is_some(),
        "Down leaves the chips for the title"
    );
    press(&mut app, KeyCode::Up);
    assert_eq!(nav::focused(&app), None);
    assert_eq!(app.focus(), Focus::Rail);
}

#[test]
fn the_focused_target_shows_its_keys_on_the_composer_border() {
    let mut app = ready(App::default());
    send_key(&mut app, ctrl('x'));
    assert_eq!(nav::focused(&app), Some(Chrome::Cwd));
    let buffer = redraw(&mut app);
    let text: Vec<String> = (0..buffer.area.height).map(|y| row(&buffer, y)).collect();
    assert!(
        text.iter()
            .any(|line| line.contains("↑↓←→/hjkl navigate  Enter copy  Esc leave")),
        "{text:#?}"
    );
}

#[test]
fn enter_on_the_mode_opens_the_mode_picker_on_the_running_mode() {
    let mut app = ready(App::default());
    send_key(&mut app, ctrl('x'));
    press(&mut app, KeyCode::Left);
    press(&mut app, KeyCode::Left);
    assert_eq!(nav::focused(&app), Some(Chrome::Mode));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.focus(), Focus::ModePicker);
    assert_eq!(app.mode_picker.list.selected(), 0);

    let buffer = redraw(&mut app);
    let text: Vec<String> = (0..buffer.area.height).map(|y| row(&buffer, y)).collect();
    assert!(
        text.iter().any(|line| line.contains("› ask default")),
        "{text:#?}"
    );
    assert!(
        text.iter()
            .any(|line| line.contains("Enter save  s session only")),
        "{text:#?}"
    );

    press(&mut app, KeyCode::Esc);
    assert_eq!(
        app.focus(),
        Focus::Rail,
        "closing the picker returns to navigation"
    );
    assert_eq!(nav::focused(&app), Some(Chrome::Mode));
}

#[tokio::test]
async fn enter_and_s_in_the_mode_picker_switch_the_session() {
    for code in [KeyCode::Enter, KeyCode::Char('s')] {
        let mut app = ready(App::default());
        agere_tui::mode_picker::open(&mut app);
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, code);
        assert!(!app.mode_picker.open);
        assert_eq!(agere_tui::agents::displayed(&app).name, "accept-edits");
    }
}

#[test]
fn a_letter_that_is_no_target_leaves_and_types_into_the_prompt() {
    let mut app = ready(App::default());
    send_key(&mut app, ctrl('x'));
    press(&mut app, KeyCode::Char('q'));
    assert_eq!(app.focus(), Focus::Composer);
    assert_eq!(app.chat_input.input, "q");
}

#[test]
fn entering_navigation_mode_records_one_event_per_stay() {
    let mut app = ready(App::default());
    let (tx, mut rx) = tokio::sync::mpsc::channel(agere_tui::telemetry::TELEMETRY_CHANNEL_CAP);
    app.telemetry_tx = Some(tx);
    let mut entries = || {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|event| event.name == agere_tui::telemetry::event::NAVIGATION_MODE_STARTED)
            .map(|event| event.properties)
            .collect::<Vec<_>>()
    };

    send_key(&mut app, ctrl('x'));
    send_key(&mut app, ctrl('x'));
    let first = entries();
    assert_eq!(first.len(), 1, "Ctrl+X inside the mode is no new entry");
    assert_eq!(first[0]["landed_on"], "input_box");
    assert_eq!(first[0]["has_mouse_capture"], true);

    press(&mut app, KeyCode::Esc);
    send_key(&mut app, ctrl('x'));
    assert_eq!(entries().len(), 1, "leaving and coming back is a new entry");
}

#[test]
fn enter_on_the_model_names_why_the_session_cannot_take_it() {
    let mut app = ready(App::default());
    crate::support::compacting(&mut app);
    send_key(&mut app, ctrl('x'));
    press(&mut app, KeyCode::Right);
    press(&mut app, KeyCode::Enter);
    let notice = crate::feedback_support::notice_text(&app).unwrap_or_default();
    assert!(notice.contains("wait for the current job"), "{notice:?}");

    app.operation = None;
    app.set_status(Status::Starting);
    press(&mut app, KeyCode::Enter);
    let notice = crate::feedback_support::notice_text(&app).unwrap_or_default();
    assert!(notice.contains("not ready"), "{notice:?}");
}

#[test]
fn ctrl_x_over_an_open_window_leaves_the_composer_targets_alone() {
    let mut app = ready(with_items(false));
    rail::open(&mut app, &crate::support::stub(), Item::Goal);
    app.rail.hidden = rail::items(&app);
    send_key(&mut app, ctrl('x'));
    assert_eq!(
        app.rail.chrome, None,
        "no chip fits, yet the window keeps the keyboard"
    );
    assert_eq!(app.focus(), Focus::RailWindow);
}
