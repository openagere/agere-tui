//! The expanding border every result body sits in.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::expand_marker;
use crate::transcript::grouping::Group;
use crate::ui::markdown::LinkedLines;
use crate::ui::{pulse, theme};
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
    running: bool,
    pulse_frame: usize,
    width: u16,
) {
    let label_style = theme::dim(theme::effect_message());
    let (marker, marker_style) = if running {
        (pulse::GLYPH.to_string(), pulse::style(pulse_frame))
    } else {
        (expand_marker(expanded).to_owned(), label_style)
    };
    let mut available = usize::from(width).saturating_sub(2);
    let mut header = Line::from(Span::styled(format!("{marker} "), marker_style));
    if group.failed > 0 {
        let failed = text::ellipsize(&format!("{} failed · ", group.failed), available);
        available -= unicode_width::UnicodeWidthStr::width(failed.as_str());
        header.push_span(Span::styled(failed, theme::text(theme::error())));
    }
    let mut label = group.label();
    if !expanded && let Some(targets) = &group.targets {
        label.push_str(" · ");
        label.push_str(targets);
    }
    header.push_span(Span::styled(
        text::ellipsize(&label, available),
        label_style,
    ));
    lines.push(header);
}

pub(super) fn prefix_group_body(lines: &mut LinkedLines, group_last: bool) {
    let last = lines.len().saturating_sub(1);
    lines.prefix(|index| prefix(group_last && index == last, theme::muted_style()));
}
