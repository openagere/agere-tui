//! Transcript entry formatting, kept separate from viewport and scroll layout.

use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

mod agent_result;
mod bordered;
mod effect;
mod effect_body;
mod live;
mod loop_prompt;
mod message;
mod notice;
mod raw;
mod reasoning;
mod rendered;
pub(super) mod startup;
mod status;
mod turn_details;
mod user;
mod user_text;
mod view;

use super::super::markdown::{self, LinkedLines};
use super::super::theme;
use crate::transcript::TranscriptEntry;
use agent_result::push_agent_result;
use bordered::{BORDER_WIDTH, INSET_WIDTH, inset_prefix, prefix_group_body, push_group_header};
use effect::{EffectView, push_effect};
use message::message_text;
use notice::push_notice;
use reasoning::push_reasoning;
pub(super) use rendered::{RenderedEntry, RenderedParts};
use status::push_checkpoint;
pub(super) use turn_details::{DetailsView, INDENT as DETAILS_INDENT};
use user::push_queue_header;
pub(super) use user::queue_header_line;
pub(super) use user_text::sticky;
pub(super) use view::{ExpansionView, QueueView};

/// The rendered content and hit-test metadata for one transcript entry.
pub(super) fn render(
    entry: &TranscriptEntry<'_>,
    width: u16,
    expansion: ExpansionView<'_>,
    pulse_frame: usize,
    queue: QueueView<'_>,
    rewind: bool,
    cache: Option<&mut markdown::MarkdownCache>,
) -> RenderedEntry {
    if crate::side_question::in_thread(entry.id) {
        return side_thread(width, |inner| {
            render_entry(entry, inner, expansion, pulse_frame, (queue, rewind), cache)
        });
    }
    let Some(details) = expansion.details else {
        return render_entry(entry, width, expansion, pulse_frame, (queue, rewind), cache);
    };
    turn_details::render(entry.index, details, width, |inner| {
        render_entry(entry, inner, expansion, pulse_frame, (queue, rewind), cache)
    })
}

