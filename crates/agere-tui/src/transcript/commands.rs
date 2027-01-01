//! Live tool visibility and refresh deadlines.

use super::{StoredEntry, Transcript, folds};
use crate::clock::{self, UiInstant};
use crate::server::{EffectEntry, EffectOutcome};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// How long a finished row rests once nothing else runs: a failure longer, so it can be read.
const FINISHED_HOLD_ALONE: Duration = Duration::from_secs(2);
const FINISHED_HOLD_FAILED_ALONE: Duration = Duration::from_secs(5);
/// How long a finished row stays when another command takes over the floor.
const FINISHED_HOLD_REPLACED: Duration = Duration::from_secs(1);
const FINISHED_HOLD_FAILED_REPLACED: Duration = Duration::from_secs(2);
/// How long a fast non-shell tool rests so it does not vanish instantaneously.
const FINISHED_HOLD_FAST: Duration = Duration::from_millis(600);
/// How long a silent live preview owner keeps the floor before yielding to another active task.
const OWNER_STALE: Duration = Duration::from_secs(10);

pub(super) struct Activity {
    pinned: bool,
    output_since: u64,
    start: UiInstant,
    show: UiInstant,
    seconds: u64,
    visible: bool,
    output_end: usize,
    has_output: bool,
    refresh: Option<UiInstant>,
    last: UiInstant,
    progressed: UiInstant,
    finished: Option<UiInstant>,
    shell: bool,
    /// The settled outcome, once there is one.
    outcome: EffectOutcome,
}

impl Activity {
    pub(super) fn finished(&self) -> bool {
        self.finished.is_some()
    }

    fn refresh_output(&mut self, effect: &EffectEntry, now: UiInstant, revision: u64) {
        let end = effect.preview_output().len();
        let has_output = has_visible_output(effect, end);
        if has_output && (!self.has_output || clock::since(self.progressed) >= OWNER_STALE) {
            self.output_since = revision;
        }
        if end > self.output_end || (has_output && !self.has_output) {
            self.progressed = now;
        }
        self.output_end = end;
        self.has_output = has_output;
        self.last = now;
        self.refresh = None;
    }

