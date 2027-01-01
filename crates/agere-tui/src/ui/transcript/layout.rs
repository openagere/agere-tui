//! Cached transcript entry heights and cumulative positions.

use std::collections::HashSet;

use super::entry;
use super::viewport::measure_known;
use crate::transcript::{Transcript, TranscriptEntry, grouping::GroupFold};
use crate::ui::markdown;
use crate::utils::transcript_cache::{
    EntryGeometry, LayoutEntry, TranscriptCache, TranscriptLayout,
};

/// The most rows a layout keeps: rows are `u16`, and the banner and scroll math sit on top.
const MAX_ROWS: u32 = 60_000;

/// `None` when an uncached layout grows past `limit` rows: it stops there and stores nothing.
/// Past [`MAX_ROWS`], only the newest entries that fit are laid out.
pub(super) fn build<'a>(
    cache: &'a mut TranscriptCache,
    markdown_cache: &mut markdown::MarkdownCache,
    expanded: &HashSet<String>,
    transcript: &Transcript,
    (paused, raw, details): (bool, bool, Option<DetailsContext>),
    limit: Option<u16>,
) -> Option<&'a TranscriptLayout> {
    let width = cache.width();
    let revision = transcript.revision();
    if cache.layout(revision).is_none() {
        let mut top = 0u32;
        let mut tops = Vec::new();
        let mut entries = Vec::new();
        let mut queue_top = None;
        let mut prompts = Vec::new();
        let mut steers = Vec::new();
        let running = details.is_some_and(|context| context.running);
        let turn_at = |prompt: usize| {
            let mut turns =
                details.map_or_else(Vec::new, |_| transcript.turn_details(prompt, running));
            for turn in &mut turns {
                turn.close = transcript.closing_step(turn, |key| expanded.contains(key));
            }
            turns
        };
        // History still preparing starts mid-turn: that turn's prompt sits above the laid-out rows.
        let start = cache.history_from();
        let mut groups: Vec<_> = (transcript.turn_prompt(start))
            .filter(|_| start > 0 && details.is_some())
            .map(turn_at)
            .unwrap_or_default();
        for entry in transcript.lines_from(start) {
            // A steer continues its turn: it pins under the turn's prompt, not instead of it.
            if transcript.settled_prompt(entry.index).is_some() {
                match entry.steer {
                    true => steers.push(entries.len()),
                    false => {
                        prompts.push(entries.len());
                        groups.extend(turn_at(entry.index));
                    }
                }
            }
            let at = groups.partition_point(|group| group.last < entry.index);
            let group = groups.get(at).filter(|group| group.contains(entry.index));
            let expansion = entry::ExpansionView::of(expanded, &entry, group, raw);
            if entry.pending && queue_top.is_none() {
                queue_top = Some(top);
            }
            let key = geometry_key(&entry, expansion, revision);
            let geometry = cache.geometry(entry.index, key, || {
                let rendered = entry::render(
                    &entry,
                    width,
                    expansion,
                    0,
                    entry::QueueView {
                        paused,
                        ..entry::QueueView::default()
                    },
                    false,
                    Some(markdown_cache),
                );
                let prewrapped = rendered.prewrapped(width);
                EntryGeometry {
                    height: measure_known(rendered.lines(), width, prewrapped),
                    prewrapped,
                }
            });
            tops.push(top);
            entries.push(LayoutEntry {
                index: entry.index,
                top: 0,
                height: geometry.height,
                prewrapped: geometry.prewrapped,
            });
            top += u32::from(geometry.height);
            if limit.is_some_and(|limit| top > u32::from(limit)) {
                return None;
            }
        }
        // Saturating at `u16::MAX` rows would pin the view above the newest entries.
        let skip = tops
            .partition_point(|&at| top - at > MAX_ROWS)
            .min(tops.len().saturating_sub(1));
        let base = tops.get(skip).copied().unwrap_or(0);
        entries.drain(..skip);
        for (entry, at) in entries.iter_mut().zip(&tops[skip..]) {
            entry.top = (at - base) as u16;
        }
        let shift = |positions: Vec<usize>| -> Vec<usize> {
            positions
                .into_iter()
                .filter_map(|at| at.checked_sub(skip))
                .collect()
        };
        let (prompts, steers) = (shift(prompts), shift(steers));
        let queue_top = queue_top.map(|at: u32| at.saturating_sub(base) as u16);
        let height = u16::try_from(top - base).unwrap_or(u16::MAX);
        let layout = cache.store_layout(revision, height, entries, queue_top, prompts);
        (layout.details, layout.steers, layout.trimmed) = (groups, steers, base);
    }
    cache.layout(revision)
}

/// Whether turns collapse their details (`collapse_turn_details`), and whether one is running.
#[derive(Clone, Copy)]
pub(super) struct DetailsContext {
    pub running: bool,
}

impl DetailsContext {
    /// The context `app` collapses turns in; a subagent's view keeps them all, its prompts sit in another session.
    pub(super) fn of(app: &crate::app::App) -> Option<Self> {
        (app.view.collapse_turn_details && app.subagents.viewed_subagent_id.is_none()).then_some(
            Self {
                running: matches!(app.session.status, crate::app::Status::Generating { .. }),
            },
        )
    }
}

/// Neighbors, folds and live previews can change geometry without changing the entry.
fn geometry_key(entry: &TranscriptEntry<'_>, view: entry::ExpansionView<'_>, revision: u64) -> u64 {
    let group = entry.group.as_ref();
    let step = view.details;
    let live_header =
        view.group == GroupFold::All && group.is_some_and(|g| g.first && !g.finalized);
    let revision = if entry.live.is_some()
        || live_header
        || entry.spawn_label.is_some()
        || group.is_some_and(|g| g.agents.is_some())
    {
        revision
    } else {
        entry.rev
    };
    let flags = [
        entry.live.is_some(),
        view.full,
        view.group.failures_only(),
        view.group.open(),
        group.is_some_and(|g| g.shows_header(view.group)),
        group.is_some(),
        view.entry,
        view.visible,
        group.is_some_and(|g| g.first),
        entry.queue_header,
        entry.follows_tool,
        view.automatic,
        step.is_some(),
        step.is_some_and(|step| step.expanded),
        step.is_some_and(|step| step.first(entry.index)),
        step.is_some_and(|step| step.last(entry.index)),
    ];
    let key = flags
        .into_iter()
        .fold(revision, |key, flag| (key << 1) | u64::from(flag));
    key.wrapping_add(view.pastes.wrapping_mul(0x9E37_79B9_7F4A_7C15))
}
