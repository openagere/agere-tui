//! Effect (tool call) header and the dispatch into its result body.

use ratatui::style::Modifier;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::super::super::{pulse, theme};
use super::super::diff;
use super::bordered::{BORDER_WIDTH, prefix};
use super::effect_body::{push_edit_diff, push_effect_body, push_todo_body};
use super::expand_marker;
use crate::selection::{Fold, fold};
use crate::server::BodyLine;
use crate::ui::markdown::LinkedLines;
use crate::utils::{clean::clean_output, text};

const FILE_PREVIEW_MAX_ROWS: usize = 36;

pub(super) struct EffectView<'a> {
    /// Entry position and revision: the result-body cache key.
    pub index: usize,
    pub rev: u64,
    pub group_marker: Option<&'static str>,
    pub in_progress: bool,
    pub local: bool,
    pub expanded: bool,
    pub automatic: bool,
    pub recent_command: bool,
    /// The latest text appended to a running effect's `state.outputText`.
    pub stream_delta: Option<&'a str>,
}

/// Gutter width of the edit diff this effect renders, or `None` when it renders
/// none. The selection treats it as chrome.
pub(super) fn diff_gutter(effect: &crate::server::EffectEntry, expanded: bool) -> Option<u16> {
    if !expanded {
        return None;
    }
    let output = effect.file_edit_output()?;
    Some(diff::gutter_width(&diff::occurrences(&output)))
}

