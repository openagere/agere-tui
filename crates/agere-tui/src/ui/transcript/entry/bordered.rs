//! The expanding border every result body sits in.

use ratatui::style::Style;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::expand_marker;
use crate::transcript::grouping::Group;
use crate::ui::markdown::LinkedLines;
use crate::ui::theme;
use crate::utils::text;

/// Columns a tool border occupies: the glyph under its toggle arrow, then one pad.
pub(super) const BORDER_WIDTH: u16 = 2;
/// Columns the inset closing border of a notice or interrupt occupies.
pub(super) const INSET_WIDTH: u16 = 4;
/// Columns the result container keeps free on the right.
const RESULT_MARGIN: u16 = 2;

/// Cells a tool-bordered row may paint: the entry width less border and margin.
pub(super) fn body_width(width: u16) -> u16 {
    width
        .saturating_sub(BORDER_WIDTH)
        .saturating_sub(RESULT_MARGIN)
}

/// The tool border opening one row; `└` closes the run.
pub(super) fn prefix(last: bool, style: Style) -> Span<'static> {
    Span::styled(if last { "└ " } else { "│ " }, style)
}

/// The closing border of a notice or interrupt, two cells in.
pub(super) fn inset_prefix(style: Style) -> Span<'static> {
    Span::styled("  └ ", style)
}

pub(super) fn push_group_header(
    lines: &mut LinkedLines,
    group: &Group<'_>,
    expanded: bool,
    width: u16,
) {
    if expanded {
        lines.push(Line::from(Span::styled(
            format!(
                "{} {}",
                expand_marker(true),
                text::ellipsize(&group.label(), usize::from(width.saturating_sub(2)))
            ),
            theme::muted_style(),
        )));
    } else {
        summary(
            lines,
            &group.completed_summary(),
            group.failed,
            group.elapsed_ms,
            width,
        );
    }
}

pub(super) fn summary(
    lines: &mut LinkedLines,
    label: &str,
    failed: usize,
    elapsed: Option<u64>,
    width: u16,
) {
    let style = theme::muted_style();
    let time = elapsed
        .map(|ms| format!(" · {}", crate::utils::datetime::elapsed(ms)))
        .unwrap_or_default();
    let error = if failed == 0 {
        String::new()
    } else {
        format!(", {failed} failed")
    };
    let available = usize::from(width.saturating_sub(2));
    let label = text::ellipsize(
        label,
        available.saturating_sub(error.width() + time.width()),
    );
    let mut spans = vec![Span::styled("● ", style), Span::styled(label, style)];
    if !error.is_empty() {
        spans.push(Span::styled(
            text::ellipsize(&error, available),
            theme::text(theme::error()),
        ));
    }
    if time.width() + error.width() <= available {
        spans.push(Span::styled(time, style));
    }
    lines.push(Line::from(spans));
}

pub(super) fn prefix_group_body(lines: &mut LinkedLines, group_last: bool) {
    let last = lines.len().saturating_sub(1);
    lines.prefix(|index| prefix(group_last && index == last, theme::muted_style()));
}
