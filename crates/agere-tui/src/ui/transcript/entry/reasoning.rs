//! A reasoning trace: its `Thinking`/`Thought` row, folding its text.

use ratatui::text::{Line, Span};

use super::bordered::{BORDER_WIDTH, body_width, prefix};
use super::expand_marker;
use crate::selection::{Fold, fold};
use crate::ui::markdown::LinkedLines;
use crate::ui::{pulse, theme};

pub(super) fn push_reasoning(
    lines: &mut LinkedLines,
    text: &str,
    in_progress: bool,
    local: bool,
    expanded: bool,
    pulse_frame: usize,
    width: u16,
) {
    let marker = if in_progress || local {
        pulse::GLYPH.to_string()
    } else {
        expand_marker(expanded).to_string()
    };
    let label = if in_progress { "Thinking" } else { "Thought" };
    let style = theme::muted_style();
    lines.push(Line::from(vec![
        Span::styled(
            format!("{marker} "),
            if in_progress {
                pulse::style(pulse_frame)
            } else {
                style
            },
        ),
        Span::styled(label, style),
    ]));
    if !expanded {
        return;
    }
    // The text sits in the border a tool result sits in, `└` closing it.
    let rows: Vec<_> = text
        .lines()
        .flat_map(|line| fold::wrap_hard(line, body_width(width) as usize))
        .collect();
    let last = rows.len().saturating_sub(1);
    for (index, (row, gap)) in rows.into_iter().enumerate() {
        let row = Line::from(vec![
            prefix(index == last, style),
            Span::styled(row.to_string(), style),
        ]);
        lines.push_folded(row, Fold::hung(gap, BORDER_WIDTH));
    }
}