    /// How long the settled row rests before it leaves the live list.
    fn hold(&self, replaced: bool) -> Duration {
        if !self.shell {
            return FINISHED_HOLD_FAST;
        }
        match (self.outcome, replaced) {
            (EffectOutcome::Failed, true) => FINISHED_HOLD_FAILED_REPLACED,
            (_, true) => FINISHED_HOLD_REPLACED,
            (EffectOutcome::Failed, false) => FINISHED_HOLD_FAILED_ALONE,
            (_, false) => FINISHED_HOLD_ALONE,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct LiveTool {
    pub first: bool,
    pub finished: bool,
    pub rows: usize,
    pub seconds: u64,
    pub output_end: usize,
    /// Live calls of the group past the row limit, painted as `+N more` after the last shown one.
    pub more: usize,
}

pub(super) fn tracked(kind: Option<&str>) -> bool {
    matches!(
        kind,
        Some(
            "shell"
                | "file_read"
                | "file_edit"
                | "file_write"
                | "file_search"
                | "web_search"
                | "web_fetch"
                | "subagent"
        )
    )
}

fn has_visible_output(effect: &EffectEntry, end: usize) -> bool {
    let text = effect.preview_output().get(..end).unwrap_or("");
    let start = text.ceil_char_boundary(text.len().saturating_sub(4096));
    !crate::utils::clean::clean_output(&text[start..])
        .trim()
        .is_empty()
}

pub(super) fn update(
    tools: &mut HashMap<String, Activity>,
    id: &str,
    effect: &EffectEntry,
    added: bool,
    revision: u64,
) {
    let now = clock::now();
    let shell = effect.kind() == Some("shell");
    let finished = effect.is_terminal();
    if finished {
        let existing = tools.get(id);
        if existing.is_some_and(Activity::finished) || (!added && existing.is_none()) {
            return;
        }
        if effect.kind() == Some("subagent") {
            tools.remove(id);
            return;
        }
        // Only the latest completion owns the hold.
        tools.retain(|_, tool| !tool.finished());
    } else if !effect.is_running() {
        tools.remove(id);
        return;
    } else if let Some(tool) = tools.get_mut(id) {
        let next = tool.last + Duration::from_millis(50);
        if next <= now || !tool.visible {
            tool.refresh_output(effect, now, revision);
        } else {
            tool.refresh = Some(next);
        }
        return;
    }
    let start = tools.get(id).map_or(now, |tool| tool.start);
    let visible = shell || finished;
    let output_end = effect.preview_output().len();
    tools.insert(
        id.to_owned(),
        Activity {
            pinned: false,
            output_since: revision,
            start,
            show: if visible {
                now
            } else {
                now + Duration::from_millis(150)
            },
            seconds: clock::since(start).as_secs(),
            visible,
            output_end,
            has_output: has_visible_output(effect, output_end),
            refresh: None,
            last: now,
            progressed: now,
            finished: finished.then_some(now),
            shell,
            outcome: effect.outcome(),
        },
    );
}

impl Transcript {
    pub(crate) fn prepare_tools(&mut self, height: u16, expanded: &HashSet<String>) {
        for (id, tool) in &mut self.live_tools {
            let pinned = expanded.contains(id) && expanded.contains(&folds::pin_key(id));
            if tool.pinned != pinned {
                tool.pinned = pinned;
                self.next_rev += 1;
            }
        }
        // The live block's row budget: a title each, the owner's output, and a `+N more` row past it.
        let limit = usize::from(height / 3).clamp(2, 10);
        if self.tool_limit != limit {
            self.tool_limit = limit;
            self.next_rev += 1;
        }
    }

    pub(super) fn tool_deadline(&self) -> Option<UiInstant> {
        let replaced = self.running_holds_floor();
        self.live_tools
            .values()
            .map(|tool| {
                if let Some(at) = tool.finished {
                    return at + tool.hold(replaced);
                }
                let tick = if tool.visible {
                    tool.start + Duration::from_secs((tool.seconds + 1).max(3))
                } else {
                    tool.show
                };
                tool.refresh.map_or(tick, |at| at.min(tick))
            })
            .min()
    }

    /// Whether a running command holds the floor, so a finished row stands down.
    fn running_holds_floor(&self) -> bool {
        self.live_tools
            .values()
            .any(|tool| tool.finished.is_none() && tool.visible)
    }

    pub(super) fn refresh_tools(&mut self) {
        let now = clock::now();
        let replaced = self.running_holds_floor();
        self.live_tools.retain(|_, tool| {
            tool.finished
                .is_none_or(|at| clock::since(at) < tool.hold(replaced))
        });
        for (id, tool) in &mut self.live_tools {
            if tool.finished.is_some() {
                continue;
            }
            tool.visible = now >= tool.show;
            tool.seconds = clock::since(tool.start).as_secs();
            if tool.refresh.is_some_and(|at| at <= now)
                && let Some(&i) = self.indices.get(id)
                && let super::HistoryEntry::Effect(effect) = &self.entries[i].typed
            {
                tool.refresh_output(effect, now, self.entries[i].rev);
            }
        }
        self.next_rev += 1;
    }

    /// Walk only this group's members, in transcript order.
    pub(super) fn live_previews(
        &self,
        members: &[(usize, &StoredEntry)],
    ) -> HashMap<usize, LiveTool> {
        let mut previews = HashMap::new();
        if self.live_tools.is_empty() {
            return previews;
        }
        let mut automatic = Vec::new();
        let mut shown = Vec::new();
        for &(index, entry) in members {
            let Some(tool) = self.live_tools.get(&entry.id) else {
                continue;
            };
            previews.insert(
                index,
                LiveTool {
                    first: false,
                    finished: tool.finished(),
                    rows: usize::from(tool.pinned),
                    seconds: tool.seconds,
                    output_end: tool.output_end,
                    more: 0,
                },
            );
            if tool.pinned && !tool.finished() {
                shown.push(index);
            } else if tool.visible && !tool.pinned {
                automatic.push((index, tool));
            }
        }
        if previews.is_empty() {
            return previews;
        }
        let limit = if self.tool_limit == 0 {
            8
        } else {
            self.tool_limit
        };
        let owner = output_owner(&automatic);
        let running = automatic
            .iter()
            .filter(|(_, tool)| !tool.finished())
            .count();
        let extra = usize::from(owner.is_some());
        if running > 0 && automatic.len() + extra > limit {
            automatic.retain(|(_, tool)| !tool.finished());
        }
        let more = if automatic.len() + extra > limit {
            let cap = limit - 1 - usize::from(owner.is_some() && limit >= 3);
            let oldest = automatic[0].0;
            automatic.sort_unstable_by_key(|&(i, tool)| {
                (Some(i) != owner, i != oldest, !tool.has_output, i)
            });
            automatic.truncate(cap);
            running.saturating_sub(cap)
        } else {
            0
        };
        let owner = owner.or_else(|| {
            automatic
                .iter()
                .rev()
                .find(|(_, t)| !t.finished())
                .or(automatic.last())
                .map(|(i, _)| *i)
        });
        let spare = limit - usize::from(more > 0) - automatic.len();
        for (index, _) in automatic {
            if let Some(preview) = previews.get_mut(&index) {
                preview.rows = if Some(index) == owner {
                    (1 + spare).min(6)
                } else {
                    1
                };
            }
            shown.push(index);
        }
        if let Some(first) = shown.iter().min().and_then(|i| previews.get_mut(i)) {
            first.first = true;
        }
        if let Some(last) = shown.iter().max().and_then(|i| previews.get_mut(i)) {
            last.more = more;
        }
        previews
    }
}

/// Keep the earliest uninterrupted stream, yielding to fresh output after a pause.
fn output_owner(tools: &[(usize, &Activity)]) -> Option<usize> {
    let running = tools.iter().any(|(_, tool)| !tool.finished());
    let now = clock::now();
    tools
        .iter()
        .filter(|(_, tool)| tool.has_output && (!running || !tool.finished()))
        .min_by_key(|(index, tool)| {
            let fresh = now.duration_since(tool.progressed) < OWNER_STALE;
            let order = if fresh { tool.output_since } else { u64::MAX };
            (order, std::cmp::Reverse(tool.progressed), *index)
        })
        .map(|(index, _)| *index)
}