fn render_entry(
    entry: &TranscriptEntry<'_>,
    width: u16,
    expansion: ExpansionView<'_>,
    pulse_frame: usize,
    (queue, rewind): (QueueView<'_>, bool),
    cache: Option<&mut markdown::MarkdownCache>,
) -> RenderedEntry {
    use crate::server::HistoryEntry as H;
    if let H::Message(value) = entry.entry {
        let (selected, expanded) = (queue.selected || rewind, expansion.entry);
        let view = message::MessageView {
            selected,
            expanded,
            pastes: expansion.pastes,
            raw: expansion.raw,
        };
        let mut rendered = message::render(entry, value, width, view, pulse_frame, cache);
        if entry.queue_header {
            let mut header = LinkedLines::default();
            push_queue_header(&mut header, width, queue);
            rendered.prepend(header);
        }
        return rendered;
    }

    let mut lines = LinkedLines::default();
    let mut header_span = None;
    if let Some(group) = &entry.group {
        if group.shows_header(expansion.group) {
            if !entry.follows_tool {
                lines.push_gap();
            }
            let header_row = lines.len();
            header_span = push_group_header(&mut lines, group, expansion.group, width)
                .map(|(start, w)| (header_row, start, w));
        }
        if !expansion.visible {
            return fold_header(
                RenderedEntry::owned(lines),
                header_span,
                entry.group.as_ref(),
            );
        }
    }
    if let H::Effect(effect) = entry.entry {
        if let Some(tool) = entry.live_preview(expansion.group, expansion.entry) {
            if tool.rows > 0 {
                if tool.first {
                    lines.push_gap();
                }
                live::push(
                    &mut lines,
                    effect,
                    tool,
                    width,
                    pulse_frame,
                    expansion.entry,
                );
            }
            if tool.more > 0 {
                let text = format!("⏵ +{} more running", tool.more);
                let (row, span) = (lines.len(), text.width() as u16);
                lines.push(Line::from(Span::styled(text, theme::muted_style())));
                let rendered = RenderedEntry::owned(lines);
                let rendered = match entry.group.as_ref() {
                    Some(group) => rendered.with_fold_span(row, 0, span, group.key.clone()),
                    None => rendered,
                };
                return fold_header(rendered, header_span, entry.group.as_ref());
            }
            return fold_header(
                RenderedEntry::owned(lines),
                header_span,
                entry.group.as_ref(),
            );
        }
        if !expansion.entry && entry.folds_to_summary() {
            use crate::server::EffectOutcome;
            if !entry.follows_tool {
                lines.push_gap();
            }
            let (verb, fallback) = lone_summary_terms(effect);
            let terse = format!("{verb} 1");
            let title = effect.short_title();
            let width_usize = usize::from(width);
            let (label, terse, failed, trailing) = match effect.outcome() {
                EffectOutcome::Cancelled => ("Cancelled".to_owned(), "Cancelled", 0, title),
                EffectOutcome::Skipped => ("Skipped".to_owned(), "Skipped", 0, title),
                EffectOutcome::Failed => {
                    let overhead = verb.width() + 14;
                    let label = match title.as_deref() {
                        Some(t) if width_usize >= overhead + 4 => format!(
                            "{verb} {}",
                            crate::utils::text::ellipsize(t, width_usize - overhead)
                        ),
                        Some(_) => terse.clone(),
                        None => fallback.to_owned(),
                    };
                    (label, terse.as_str(), 1, None)
                }
                EffectOutcome::Succeeded => {
                    let overhead = verb.width() + 3;
                    let label = match title.as_deref() {
                        Some(t) if width_usize >= overhead + 4 => format!(
                            "{verb} {}",
                            crate::utils::text::ellipsize(t, width_usize - overhead)
                        ),
                        Some(_) => terse.clone(),
                        None => fallback.to_owned(),
                    };
                    (label, terse.as_str(), 0, None)
                }
                EffectOutcome::Running => ("No result".to_owned(), "No result", 0, title),
            };
            bordered::summary(
                &mut lines,
                bordered::Summary {
                    label: &label,
                    terse,
                    failed,
                    running: 0,
                    trailing: trailing.as_deref(),
                    open: false,
                },
                width,
            );
            return RenderedEntry::owned(lines);
        }
    }
    let mut content = LinkedLines::default();
    let mut body_fold = None;
    let content_width = width.saturating_sub(if entry.group.is_some() {
        BORDER_WIDTH
    } else {
        0
    });
    let in_progress = entry.entry.in_progress();
    let packed = entry.group.is_some() || entry.follows_tool;
    match entry.entry {
        H::Reasoning(reasoning) => {
            push_group_gap(&mut content, packed);
            push_reasoning(
                &mut content,
                &reasoning.text,
                in_progress,
                entry.local,
                expansion.entry,
                pulse_frame,
                content_width,
            );
        }
        H::Effect(effect) => {
            push_group_gap(&mut content, packed);
            body_fold = push_effect(
                &mut content,
                effect,
                EffectView {
                    group_marker: entry
                        .group
                        .as_ref()
                        .map(|_| if expansion.group.open() { "▪" } else { "└" }),
                    index: entry.index,
                    rev: entry.rev,
                    in_progress,
                    local: entry.local,
                    expanded: expansion.entry,
                    full: expansion.full,
                    automatic: expansion.automatic,
                    stream_delta: entry.stream_delta.filter(|_| {
                        entry.group.is_none() || expansion.group.open() || expansion.entry
                    }),
                    spawn_label: entry.spawn_label,
                },
                entry.attached_output,
                pulse_frame,
                content_width,
                cache,
            );
        }
        H::Interrupt(marker) => push_interrupt(&mut content, marker.retryable),
        H::Callback(_) => {}
        H::Notice(notice) => push_notice(
            &mut content,
            notice,
            content_width,
            (entry.local, rewind),
            packed,
        ),
        H::Checkpoint(checkpoint) => push_checkpoint(
            &mut content,
            checkpoint,
            content_width,
            (entry.local, expansion.entry),
            in_progress,
            pulse_frame,
        ),
        H::AgentResult(result) => push_agent_result(&mut content, result, content_width),
        H::Message(_) | H::Unknown => {}
    }
    if let Some(group) = &entry.group {
        if expansion.group.open() {
            prefix_group_body(
                &mut content,
                if expansion.group.failures_only() {
                    group.last_failed
                } else {
                    group.last
                },
            );
        } else {
            content.prefix(|_| ratatui::text::Span::raw("  "));
        }
    }
    let offset = lines.len();
    let group_indent = if entry.group.is_some() {
        BORDER_WIDTH
    } else {
        0
    };
    lines.append(content);
    let rendered = RenderedEntry::owned(lines);
    let rendered = match body_fold {
        Some((row, start, width)) => rendered.with_fold_span(
            offset + row,
            start + group_indent,
            width,
            format!("{}{}", crate::transcript::BODY_PREFIX, entry.id),
        ),
        None => rendered,
    };
    fold_header(rendered, header_span, entry.group.as_ref())
}

/// A folded group header's `N failed` tally folds the group on its failures.
fn fold_header(
    rendered: RenderedEntry,
    header_span: Option<(usize, u16, u16)>,
    group: Option<&crate::transcript::grouping::Group<'_>>,
) -> RenderedEntry {
    match (header_span, group) {
        (Some((row, start, width)), Some(group)) => {
            rendered.with_fold_span(row, start, width, group.failures_key())
        }
        _ => rendered,
    }
}

/// Settled verb and count-only fallback for a lone collapsed tool summary.
fn lone_summary_terms(effect: &crate::server::EffectEntry) -> (&str, &'static str) {
    if effect.is_agent_shell() {
        return ("Ran", "Ran 1 shell command");
    }
    let raw = effect.summary().0;
    let verb = if !raw.is_empty()
        && !matches!(
            raw,
            "Running" | "Reading" | "Editing" | "Writing" | "Searching" | "Fetching" | "Calling"
        ) {
        raw
    } else {
        match effect.kind() {
            Some("file_read") => "Read",
            Some("file_edit") => "Edited",
            Some("file_write") => "Wrote",
            Some("file_search") => "Searched",
            Some("web_search") => "Searched",
            Some("web_fetch") => "Fetched",
            _ => "Called",
        }
    };
    (verb, "Called 1 tool")
}

/// Columns the bar down a `/btw` side thread takes.
const SIDE_BAR_WIDTH: u16 = 2;

/// A side thread's question or answer behind a bar, so it reads apart from the conversation around it.
fn side_thread(width: u16, render: impl FnOnce(u16) -> RenderedEntry) -> RenderedEntry {
    let inner = render(width.saturating_sub(SIDE_BAR_WIDTH));
    let mut cells = inner.table_cells().to_vec();
    for cell in &mut cells {
        cell.area.x += SIDE_BAR_WIDTH;
        for span in &mut cell.spans {
            (span.x0, span.x1) = (span.x0 + SIDE_BAR_WIDTH, span.x1 + SIDE_BAR_WIDTH);
        }
    }
    let fold_spans = inner
        .fold_spans()
        .iter()
        .map(|&(row, start, width, ref key)| (row, start + SIDE_BAR_WIDTH, width, key.clone()))
        .collect();
    let mut body = inner.into_linked();
    body.prefix(|_| Span::styled("│ ", theme::text(theme::primary())));
    RenderedEntry::owned(body)
        .with_cells(cells)
        .with_fold_spans(fold_spans)
}

/// Whether this entry paints a `/raw` agent message.
pub(super) fn is_raw(entry: &TranscriptEntry<'_>, raw: bool) -> bool {
    raw && matches!(entry.entry, crate::server::HistoryEntry::Message(message) if message.role == "assistant")
}

/// The `(border, gutter)` columns opening this entry's rows: its border glyphs, then an edit diff's gutter.
pub(super) fn chrome(entry: &TranscriptEntry<'_>, expanded: bool) -> (u16, u16) {
    use crate::server::HistoryEntry as H;
    let group = if entry.group.is_some() {
        BORDER_WIDTH
    } else {
        0
    };
    let (own, gutter) = match entry.entry {
        H::Effect(effect) => (
            BORDER_WIDTH,
            effect::diff_gutter(effect, expanded).unwrap_or(0),
        ),
        H::Interrupt(_) => (INSET_WIDTH, 0),
        H::Notice(_) if entry.local => (INSET_WIDTH, 0),
        _ => (0, 0),
    };
    (group + own, gutter)
}

/// `.tool-group` packs its members, so only the entry opening the group is preceded by a gap.
fn push_group_gap(lines: &mut LinkedLines, grouped: bool) {
    if !grouped {
        lines.push_gap();
    }
}

fn push_interrupt(lines: &mut LinkedLines, retryable: bool) {
    let mut spans = vec![
        inset_prefix(theme::text(theme::foreground())),
        Span::styled(
            "Interrupted · What should Agere do instead?",
            theme::text(theme::warning()),
        ),
    ];
    if retryable {
        spans.push(Span::styled(" Or /retry to resume.", theme::muted_style()));
    }
    lines.push(Line::from(spans));
}

pub(super) fn expand_marker(expanded: bool) -> &'static str {
    if expanded { "⏷" } else { "⏵" }
}
