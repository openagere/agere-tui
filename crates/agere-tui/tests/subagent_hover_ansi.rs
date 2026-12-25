//! A hovered subagent row stays readable on ansi-dark: the hover tint must not blank its bar.

use std::sync::Arc;

use agere_tui::app::App;
use agere_tui::server::{PublicChildSession, SessionStatus};
use agere_tui::ui::theme;
use agere_tui::{mouse, subagents};
use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;

fn redraw(app: &mut App) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("terminal");
    terminal.draw(|frame| app.draw(frame)).expect("draw");
    terminal.backend().buffer().clone()
}

#[test]
fn a_hovered_subagent_row_keeps_its_text_visible() {
    theme::prepare_active("ansi-dark", "ansi-dark");
    let mut app = App::default();
    app.subagents.replace_child_session(PublicChildSession {
        id: "a".into(),
        name: "a-name".into(),
        agent_type: "explore".into(),
        status: SessionStatus::Running,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    agere_tui::rail::open(
        &mut app,
        &std::sync::Arc::new(agere_tui::server::Client::stub()),
        agere_tui::rail::Item::Agents,
    );
    redraw(&mut app);
    let row = app
        .subagents
        .list
        .options
        .rows_of(1)
        .next()
        .expect("child row");
    let client = Arc::new(agere_tui::server::Client::stub());
    let (config_tx, _rx) = tokio::sync::mpsc::channel(1);
    mouse::handle(
        &mut app,
        &client,
        &config_tx,
        MouseEvent {
            kind: MouseEventKind::Moved,
            column: row.x + 4,
            row: row.y,
            modifiers: KeyModifiers::NONE,
        },
    );
    assert_eq!(app.subagents.list.mouse_session_id.as_deref(), Some("a"));

    let buffer = redraw(&mut app);
    for x in row.x + 1..row.right() - 1 {
        let cell = &buffer[(x, row.y)];
        if cell.symbol() != " " {
            assert_ne!(cell.fg, cell.bg, "cell ({x}, {}) is unreadable", row.y);
        }
    }
}

#[test]
fn breathing_dot_uses_dim_fallback_on_ansi_dark() {
    theme::prepare_active("ansi-dark", "ansi-dark");
    let peak = agere_tui::ui::pulse::breathing(0, theme::success(), theme::background(), false);
    let trough = agere_tui::ui::pulse::breathing(9, theme::success(), theme::background(), false);
    assert_ne!(peak.fg, Some(theme::background()));
    assert_ne!(trough.fg, Some(theme::background()));
    assert!(!peak.add_modifier.contains(ratatui::style::Modifier::DIM));
    assert!(trough.add_modifier.contains(ratatui::style::Modifier::DIM));
}
