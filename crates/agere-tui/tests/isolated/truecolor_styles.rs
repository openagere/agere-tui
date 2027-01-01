//! Truecolor-only styles, each pinned in its own process.

use std::sync::Arc;

use agere_tui::app::{App, Status};
use agere_tui::commands::submission;
use agere_tui::config;
use agere_tui::server::Client;
use agere_tui::ui::theme;
use agere_tui::ui::transcript::{DiffOccurrence, render_edit_diff};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Modifier;
use ratatui::{Frame, Terminal};
use tokio::sync::mpsc;

/// A truecolor terminal on the dracula palette, which the assertions below were written against.
fn pin_truecolor() {
    crate::env::set_var("COLORTERM", "truecolor");
    theme::prepare_active("dracula", "dracula");
}

fn render(width: u16, height: u16, draw: impl FnOnce(&mut Frame)) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
    terminal.draw(draw).expect("draw");
    terminal.backend().buffer().clone()
}

fn rows(buffer: &Buffer) -> Vec<String> {
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        })
        .collect()
}

fn occurrence(old: &str, new: &str, start_line: Option<u32>) -> DiffOccurrence {
    DiffOccurrence {
        start_line,
        old_lines: old.into(),
        new_lines: new.into(),
    }
}

/// The header paints the command in the text color, undimmed, and the rest of its note muted.
#[tokio::test]
async fn the_header_paints_the_command_as_text() {
    pin_truecolor();
    let mut app = App::default();
    app.session.status = Status::Starting;
    let (config_tx, _config_rx) = mpsc::channel::<config::Loaded>(1);
    app.chat_input.load_full_text("/model".to_owned());
    submission::submit(&mut app, &Arc::new(Client::stub()), &config_tx);

    let buffer = render(120, 24, |frame| app.draw(frame));
    let rows = rows(&buffer);
    let y = rows
        .iter()
        .position(|row| row.contains("» Waiting"))
        .unwrap();
    let at = |word: &str| {
        let row = &rows[y];
        let column = row[..row.find(word).unwrap()].chars().count();
        buffer[(u16::try_from(column).unwrap(), u16::try_from(y).unwrap())].style()
    };

    let command = at("/model");
    assert_eq!(command.fg, Some(theme::foreground()));
    assert!(!command.add_modifier.contains(Modifier::DIM));
    assert_ne!(
        at("runs").fg,
        command.fg,
        "the rest of the note stays muted"
    );
}

#[test]
fn a_diff_row_inside_a_docstring_keeps_the_string_style() {
    pin_truecolor();
    let old = "def f():\n    \"\"\"Doc.\n\n    if x, return early\n    \"\"\"\n";
    let new = "def f():\n    \"\"\"Doc.\n\n    if x, return None\n    \"\"\"\n";
    let diff_rows = render_edit_diff(&[occurrence(old, new, Some(1))], "py");
    let span_style = |needle: &str| {
        diff_rows
            .iter()
            .flat_map(|row| &row.spans)
            .find(|span| span.content.contains(needle))
            .unwrap()
            .style
    };
    let doc = span_style("Doc.");
    assert_eq!(span_style("return early"), doc);
    assert_eq!(span_style("return None"), doc);
}
