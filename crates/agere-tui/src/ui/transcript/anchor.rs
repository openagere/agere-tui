//! Hold a toggled entry steady and reveal what its expansion uncovered.

use super::sticky;
use crate::transcript::Transcript;
use crate::utils::scroll::{ScrollAnchor, anchored_row, offset_at, reveal};
use crate::utils::transcript_cache::{LayoutEntry, TranscriptLayout};

/// Document geometry the anchor resolves against.
pub(super) struct Document<'a> {
    pub layout: &'a TranscriptLayout,
    pub transcript: &'a Transcript,
    pub expanded: &'a std::collections::HashSet<String>,
    /// Document row of the first entry, under the banner and its gap.
    pub top: u16,
    pub total: u16,
    pub viewport: u16,
    pub sticky: sticky::Geometry<'a>,
}

/// `(scroll, scroll_target)` holding the entry steady then gliding its expansion into view.
pub(super) fn resolve(anchor: &ScrollAnchor, document: &Document<'_>) -> Option<(u16, u16)> {
    let entries = &document.layout.entries;
    let position = entries
        .binary_search_by_key(&anchor.index, |entry| entry.index)
        .ok()?;
    let entry = &entries[position];
    let value = document.transcript.entry(anchor.index)?;
    // A loop prompt's title follows its two gap rows, or none when packed under another prompt.
    let loop_header = 2 * u16::from(!value.follows_user);
    let fold = value.group_fold(document.expanded);
    let entry_open = value.is_open(document.expanded);
    let live_first = value
        .live_preview(fold, entry_open)
        .is_some_and(|tool| tool.first);
    let (fired_loop, group) = (value.fired_loop.is_some(), value.group);
    let key = anchor.key.as_deref();
    let details = key.and_then(|key| {
        let turn = document.layout.details_of(anchor.index)?;
        (turn.key == key).then_some(turn)
    });
    // An entry opening a `Worked for` turn paints the turn's gap and header rows above its own steps; a click toggling
    // anything but the turn keeps them shown, while Ctrl+O may fold the turn.
    let opens_turn = |index: usize| {
        key.is_some()
            && details.is_none()
            && (document.layout.details_of(index)).is_some_and(|turn| turn.first == index)
    };
    let turn_rows = 2 * u16::from(opens_turn(anchor.index));
    let lead = u16::from(!value.follows_tool);
    // The header follows any gap row, and a group's first member row sits under the group header.
    let header = turn_rows
        + match &group {
            _ if details.is_some() => 1,
            None if fired_loop => loop_header,
            None => u16::from(live_first || !value.follows_tool),
            Some(group) if group.first && key.is_some_and(|key| !group.matches_key(key)) => {
                let group_rows = if group.shows_header(fold) {
                    lead + 1
                } else {
                    0
                };
                group_rows + u16::from(live_first)
            }
            Some(group) if group.first => lead,
            Some(_) => u16::from(live_first),
        };
    // A fold leaves no rows for a member: the header of its block lands under the pinned prompt after
    // a bulk fold, and just above the pointer after a click (only an outline click hides the member clicked).
    let block_start = match (details, &group) {
        (Some(turn), _) => (anchor.index != turn.first).then(|| {
            let start = entries.binary_search_by_key(&turn.first, |entry| entry.index);
            start.ok().map(|start| &entries[start])
        }),
        (None, Some(group)) if !group.first && entry.height == 0 => {
            Some(group_start(document, &entries[..position], &group.key))
        }
        _ => None,
    };
    let (entry, row) = match block_start {
        Some(start) => {
            let start = start?;
            let start_gap = if details.is_some() {
                1
            } else {
                i32::from(
                    !document
                        .transcript
                        .entry(start.index)
                        .is_some_and(|entry| entry.follows_tool),
                )
            };
            let header =
                (i32::from(anchor.landing) - start_gap).max(i32::from(anchor.inset) - start_gap);
            (
                start,
                key.map(|_| header - 2 * i32::from(opens_turn(start.index))),
            )
        }
        None => (entry, Some(anchored_row(anchor, header, entry.height))),
    };
    let top = document.top.saturating_add(entry.top);
    let max_scroll = document.total.saturating_sub(document.viewport);
    let held = |inset: u16| i32::from(top) - row.unwrap_or(i32::from(inset) - 1);
    let scroll = offset_at(document.total, document.viewport, settle(document, held));
    let Some(key) = key.filter(|_| anchor.reveal) else {
        return Some((scroll, scroll));
    };
    // An unfolded `Worked for` group reveals all its steps; a tool group, its members.
    let mut read = document.transcript.ordered_reader();
    let mut in_block = |index: usize| {
        index == anchor.index
            || details.is_some_and(|turn| (turn.first..=turn.last).contains(&index))
            || read(index)
                .and_then(|value| value.group)
                .is_some_and(|group| group.matches_key(key))
    };
    let bottom = entries[position..]
        .iter()
        .take_while(|entry| in_block(entry.index))
        .last()
        .map_or(top, |last| {
            document
                .top
                .saturating_add(last.top)
                .saturating_add(last.height)
        });
    let position = i32::from(max_scroll - scroll);
    let shown = settle(document, |inset| {
        let viewport = document.viewport.saturating_sub(inset);
        reveal(position + i32::from(inset), viewport, top, bottom) - i32::from(inset)
    });
    Some((scroll, offset_at(document.total, document.viewport, shown)))
}

/// The viewport top `place` picks once it leaves room for the prompt pinned there.
fn settle(document: &Document<'_>, place: impl Fn(u16) -> i32) -> i32 {
    let max_scroll = document.total.saturating_sub(document.viewport);
    let first = place(0).clamp(0, i32::from(max_scroll)) as u16;
    place(sticky::inset(&document.sticky, first))
}

/// The layout entry opening group `key`, searched backwards from a member.
fn group_start<'a>(
    document: &Document<'_>,
    before: &'a [LayoutEntry],
    key: &str,
) -> Option<&'a LayoutEntry> {
    before.iter().rev().find(|entry| {
        document
            .transcript
            .entry(entry.index)
            .and_then(|value| value.group)
            .is_some_and(|group| group.first && group.matches_key(key))
    })
}