pub(super) fn push_effect(
    lines: &mut LinkedLines,
    effect: &crate::server::EffectEntry,
    view: EffectView<'_>,
    attached_output: Option<&str>,
    pulse_frame: usize,
    width: u16,
    cache: Option<&mut crate::ui::markdown::MarkdownCache>,
) {
    let EffectView {
        index,
        rev,
        group_marker,
        in_progress,
        local,
        expanded,
        automatic,
        recent_command,
        stream_delta,
    } = view;
    let (verb, message, suffix) = effect.summary();
    // Built only when shown: a collapsed row must not format its whole result every frame.
    let body = || {
        let body = effect.body();
        if !body.is_empty() {
            return body;
        }
        attached_output
            .map(|text| {
                clean_output(text)
                    .lines()
                    .map(|line| BodyLine::from(line.to_owned()))
                    .collect()
            })
            .unwrap_or_default()
    };
    let has_body =
        effect.has_body() || attached_output.is_some_and(|text| !clean_output(text).is_empty());
    let shown = expanded && has_body;
    // A settled result with nothing to unfold shows the inert marker in the
    // disclosure slot instead of the fold triangle.
    let inert = !in_progress && !has_body;
    let settled_marker = if inert {
        "▪".to_string()
    } else {
        expand_marker(expanded).to_string()
    };
    let (marker, marker_color) = if in_progress && local {
        ("✕".to_string(), theme::error())
    } else if in_progress {
        (
            group_marker.unwrap_or(pulse::GLYPH).to_string(),
            theme::muted(),
        )
    } else if effect.status() == Some("failed") {
        (settled_marker, theme::foreground())
    } else if effect.is_muted() {
        (settled_marker, theme::muted())
    } else if effect.success() {
        (settled_marker, theme::status_ready())
    } else {
        (settled_marker, theme::error())
    };
    let marker_style = if in_progress && !local && group_marker.is_none() {
        pulse::style(pulse_frame)
    } else if effect.is_muted() || inert {
        theme::muted_style()
    } else if effect.status() == Some("failed") {
        theme::dim(marker_color)
    } else {
        theme::text(marker_color)
    };
    let mut spans = vec![Span::styled(marker, marker_style)];
    let summary = |color| {
        if shown || (in_progress && local) {
            theme::text(color)
        } else {
            theme::dim(color)
        }
    };
    let (verb_color, message_color) = (theme::effect_verb(), theme::effect_message());
    if !verb.is_empty() {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            verb.to_string(),
            summary(verb_color).add_modifier(Modifier::BOLD),
        ));
    }
    // Rows after the first hang under the message column.
    let mut hanging = Vec::new();
    // A running or expanded header ends with its suffix; a collapsed header's single row does.
    let trailing = (in_progress || shown) && !message.is_empty() && !suffix.is_empty();
    if !message.is_empty() {
        spans.push(Span::raw(" "));
        let indent: usize = spans.iter().map(|span| span.content.width()).sum();
        let style = summary(message_color);
        // A collapsed row keeps room for the suffix and its gap after the ellipsis.
        let reserved = if trailing || suffix.is_empty() {
            indent
        } else {
            indent + suffix.width() + 1
        };
        let mut rows = header_message(message, !in_progress, shown, width, reserved);
        // The trailing suffix follows the last word, or opens its own row when that one is full.
        let available = usize::from(width).saturating_sub(indent);
        if trailing
            && rows
                .last()
                .is_none_or(|(row, _)| row.width() + 1 + suffix.width() > available)
        {
            rows.push((String::new(), None));
        }
        let last = rows.len().saturating_sub(1);
        let row_spans = |index: usize, row: String| {
            let mut spans = vec![Span::styled(row, style)];
            if trailing && index == last {
                if !spans[0].content.is_empty() {
                    spans.push(Span::raw(" "));
                }
                spans.push(Span::styled(suffix.to_string(), theme::muted_style()));
            }
            spans
        };
        let mut rows = rows.into_iter().enumerate();
        spans.extend(row_spans(0, rows.next().unwrap_or_default().1.0));
        hanging = rows
            .map(|(index, (row, gap))| {
                // The gutter cells are prefixed once the body below is known.
                let hang = indent.saturating_sub(BORDER_WIDTH as usize);
                let mut line = Line::from(Span::raw(" ".repeat(hang)));
                line.spans.extend(row_spans(index, row));
                let hang = hang as u16;
                (line, Fold::hung(gap, hang).or(Some(Fold::indented(hang))))
            })
            .collect();
    }
    // The suffix widget sits right after the header text, one cell in, muted
    // like the rest of the chrome.
    if !suffix.is_empty() && !trailing {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(suffix.to_string(), theme::muted_style()));
    }
    lines.push(Line::from(spans));
    // Rows between the header and the body: the wrapped header, then the stream.
    let mut between = LinkedLines::default();
    for (line, fold) in hanging {
        between.push_folded(line, fold);
    }
    if in_progress && !local && !crate::transcript::grouping::is_file(effect) {
        push_preview(&mut between, stream_delta.unwrap_or(""), width, true, false);
    } else if recent_command && !expanded && matches!(effect.status(), Some("completed" | "failed"))
    {
        let failed = effect.status() == Some("failed") || !effect.success();
        push_preview(
            &mut between,
            command_output(effect, failed),
            width,
            false,
            failed,
        );
    }
    let mut result = LinkedLines::default();
    if shown {
        let render = || {
            let mut body_lines = LinkedLines::default();
            push_result(&mut body_lines, effect, &body(), width);
            body_lines
        };
        let prepared;
        let uncached;
        let rows = if let Some(cache) = cache {
            prepared = cache.prepare_lines(index, rev, width, theme::active_index(), render);
            prepared.linked()
        } else {
            uncached = render();
            &uncached
        };
        if automatic
            && effect.status() == Some("completed")
            && effect.success()
            && rows.len() > FILE_PREVIEW_MAX_ROWS
        {
            result.push(Line::from(vec![
                prefix(true, theme::muted_style()),
                Span::styled(
                    format!("\u{2026} {} lines omitted \u{2026}", rows.len()),
                    theme::muted_style(),
                ),
            ]));
        } else {
            result.append(rows.clone());
        }
    }
    // A body's border climbs through those rows up to the header's arrow.
    let gutter = if result.is_empty() {
        Span::raw(" ".repeat(BORDER_WIDTH as usize))
    } else {
        prefix(false, theme::muted_style())
    };
    between.prefix(|_| gutter.clone());
    lines.append(between);
    lines.append(result);
}

