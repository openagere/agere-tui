//! The bottom bar names the active model after the cwd; a plain click on it opens `/model`, also mid-turn; compactions, drags and double clicks do not. The mode label beside it opens the mode picker.

use crossterm::event::{MouseButton, MouseEventKind};
use ratatui::buffer::Buffer;
use tokio::sync::mpsc;

use agere_tui::app::{App, Status};
use agere_tui::focus::Focus;
use agere_tui::pointer::{self, Shape};
use agere_tui::telemetry::{self, TelemetryEvent, event};
use agere_tui::ui::{bottom_bar, footer_model, theme};

use crate::support::{click, column, mouse, redraw, row, send_mouse};

const MODEL: &str = "agere-medium-3.5[medium]";

/// A ready session painted at 80x24, and the bottom row's model cell: its row and first column.
fn composer() -> (App, (u16, u16)) {
    let mut app = App::default();
    app.set_status(Status::Ready);
    app.session.cwd = Some("/tmp/project".into());
    app.session.tokens = (0, 600_000);
    app.session.startup_config.active_model = MODEL.into();
    let at = model_cell(&redraw(&mut app));
    (app, at)
}

/// The bottom bar holding the model (the lowest row naming it), and the model's first column.
fn model_cell(buffer: &Buffer) -> (u16, u16) {
    (0..buffer.area.height)
        .rev()
        .find_map(|y| {
            let text = row(buffer, y);
            text.contains("agere-medium")
                .then(|| (column(&text, "agere-medium"), y))
        })
        .expect("the model is painted")
}

/// Hovering the model shows no link style or hand, and a click leaves `/model` closed.
fn assert_inert(app: &mut App, (x, y): (u16, u16)) {
    let plain = redraw(app)[(x + 2, y)].style();
    hover(app, (x + 2, y));
    let buffer = redraw(app);
    assert!(bottom_bar::link_at(app, (x + 2, y)).is_none());
    assert_ne!(pointer::shape(app), Shape::Pointer);
    assert_eq!(buffer[(x + 2, y)].style(), plain);

    click(app, x + 2, y);
    assert!(!app.model_picker.open);
}

fn send(app: &mut App, kind: MouseEventKind, (x, y): (u16, u16)) {
    send_mouse(app, mouse(kind, x, y));
}

fn hover(app: &mut App, at: (u16, u16)) {
    send(app, MouseEventKind::Moved, at);
}

#[test]
fn the_bottom_bar_names_the_model_with_its_thinking_level_muted_after_the_cwd() {
    let (mut app, (x, y)) = composer();
    let buffer = redraw(&mut app);
    let footer = row(&buffer, y);
    let at = |text: &str| buffer[(column(&footer, text), y)].style();

    assert!(footer.contains("/tmp/project"), "{footer:?}");
    assert!(
        column(&footer, "/tmp/project") < column(&footer, "agere-medium"),
        "{footer:?}"
    );
    assert!(footer.contains("agere-medium-3.5[medium]"), "{footer:?}");
    assert_eq!(at("agere").fg, Some(theme::foreground()));
    assert_eq!(
        at("[medium]").fg,
        Some(theme::muted()),
        "the thinking level is muted"
    );
    assert_eq!(x, column(&footer, "agere"));
}

