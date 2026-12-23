//! Live tool visibility and refresh deadlines.

use super::Transcript;
use crate::clock::{self, UiInstant};
use crate::server::EffectEntry;
use std::time::Duration;

/// How long a finished row rests once nothing else runs.
const FINISHED_HOLD_ALONE: Duration = Duration::from_secs(3);
/// How long a finished row stays when another command takes over the floor.
const FINISHED_HOLD_REPLACED: Duration = Duration::from_secs(1);

pub(super) struct Activity {
    pub(super) id: String,
    start: UiInstant,
    show: UiInstant,
    seconds: u64,
    visible: bool,
    output_end: usize,
    refresh: Option<UiInstant>,
    last: UiInstant,
    finished: Option<UiInstant>,
}

impl Activity {
    pub(super) fn finished(&self) -> bool {
        self.finished.is_some()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct LiveTool {
    pub first: bool,
    pub finished: bool,
    pub rows: usize,
    pub seconds: u64,
    pub output_end: usize,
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

pub(super) fn update(tools: &mut Vec<Activity>, id: &str, effect: &EffectEntry) {
    let now = clock::now();
    let shell = effect.kind() == Some("shell");
    let new = !tools.iter().any(|tool| tool.id == id);
    if shell && new {
        tools.retain(|tool| tool.finished.is_none());
    }
    if effect.is_terminal() {
        if shell && new {
            tools.push(Activity {
                id: id.to_owned(),
                start: now,
                show: now,
                seconds: 0,
                visible: true,
                output_end: effect.output_text().len(),
                refresh: None,
                last: now,
                finished: Some(now),
            });
        } else if let Some(rank) = tools.iter().position(|tool| tool.id == id && shell) {
            if rank + 1 < tools.len() {
                tools.remove(rank);
                return;
            }
            let tool = &mut tools[rank];
            tool.visible = true;
            if tool.finished.is_none() {
                tool.finished = Some(now);
                tool.seconds = clock::since(tool.start).as_secs();
                tool.refresh = None;
                tool.output_end = effect.output_text().len();
            }
        }
        tools.retain(|tool| tool.id != id || tool.finished.is_some());
        return;
    }
    if let Some(tool) = tools.iter_mut().find(|tool| tool.id == id) {
        let next = tool.last + Duration::from_millis(50);
        if next <= now || !tool.visible {
            tool.output_end = effect.output_text().len();
            tool.last = now;
            tool.refresh = None;
        } else {
            tool.refresh = Some(next);
        }
    } else {
        tools.push(Activity {
            id: id.to_owned(),
            start: now,
            show: if shell {
                now
            } else {
                now + Duration::from_millis(150)
            },
            seconds: 0,
            visible: shell,
            output_end: effect.output_text().len(),
            refresh: None,
            last: now,
            finished: None,
        });
    }
}

impl Transcript {
    pub(crate) fn set_tool_height(&mut self, height: u16) {
        let limit = usize::from(height / 4).clamp(1, 8);
        if self.tool_limit != limit {
            self.tool_limit = limit;
            self.next_rev += 1;
        }
    }

    pub(crate) fn tool_deadline(&self) -> Option<UiInstant> {
        let hold = self.finished_hold();
        self.live_tools
            .iter()
            .map(|tool| {
                if let Some(at) = tool.finished {
                    return at + hold;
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
            .iter()
            .any(|tool| tool.finished.is_none() && tool.visible)
    }

    /// How long a finished row rests: alone it lingers, another command takes its place.
    fn finished_hold(&self) -> Duration {
        if self.running_holds_floor() {
            FINISHED_HOLD_REPLACED
        } else {
            FINISHED_HOLD_ALONE
        }
    }

    pub(crate) fn refresh_tools(&mut self) {
        let now = clock::now();
        let hold = self.finished_hold();
        self.live_tools
            .retain(|tool| tool.finished.is_none_or(|at| clock::since(at) < hold));
        for tool in &mut self.live_tools {
            if tool.finished.is_some() {
                continue;
            }
            tool.visible = now >= tool.show;
            tool.seconds = clock::since(tool.start).as_secs();
            if tool.refresh.is_some_and(|at| at <= now) {
                tool.last = now;
                tool.refresh = None;
                if let Some(&i) = self.indices.get(&tool.id)
                    && let super::HistoryEntry::Effect(effect) = &self.entries[i].typed
                {
                    tool.output_end = effect.output_text().len();
                }
            }
        }
        self.next_rev += 1;
    }

    pub(super) fn live_tool(&self, id: &str) -> Option<LiveTool> {
        let rank = self.live_tools.iter().position(|tool| tool.id == id)?;
        let tool = &self.live_tools[rank];
        // A finished row stands down while a command still runs: only the live one shows.
        let floor = self.running_holds_floor();
        let hidden = |tool: &Activity| floor && tool.finished.is_some();
        if hidden(tool) {
            return None;
        }
        let total = self.live_tools.iter().take_while(|t| t.visible).count();
        let limit = if self.tool_limit == 0 {
            8
        } else {
            self.tool_limit
        };
        let rows = if !tool.visible {
            0
        } else if rank + 1 == total {
            limit.saturating_sub(rank).clamp(limit.min(2), 6)
        } else {
            1
        };
        Some(LiveTool {
            first: self.live_tools[..rank].iter().all(hidden),
            finished: tool.finished.is_some(),
            rows,
            seconds: tool.seconds,
            output_end: tool.output_end,
        })
    }
}