fn command_output(effect: &crate::server::EffectEntry, failed: bool) -> &str {
    let Some(state) = &effect.state else {
        return "";
    };
    if failed
        && let Some(error) = &state.error
        && !error.message.is_empty()
    {
        return &error.message;
    }
    if let Some(output) = state.output.as_deref() {
        let keys = if failed {
            ["stderr", "output", "stdout"]
        } else {
            ["output", "stdout", "stderr"]
        };
        for key in keys {
            if let Some(text) = output[key].as_str().filter(|text| !text.is_empty()) {
                return text;
            }
        }
    }
    effect.output_text()
}

fn push_preview(lines: &mut LinkedLines, output: &str, width: u16, running: bool, failed: bool) {
    let available = usize::from(width).saturating_sub(4);
    if available == 0 {
        return;
    }
    let mut source = output.lines();
    let mut rows = Vec::new();
    let limit = if running || failed { 2 } else { 1 };
    while rows.len() < limit {
        let Some(line) = (if failed {
            source.next()
        } else {
            source.next_back()
        }) else {
            break;
        };
        let cleaned = clean_output(&text::bounded_message(line));
        if !cleaned.trim().is_empty() {
            rows.push(text::ellipsize(
                &text::expand_tabs(cleaned.trim()),
                available,
            ));
        }
    }
    if !failed {
        rows.reverse();
    }
    let style = if failed {
        theme::text(theme::error())
    } else {
        theme::muted_style()
    };
    for (i, row) in rows.into_iter().enumerate() {
        let prefix = if i == 0 { "→ " } else { "  " };
        lines.push(Line::from(Span::styled(format!("{prefix}{row}"), style)));
    }
}

/// The result body under the header: a pure function of the effect, its body, and width.
fn push_result(
    lines: &mut LinkedLines,
    effect: &crate::server::EffectEntry,
    body: &[BodyLine],
    width: u16,
) {
    if let Some(output) = effect.file_edit_output() {
        push_edit_diff(
            lines,
            &diff::render_edit_diff(&diff::occurrences(&output), diff::language(&output.file)),
            width,
            effect.result_warnings(),
        );
        return;
    }
    if let Some(rows) = effect.todo_rows() {
        push_todo_body(lines, &rows, width);
        return;
    }
    // Read, write, and scratchpad note results render as fenced code
    // blocks: they highlight from the file's extension, and unhighlightable
    // content keeps the plain code colour.
    let code_path = effect.code_path();
    let fenced = code_path.is_some()
        || matches!(
            effect
                .detail
                .as_ref()
                .and_then(|detail| detail.kind.as_deref()),
            Some("file_read" | "file_write")
        );
    let content_style = if fenced {
        theme::text(theme::code_plain())
    } else {
        theme::muted_style()
    };
    let lang = code_path.map(diff::language).unwrap_or("");
    push_effect_body(
        lines,
        body,
        width,
        content_style,
        lang,
        effect.result_warnings(),
    );
}

/// Collapsed settled headers flatten to one ellipsized row; the others keep their newlines and wrap.
fn header_message(
    message: &str,
    settled: bool,
    expanded: bool,
    width: u16,
    indent: usize,
) -> Vec<(String, Option<u16>)> {
    let available = (width as usize).saturating_sub(indent);
    let bounded = text::bounded_message(message);
    let message = bounded.as_ref();
    if settled && !expanded {
        return vec![(
            text::ellipsize(&text::single_line(message), available),
            None,
        )];
    }
    text::multi_line(message)
        .lines()
        .flat_map(|line| fold::wrap_hard(line, available))
        .collect()
}

#[cfg(test)]
mod tests;
