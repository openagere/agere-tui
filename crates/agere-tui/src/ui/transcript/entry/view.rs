//! Per-frame state an entry renders with: its folds, its turn's `Worked for` group, its queue state.

use std::collections::HashSet;

use super::DetailsView;
use crate::transcript::TranscriptEntry;

/// Per-frame queue state a queued prompt renders with.
#[derive(Clone, Copy, Default)]
pub(in crate::ui::transcript) struct QueueView<'a> {
    /// Whether this prompt is the queue-mode highlight.
    pub selected: bool,
    /// Whether the header names the paused queue's shortcuts (held, queue mode closed).
    pub paused: bool,
    /// The queue keys the header shows after its label.
    pub hints: &'a [crate::hints::Hint],
    /// The header's note on the slash command deferred while starting.
    pub note: Option<&'a str>,
}

#[derive(Clone, Copy)]
pub(in crate::ui::transcript) struct ExpansionView<'a> {
    pub entry: bool,
    pub visible: bool,
    pub automatic: bool,
    /// A prompt's pastes shown in full, bit `i` for its `i`th.
    pub pastes: u64,
    pub group: crate::transcript::grouping::GroupFold,
    /// A long result body shows every row, under its `… +N lines` fold.
    pub full: bool,
    /// `/raw`: an agent message shows its Markdown source.
    pub raw: bool,
    /// The turn's `Worked for` group this entry is a step of.
    pub details: Option<DetailsView<'a>>,
}

impl<'a> ExpansionView<'a> {
    /// The fold state of `entry` read from the `expanded` keys, as a step of `details` when it is one.
    pub fn of(
        expanded: &HashSet<String>,
        entry: &TranscriptEntry<'_>,
        details: Option<&'a crate::transcript::TurnDetails>,
        raw: bool,
    ) -> Self {
        let open = entry.is_open(expanded);
        let group = entry.group_fold(expanded);
        Self {
            entry: open,
            visible: entry.visible_in_group(group, |key| expanded.contains(key)),
            automatic: entry.file_preview
                && (!expanded.contains(entry.id) || entry.grouped_preview(expanded)),
            pastes: entry.pastes_open(expanded),
            group,
            full: open
                && expanded.contains(&format!("{}{}", crate::transcript::BODY_PREFIX, entry.id)),
            raw,
            details: details.map(|details| DetailsView {
                details,
                expanded: expanded.contains(&details.key),
            }),
        }
    }

    /// Whether the entry's own rows show: not folded into a tool group or a turn's `Worked for` group,
    /// and a failed call when the group shows only those.
    pub fn content_visible(&self) -> bool {
        self.visible && self.details.is_none_or(|view| view.expanded)
    }
}