#[test]
fn a_narrow_bottom_bar_drops_the_thinking_level_then_elides_then_hides_the_model_but_keeps_the_mode()
 {
    let mut app = App::default();
    app.session.startup_config.active_model = MODEL.into();
    app.agents.active_policy.display_name = "Accept Edits".into();
    let texts: Vec<String> = footer_model::forms(&app)
        .iter()
        .map(|form| {
            form.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect();

    assert_eq!(
        texts,
        [
            "agere-medium-3.5[medium] · accept edits",
            "agere-medium-3.5 · accept edits",
            "agere-mediu… · accept edits",
            "accept edits",
            "",
        ]
    );
}

#[test]
fn a_plain_click_on_the_model_opens_the_picker_and_records_the_footer_entry() {
    let (mut app, (x, y)) = composer();
    let (tx, mut rx) = mpsc::channel(telemetry::TELEMETRY_CHANNEL_CAP);
    app.telemetry_tx = Some(tx);

    click(&mut app, x + 2, y);

    assert!(app.model_picker.open);
    let events: Vec<TelemetryEvent> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    let names: Vec<_> = events.iter().map(|event| event.name).collect();
    assert_eq!(
        names,
        [event::MODEL_SELECTION_OPENED, event::SLASH_COMMAND_USED]
    );
    assert_eq!(events[0].properties["picker"], "model");
    assert_eq!(events[1].properties["command"], "model");
    assert_eq!(events[1].properties["entry_point"], "footer");
}

#[test]
fn a_click_on_the_mode_opens_the_mode_picker_and_one_on_the_cwd_does_not_open_the_model() {
    // The mode picker needs approval policies, which the navigation fixture provides.
    let mut app = crate::navigation_mode::ready(App::default());
    app.session.startup_config.active_model = MODEL.into();
    let buffer = redraw(&mut app);
    let (_, y) = model_cell(&buffer);
    let footer = row(&buffer, y);
    click(&mut app, column(&footer, "ask"), y);

    assert_eq!(app.focus(), Focus::ModePicker);
    assert!(!app.model_picker.open);

    let mut app = composer().0;
    let buffer = redraw(&mut app);
    let (_, y) = model_cell(&buffer);
    let footer = row(&buffer, y);
    click(&mut app, column(&footer, "/tmp/project"), y);
    assert!(!app.model_picker.open);
}

#[test]
fn a_click_on_the_model_opens_the_picker_while_a_turn_or_a_shell_command_runs() {
    for shell in [false, true] {
        let (mut app, (x, y)) = composer();
        app.set_status(Status::Generating {
            since: agere_tui::clock::now(),
        });
        if shell {
            app.session.shell_operation_id = Some("shell-1".into());
        }

        click(&mut app, x + 2, y);

        assert!(app.model_picker.open, "shell: {shell}");
    }
}

#[test]
fn the_model_is_neither_clickable_nor_hovered_while_a_compaction_runs() {
    let (mut app, at) = composer();
    crate::support::compacting(&mut app);

    assert_inert(&mut app, at);
}

#[test]
fn the_model_is_neither_clickable_nor_hovered_while_the_session_starts() {
    let (mut app, at) = composer();
    app.set_status(Status::Starting);

    assert_inert(&mut app, at);
}

#[test]
fn the_model_shows_the_link_style_and_pointer_hand_once_ready() {
    let (mut app, (x, y)) = composer();
    let plain = redraw(&mut app)[(x + 2, y)].style();

    hover(&mut app, (x + 2, y));
    let buffer = redraw(&mut app);

    assert_eq!(pointer::shape(&mut app), Shape::Pointer);
    assert_ne!(buffer[(x + 2, y)].style(), plain);
}

#[test]
fn a_drag_back_to_its_start_cell_does_not_open_the_picker() {
    let (mut app, (x, y)) = composer();

    send(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        (x + 2, y),
    );
    send(
        &mut app,
        MouseEventKind::Drag(MouseButton::Left),
        (x + 6, y),
    );
    send(
        &mut app,
        MouseEventKind::Drag(MouseButton::Left),
        (x + 2, y),
    );
    send(&mut app, MouseEventKind::Up(MouseButton::Left), (x + 2, y));

    assert!(!app.model_picker.open);
}

#[test]
fn a_release_off_the_model_does_not_open_the_picker() {
    let (mut app, (x, y)) = composer();

    send(
        &mut app,
        MouseEventKind::Down(MouseButton::Left),
        (x + 2, y),
    );
    send(&mut app, MouseEventKind::Up(MouseButton::Left), (2, y));

    assert!(!app.model_picker.open);
}

#[test]
fn a_double_click_on_the_model_opens_the_picker() {
    let (mut app, (x, y)) = composer();

    click(&mut app, x + 2, y);
    redraw(&mut app);
    click(&mut app, x + 2, y);

    assert!(app.model_picker.open);
}
