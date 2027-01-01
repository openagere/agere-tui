//! The expanding border every result body sits in.

use ratatui::style::Style;
use ratatui::text::{Line, Span};

use super::expand_marker;
use crate::transcript::grouping::{Group, GroupFold};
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

/// The group header, and the columns of its `N failed` tally, which folds the group on its failed calls alone.
pub(super) fn push_group_header(
    lines: &mut LinkedLines,
    group: &Group<'_>,
    fold: GroupFold,
    width: u16,
) -> Option<(u16, u16)> {
    if fold == GroupFold::All {
        lines.push(Line::from(Span::styled(
            format!(
                "{} {}",
                expand_marker(true),
                text::ellipsize(&group.label(), usize::from(width.saturating_sub(2)))
            ),
            theme::muted_style(),
        )));
        return None;
    }
    let time = group.elapsed_ms.map(crate::utils::datetime::elapsed);
    let running = if fold.failures_only() {
        0
    } else {
        group.tracked_calls
    };
    summary(
        lines,
        Summary {
            label: &group.completed_summary(),
            terse: &group.terse_summary(),
            failed: group.failed,
            running,
            trailing: time.as_deref(),
            open: fold.open(),
        },
        width,
    )
}

pub(super) struct Summary<'a> {
    pub label: &'a str,
    pub terse: &'a str,
    pub failed: usize,
    pub running: usize,
    pub trailing: Option<&'a str>,
    pub open: bool,
}

/// Fit the summary and return its failure tally's clickable columns.
pub(super) fn summary(
    lines: &mut LinkedLines,
    summary: Summary<'_>,
    width: u16,
) -> Option<(u16, u16)> {
    let Summary {
        label,
        terse,
        failed,
        running,
        trailing,
        open,
    } = summary;
    let muted = theme::muted_style();
    let error = theme::text(theme::error());
    let available = usize::from(width);
    let failed_long = (failed > 0).then(|| format!("{failed} failed"));
    let running_long = (running > 0).then(|| format!("{running} running"));
    let failed_short = (failed > 0).then(|| format!("{failed}✗"));
    let running_short = (running > 0).then(|| format!("{running}●"));
    let marker = format!("{} ", expand_marker(open));
    let row = |label: &str, with_trailing: bool, short: bool| {
        let mut spans = vec![Span::styled(marker.clone(), muted)];
        let mut fields: Vec<(&str, Style)> = Vec::new();
        if !label.is_empty() {
            fields.push((label, muted));
        }
        let failed = if short { &failed_short } else { &failed_long };
        let running = if short { &running_short } else { &running_long };
        if let Some(failed) = failed.as_deref() {
            fields.push((failed, error));
        }
        if let Some(running) = running.as_deref() {
            fields.push((running, muted));
        }
        if with_trailing && let Some(trailing) = trailing.filter(|text| !text.is_empty()) {
            fields.push((trailing, muted));
        }
        for (index, (text, style)) in fields.into_iter().enumerate() {
            if index > 0 {
                spans.push(Span::styled(" · ", muted));
            }
            spans.push(Span::styled(text.to_owned(), style));
        }
        spans
    };
    let width_of = |spans: &[Span]| spans.iter().map(|span| span.width()).sum::<usize>();
    let spans = [
        (label, true, false),
        (label, false, false),
        (terse, false, false),
        (terse, false, true),
        ("", false, false),
        ("", false, true),
    ]
    .into_iter()
    .map(|(label, trailing, short)| row(label, trailing, short))
    .find(|spans| spans.len() > 1 && width_of(spans) <= available)
    .unwrap_or_else(|| {
        let text = failed_short
            .as_deref()
            .or(running_short.as_deref())
            .unwrap_or(label);
        let style = if failed_short.is_some() { error } else { muted };
        vec![
            Span::styled(marker, muted),
            Span::styled(text::ellipsize(text, available.saturating_sub(2)), style),
        ]
    });
    let mut column = 0u16;
    let failed_at = spans.iter().find_map(|span| {
        let start = column;
        column += span.width() as u16;
        let hit = failed_long.as_deref() == Some(span.content.as_ref())
            || failed_short.as_deref() == Some(span.content.as_ref());
        hit.then_some((start, column - start))
    });
    lines.push(Line::from(spans));
    failed_at
}

pub(super) fn prefix_group_body(lines: &mut LinkedLines, group_last: bool) {
    let last = lines.len().saturating_sub(1);
    lines.prefix(|index| prefix(group_last && index == last, theme::muted_style()));
}
