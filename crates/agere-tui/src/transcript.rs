//! Transcript reducer: raw JSON and its typed render projection, kept in sync by id.

mod commands;
mod folds;
mod goal_notice;
pub(crate) mod grouping;
mod hook_anchor;
pub(crate) mod local;
mod older;
mod paste_folds;
pub(crate) mod patch;
mod prompt_hooks;
pub(crate) mod rewind_targets;
mod scheduled_loop;
mod settle;
mod shown;
mod subagent;
mod turn_details;
mod unanswered;

use std::collections::{HashMap, HashSet};

use crate::server::{EffectOutcome, HistoryEntry, NoticeDetail, is_discarded_draft};
use serde_json::Value;

pub(crate) use commands::LiveTool;
use grouping::is_hidden_hook_notice;
pub use grouping::{Group, effect_kind, groups_with_tools};
pub use older::HistoryCursor;
pub use paste_folds::{is_paste_key, paste_key};
use patch::appended_text;
pub use patch::apply_json_patch;
pub use scheduled_loop::{FiredLoop, split_prompt as split_loop_prompt};
pub use turn_details::{KEY_PREFIX as TURN_DETAILS_PREFIX, TurnDetails};

/// Key prefix of a long result body folded open on every row, followed by the entry's id.
pub const BODY_PREFIX: &str = "body:";

const FILE_PREVIEW_DURATION_MS: u64 = 2500;

#[derive(Default)]
pub struct Transcript {
    entries: Vec<StoredEntry>,
    indices: HashMap<String, usize>,
    /// Entries kept in store but not rendered: attached subagent notifications.
    hidden: HashSet<String>,
    child_statuses: HashMap<String, crate::server::SessionStatus>,
    /// Server rows a successful `/retry` replaced; a live snapshot keeps them hidden.
    dismissed: HashSet<String>,
    next_rev: u64,
    pub last_event_id: u64,
    /// Whether reasoning entries are shown (`show_thinking_nodes` config).
    show_reasoning: bool,
    /// Whether the live trailing tool group still spins: the group stays open
    /// across a successful turn, and leaves the tail on a non-grouping entry, a
    /// failed/interrupted turn, or a rebuild.
    live_tail_open: bool,
    live_tools: HashMap<String, commands::Activity>,
    tool_limit: usize,
    /// The running turn: a group off the tail stays live while one of its calls still runs.
    active_turn: Option<String>,
    file_preview: Option<(String, crate::clock::UiInstant)>,
    /// Highest `[Image #N]` a user message has shown, so a new paste numbers past it.
    highest_image_label: usize,
    /// Where paging resumes when older server history is not loaded yet.
    history_before_cursor: Option<HistoryCursor>,
    /// Whether a running `wait` hides behind the waiting status line. Only the
    /// main transcript has that line; a subagent's view keeps its `wait` row.
    hides_live_waits: bool,
}

pub struct Snapshot {
    entries: Vec<Value>,
    hidden: HashSet<String>,
    child_statuses: HashMap<String, crate::server::SessionStatus>,
    dismissed: HashSet<String>,
    last_event_id: u64,
    history_before_cursor: Option<HistoryCursor>,
}

struct StoredEntry {
    id: String,
    raw: Value,
    typed: HistoryEntry,
    rev: u64,
    local: bool,
    pending: bool,
    follows_user: bool,
    followed_by_user: bool,
    historical: bool,
    /// Client-pinned to the document bottom (the what's-new message mounts
    /// after the messages area, so later entries slot in above it).
    pinned_bottom: bool,
    /// The latest `/state/outputText` append this entry received (the stream
    /// line shows the last patch's delta, not the merged text).
    stream_delta: Option<String>,
    /// Completed subagent response carried by the following harness notification.
    attached_output: Option<String>,
    early_result: Option<&'static str>,
    /// The scheduled loop whose firing sent this user prompt.
    fired_loop: Option<FiredLoop>,
}

/// A borrowed renderable entry: its id, height-cache revision, and typed variant.
pub struct TranscriptEntry<'a> {
    pub index: usize,
    pub id: &'a str,
    pub rev: u64,
    pub local: bool,
    /// Aggregate tool/reasoning group this entry belongs to.
    pub group: Option<Group<'a>>,
    /// A failed call, the only member a failures-only fold shows.
    pub failed: bool,
    /// A live file result shown without a manual expansion.
    pub(crate) file_preview: bool,
    pub(crate) live: Option<LiveTool>,
    /// Queued prompt the server has accepted but not promoted to a turn yet.
    pub pending: bool,
    /// This prompt is visually packed against the previous user prompt.
    pub follows_user: bool,
    /// This tool row follows another tool row with no text or prompt between them.
    pub(crate) follows_tool: bool,
    /// The next user prompt is visually packed against this prompt.
    pub followed_by_user: bool,
    /// A message the user steered into the running turn.
    pub steer: bool,
    /// Opens the queued run, so it paints the `» Queued` header above itself.
    pub queue_header: bool,
    /// The latest text appended to a running effect's `state.outputText`.
    pub stream_delta: Option<&'a str>,
    /// Completed subagent response carried by the following harness notification.
    pub attached_output: Option<&'a str>,
    pub(crate) spawn_label: Option<&'static str>,
    /// The scheduled loop whose firing sent this user prompt.
    pub fired_loop: Option<&'a FiredLoop>,
    /// The pre-agent hook lines hanging under this user prompt.
    pub hook_lines: Vec<&'a NoticeDetail>,
    pub entry: &'a HistoryEntry,
}

impl TranscriptEntry<'_> {
    pub(crate) fn group_fold(&self, expanded: &HashSet<String>) -> grouping::GroupFold {
        use grouping::GroupFold;
        match self.group.as_ref() {
            None => GroupFold::Closed,
            Some(group) if expanded.contains(&group.key) => GroupFold::All,
            Some(group) if !expanded.is_empty() && expanded.contains(&group.failures_key()) => {
                GroupFold::Failures
            }
            _ => GroupFold::Closed,
        }
    }

    pub(crate) fn folds_to_summary(&self) -> bool {
        self.group.is_none()
            && !self.local
            && !self.file_preview
            && matches!(self.entry, HistoryEntry::Effect(effect)
                if (effect.is_agent_shell()
                    || matches!(
                        effect.kind(),
                        Some(
                            "file_read"
                                | "file_edit"
                                | "file_write"
                                | "file_search"
                                | "web_search"
                                | "web_fetch"
                        )
                    ))
                    && effect.is_terminal()
                    && effect.has_body())
    }

    pub(crate) fn live_preview(&self, fold: grouping::GroupFold, open: bool) -> Option<LiveTool> {
        self.live.filter(|tool| {
            (!fold.open() || (fold.failures_only() && !self.failed)) && (!tool.finished || !open)
        })
    }

    pub(crate) fn running_preview(&self) -> bool {
        self.live
            .is_some_and(|tool| !tool.finished && (tool.rows > 0 || tool.more > 0))
    }

    pub(crate) fn visible_in_group(
        &self,
        fold: grouping::GroupFold,
        expanded: impl Fn(&str) -> bool,
    ) -> bool {
        match fold {
            grouping::GroupFold::Closed => {
                self.group.is_none()
                    || self.preview_tool()
                    || (expanded(self.id) && expanded(&folds::pin_key(self.id)))
            }
            grouping::GroupFold::All => true,
            grouping::GroupFold::Failures => self.failed || self.running_preview(),
        }
    }

    pub(crate) fn preview_tool(&self) -> bool {
        if let Some(live) = self.live {
            return live.rows > 0;
        }
        self.file_preview
            || (self.group.as_ref().is_some_and(|g| !g.finalized)
                && matches!(self.entry, HistoryEntry::Effect(effect) if effect.is_running()))
    }

    fn preview_fold_key(&self) -> String {
        format!("folded-file-preview:{}", self.id)
    }

    pub(super) fn grouped_preview(&self, expanded: &HashSet<String>) -> bool {
        self.group.is_some()
            && (self.live.is_some() || self.preview_tool())
            && match self.group_fold(expanded) {
                grouping::GroupFold::Closed => true,
                grouping::GroupFold::Failures => !self.failed,
                grouping::GroupFold::All => false,
            }
    }

    /// Whether the body shows: `expanded` flips the default, and questions and `!` commands default open.
    pub fn is_open(&self, expanded: &HashSet<String>) -> bool {
        if self.file_preview {
            return expanded.is_empty()
                || (!expanded.contains(&self.preview_fold_key())
                    && !folds::manually_closed(expanded, self.id));
        }
        // A closed group remembers its members' folds, but only a pinned preview shows full output.
        if self.grouped_preview(expanded) && !expanded.contains(&folds::pin_key(self.id)) {
            return false;
        }
        expanded.contains(self.id) != grouping::opens_unfolded(self.entry)
    }
}

/// What every member of one tool group shares, computed once per group.
struct GroupSpan<'a> {
    end: usize,
    anchor: Option<&'a str>,
    visible: Vec<(usize, &'a StoredEntry)>,
    previews: HashMap<usize, LiveTool>,
    /// The last failed visible call, which closes the rail of a failures-only fold.
    last_failed: Option<usize>,
    /// The live trailing group still spins.
    open: bool,
    reasoning: bool,
    /// A reasoning row is still streaming.
    thinking: bool,
    hooks: usize,
    /// From the first visible member's creation to the last one's update, once every call has a result,
    /// a resumed call cut short included.
    elapsed_ms: Option<u64>,
}

impl Transcript {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            entries: self.entries.iter().map(|entry| entry.raw.clone()).collect(),
            hidden: self.hidden.clone(),
            child_statuses: self.child_statuses.clone(),
            dismissed: self.dismissed.clone(),
            last_event_id: self.last_event_id,
            history_before_cursor: self.history_before_cursor.clone(),
        }
    }

    pub fn restore(&mut self, snapshot: Snapshot) {
        self.file_preview = None;
        self.live_tools.clear();
        self.entries.clear();
        self.indices.clear();
        self.hidden = snapshot.hidden;
        self.child_statuses = snapshot.child_statuses;
        self.dismissed = snapshot.dismissed;
        self.next_rev += 1;
        self.last_event_id = snapshot.last_event_id;
        self.history_before_cursor = snapshot.history_before_cursor;
        for entry in snapshot.entries {
            self.insert(entry, true);
        }
    }

    /// Add a client row beside the conversation, leaving a live tool group at the tail open.
    pub fn add_aside(&mut self, params: &Value) {
        self.aside(|transcript| transcript.add(params));
    }

    /// Edit client rows beside the conversation, leaving a live tool group at the tail open.
    pub fn aside<R>(&mut self, edit: impl FnOnce(&mut Self) -> R) -> R {
        let open = self.live_tail_open;
        let result = edit(self);
        self.live_tail_open = open;
        result
    }

    /// Move entry `id` right below entry `after`.
    pub fn place_after(&mut self, id: &str, after: &str) {
        let (Some(&from), Some(&anchor)) = (self.indices.get(id), self.indices.get(after)) else {
            return;
        };
        let to = if from > anchor { anchor + 1 } else { anchor };
        if from == to {
            return;
        }
        let entry = self.entries.remove(from);
        self.entries.insert(to, entry);
        self.reindex(from.min(to));
    }

    /// Discard all visible entries for an optimistic `/clear`.
    pub fn clear(&mut self) {
        self.file_preview = None;
        self.live_tools.clear();
        self.entries.clear();
        self.indices.clear();
        self.hidden.clear();
        self.child_statuses.clear();
        self.dismissed.clear();
        self.next_rev += 1;
        self.live_tail_open = false;
        self.history_before_cursor = None;
    }

    /// A failed or interrupted turn settles the open live group; a successful
    /// one leaves it spinning.
    pub fn finalize_tool_group(&mut self) {
        self.live_tail_open = false;
    }

    /// Track the running turn; set through `App::set_active_turn`.
    pub fn set_active_turn(&mut self, turn: Option<String>) {
        if self.active_turn != turn {
            if turn.is_none() {
                self.live_tools.retain(|_, tool| tool.finished());
            } else {
                self.live_tools.clear();
            }
            self.active_turn = turn;
            self.next_rev += 1;
        }
    }

    /// Most recent non-empty assistant text, for `/copy`, skipping hidden entries
    /// and drafts a hook sent back or rejected.
    pub fn last_assistant_message(&self) -> Option<String> {
        self.entries
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, stored)| {
                if self.is_hidden(index) || is_discarded_draft(&stored.raw) {
                    return None;
                }
                let HistoryEntry::Message(message) = &stored.typed else {
                    return None;
                };
                if message.role != "assistant" {
                    return None;
                }
                let text = message.text("\n");
                (!text.trim().is_empty()).then_some(text)
            })
    }

    /// Highest `[Image #N]` any user message has shown in this transcript.
    pub fn highest_image_label(&self) -> usize {
        self.highest_image_label
    }

    /// Rewindable user messages as `(entry index, entry id, text)`, the text
    /// showing its collapsed pastes as their placeholders: server-owned
    /// user entries only, skipping queued prompts and local command rows.
    /// Prompts a scheduled loop sent are skipped too: the harness refuses to
    /// rewind to them.
    pub fn user_messages(&self) -> Vec<(usize, String, crate::collapsed_pastes::Collapsed)> {
        self.entries
            .iter()
            .enumerate()
            .filter(|(index, stored)| {
                !stored.local && stored.fired_loop.is_none() && !self.is_hidden(*index)
            })
            .filter_map(|(index, stored)| {
                let HistoryEntry::Message(message) = &stored.typed else {
                    return None;
                };
                (message.role == "user").then(|| {
                    let text = crate::display_content::render(
                        &message.text("\n"),
                        message.user_display_content.as_ref(),
                        0,
                    );
                    (index, stored.id.clone(), text)
                })
            })
            .collect()
    }

    /// Replace state from a full `PublicSessionState` (snapshot / session start).
    /// A rebuild settles every group, including the trailing one.
    pub fn load_snapshot(&mut self, state: &crate::server::PublicSessionState) {
        let local_entries = local::preserve(self);
        self.file_preview = None;
        self.live_tools.clear();
        self.entries.clear();
        self.indices.clear();
        self.hidden.clear();
        self.dismissed.clear();
        self.next_rev += 1;
        self.live_tail_open = false;
        self.last_event_id = state.event_id;
        self.child_statuses = state
            .child_sessions
            .iter()
            .map(|child| (child.id.clone(), child.status))
            .collect();
        self.history_before_cursor = HistoryCursor::of(state);
        if let Some(history) = &state.history {
            for entry in history {
                self.insert(entry.clone(), true);
            }
        }
        self.settle_rebuilt_compactions(state);
        local::restore(self, local_entries);
    }

    /// A resync replaces the history page, including effects that are still running.
    pub(crate) fn restore_running_tools(&mut self) {
        if self.active_turn.is_none() {
            return;
        }
        for index in 0..self.entries.len() {
            let entry = &mut self.entries[index];
            if entry.raw["turnId"].as_str() == self.active_turn.as_deref()
                && matches!(&entry.typed, HistoryEntry::Effect(effect) if effect.is_running())
            {
                entry.historical = false;
                self.on_tool_change(index, false);
            }
        }
    }

    /// A live same-session snapshot (ADR 0009): retain the contiguous prefix
    /// already loaded before the snapshot's history page instead of discarding
    /// it, so a bounded page never drops older rows a pending continuation still
    /// needs.
    pub fn load_live_snapshot(&mut self, state: &crate::server::PublicSessionState) {
        self.last_event_id = state.event_id;
        self.child_statuses = state
            .child_sessions
            .iter()
            .map(|child| (child.id.clone(), child.status))
            .collect();
        self.next_rev += 1;
        let Some(current) = &state.history else {
            self.settle_rebuilt_compactions(state);
            return;
        };
        let local_entries = local::preserve(self);
        let previous = self
            .entries
            .drain(..)
            .filter(|entry| !entry.local)
            .map(|entry| entry.raw)
            .collect();
        let history = merge_snapshot_suffix(previous, current).unwrap_or_else(|| {
            self.history_before_cursor = HistoryCursor::of(state);
            current.clone()
        });
        self.indices.clear();
        self.hidden.clear();
        for entry in history {
            let active = self.active_turn.is_some()
                && entry["turnId"].as_str() == self.active_turn.as_deref();
            self.insert(entry, !active);
        }
        self.live_tools.retain(|id, _| {
            self.indices
                .get(id)
                .is_some_and(|&i| !self.entries[i].historical)
        });
        if self
            .file_preview
            .as_ref()
            .is_some_and(|(id, _)| !self.contains(id))
        {
            self.file_preview = None;
        }
        for index in 0..self.entries.len() {
            let stored = &self.entries[index];
            if !stored.historical
                && matches!(&stored.typed, HistoryEntry::Effect(effect)
                if effect.is_running() || self.live_tools.get(&stored.id).is_some_and(|tool| !tool.finished()))
            {
                self.on_tool_change(index, false);
            }
        }
        self.settle_rebuilt_compactions(state);
        local::restore_positions(self, local_entries);
    }

    /// `history/entryAdded`: finalize the open group when the entry cannot
    /// join it, and reopen one when it can.
    pub fn add(&mut self, params: &Value) {
        if let Some(entry) = params.get("entry") {
            self.add_entry(entry);
        }
        self.bump_event(params);
    }

    pub(crate) fn add_entry(&mut self, entry: &Value) {
        self.live_tail_open = self.insert(entry.clone(), false);
        if let Some(index) = entry["id"].as_str().and_then(|id| self.indices.get(id)) {
            self.on_tool_change(*index, true);
        }
    }

    /// `history/entryUpdated` — apply the JSON-Patch ops to the stored entry.
    pub fn update(&mut self, params: &Value) {
        let Some(id) = params.get("entryId").and_then(Value::as_str) else {
            return;
        };
        let Some(&index) = self.indices.get(id) else {
            return;
        };
        let stored = &mut self.entries[index];
        let running =
            matches!(&stored.typed, HistoryEntry::Effect(effect) if !effect.is_terminal());
        if let Some(ops) = params.get("patch").and_then(Value::as_array) {
            apply_json_patch(&mut stored.raw, ops);
            // The stream line shows the patch's own append, and a patch without one
            // leaves the previous delta in place.
            let delta = appended_text(ops, "/state/outputText");
            if !delta.is_empty() {
                stored.stream_delta = Some(delta);
            }
        }
        stored.typed = HistoryEntry::from_value(&stored.raw);
        self.next_rev += 1;
        stored.rev = self.next_rev;
        if running {
            self.on_tool_change(index, false);
        }
        self.bump_event(params);
    }

    /// Replace an existing server entry by id in place, preserving live tool
    /// timers and computing the `/state/outputText` stream delta when it grows.
    pub fn replace_entry(&mut self, raw: &Value) {
        let Some(id) = raw.get("id").and_then(Value::as_str) else {
            return;
        };
        let Some(&index) = self.indices.get(id) else {
            return;
        };
        let stored = &mut self.entries[index];
        let was_running =
            matches!(&stored.typed, HistoryEntry::Effect(effect) if !effect.is_terminal());
        let old_output = stored
            .raw
            .pointer("/state/outputText")
            .and_then(Value::as_str)
            .unwrap_or("");
        let new_output = raw
            .pointer("/state/outputText")
            .and_then(Value::as_str)
            .unwrap_or("");
        if let Some(delta) = new_output.strip_prefix(old_output)
            && !delta.is_empty()
        {
            stored.stream_delta = Some(delta.to_owned());
        } else if new_output.is_empty() {
            stored.stream_delta = None;
        }
        stored.raw = raw.clone();
        stored.typed = HistoryEntry::from_value(&stored.raw);
        stored.historical = false;
        self.next_rev += 1;
        stored.rev = self.next_rev;
        if was_running {
            self.on_tool_change(index, false);
        }
    }

    fn on_tool_change(&mut self, index: usize, added: bool) {
        let stored = &self.entries[index];
        let HistoryEntry::Effect(effect) = &stored.typed else {
            return;
        };
        if stored.local
            || stored.historical
            || self.active_turn.is_none()
            || stored.raw["turnId"].as_str() != self.active_turn.as_deref()
        {
            return;
        }
        if groups_with_tools(&stored.typed) && commands::tracked(effect.kind()) {
            commands::update(&mut self.live_tools, &stored.id, effect, added, stored.rev);
        }
        if added {
            self.file_preview = None;
        }
        if matches!(effect.kind(), Some("file_edit" | "file_write"))
            && effect.status() == Some("completed")
            && effect.success()
            && effect.has_body()
        {
            let until =
                crate::clock::now() + std::time::Duration::from_millis(FILE_PREVIEW_DURATION_MS);
            self.file_preview = Some((stored.id.clone(), until));
        }
    }

    pub(crate) fn preview_deadline(&self) -> Option<crate::clock::UiInstant> {
        self.tool_deadline()
            .into_iter()
            .chain(self.file_preview.as_ref().map(|(_, until)| *until))
            .min()
    }

    pub(crate) fn refresh_previews(&mut self) {
        let now = crate::clock::now();
        if self.tool_deadline().is_some_and(|at| at <= now) {
            self.refresh_tools();
        }
        if self.file_preview.as_ref().is_some_and(|(_, at)| *at <= now) {
            self.file_preview = None;
            self.next_rev += 1;
        }
    }

    fn attach_result(&mut self, at: usize, id: &str, notification: subagent::Notification) -> bool {
        let floor = self.entries[..at]
            .iter()
            .rposition(|entry| subagent::ended_early_for(&entry.typed, &notification))
            .map_or(0, |index| index + 1);
        let previous = [
            subagent::EffectMatch::ChildSession,
            subagent::EffectMatch::AgentName,
        ]
        .into_iter()
        .find_map(|wanted| {
            self.entries[floor..at].iter().rposition(|entry| {
                entry.attached_output.is_none()
                    && entry.early_result.is_none()
                    && subagent::effect_match(&entry.raw, &entry.typed, &notification)
                        == Some(wanted)
            })
        })
        .map(|index| floor + index);
        let Some(previous) = previous else {
            return false;
        };
        self.next_rev += 1;
        self.entries[previous].rev = self.next_rev;
        self.entries[previous].early_result = notification.early;
        if notification.early.is_some() {
            return false;
        }
        self.entries[previous].attached_output = Some(notification.output);
        self.hidden.insert(id.to_owned());
        true
    }

    /// Insert one entry, returning whether it can join a tool group.
    fn insert(&mut self, mut raw: Value, historical: bool) -> bool {
        let Some(id) = entry_id(&raw) else {
            return false;
        };
        if let Some(&index) = self.indices.get(&id) {
            let existing = &self.entries[index];
            if existing.local {
                local::preserve_file_image_links(&existing.raw, &mut raw);
            }
        }
        self.next_rev += 1;
        let server_projection = HistoryEntry::from_value(&raw);
        let display = local::user_projection_for_echo(self, &id, &raw, &server_projection);
        let (typed, follows_user, followed_by_user) = display.unwrap_or_else(|| {
            (
                server_projection,
                raw["followsUser"] == true,
                raw["followedByUser"] == true,
            )
        });
        if let HistoryEntry::Message(message) = &typed
            && message.role == "user"
        {
            let shown = crate::image_placeholders::highest_number(&message.text("\n"));
            self.highest_image_label = self.highest_image_label.max(shown);
        }
        let mut groups = groups_with_tools(&typed);
        let (attached_output, early_result, fired_loop) = self
            .indices
            .get(&id)
            .map(|&index| {
                let existing = &self.entries[index];
                (
                    existing.attached_output.clone(),
                    existing.early_result,
                    existing.fired_loop.clone(),
                )
            })
            .unwrap_or_default();
        let fired_loop = scheduled_loop::from_display(&raw).or(fired_loop);
        let stored = StoredEntry {
            id: id.clone(),
            typed,
            local: raw["local"] == true,
            pending: raw["pending"] == true,
            follows_user,
            followed_by_user,
            historical: historical || raw["historical"] == true,
            pinned_bottom: raw["pinnedBottom"] == true,
            stream_delta: None,
            attached_output,
            early_result,
            fired_loop,
            raw,
            rev: self.next_rev,
        };
        if let Some(&index) = self.indices.get(&id) {
            self.entries[index] = stored;
            return groups;
        }
        // The queued run is pinned to the bottom, so content arriving for the
        // running turn slots in above it; a bottom-pinned banner stays below even
        // the queue. A tool and its pre-tool hook notices slot in next to each other,
        // and a prompt's pre-agent hook notices above its local echo.
        let at = hook_anchor::above_its_tool(&stored.typed, &self.entries)
            .or_else(|| hook_anchor::below_its_hook_lines(&stored.typed, &self.entries))
            .or_else(|| hook_anchor::above_its_prompt_echo(&stored.typed, &self.entries))
            .unwrap_or_else(|| match (stored.pinned_bottom, stored.pending) {
                (true, _) => self.entries.len(),
                (false, true) => self.first_pinned(),
                (false, false) => self.first_pending().min(self.first_pinned()),
            });
        // A goal notice tied to a turn sits with that turn's output.
        let at = goal_notice::anchor(&self.entries[..at], &stored.typed, &stored.raw).unwrap_or(at);
        if let Some(notification) = subagent::notification(&stored.typed) {
            groups |= self.attach_result(at, &id, notification);
        }
        if let Some(fired) = scheduled_loop::fired(&stored.typed)
            && let Some(user) = scheduled_loop::prompt_index(&self.entries[..at], &stored.raw)
        {
            self.next_rev += 1;
            self.entries[user].rev = self.next_rev;
            self.entries[user].fired_loop = Some(fired);
        }
        self.entries.insert(at, stored);
        self.indices.insert(id, at);
        self.reindex(at + 1);
        groups
    }

    fn first_pending(&self) -> usize {
        self.entries
            .iter()
            .position(|entry| entry.pending)
            .unwrap_or(self.entries.len())
    }

    fn first_pinned(&self) -> usize {
        self.entries
            .iter()
            .position(|entry| entry.pinned_bottom)
            .unwrap_or(self.entries.len())
    }

    /// Whether the server-owned history is non-empty (the what's-new body adds
    /// a top margin only when it is).
    pub fn has_server_entries(&self) -> bool {
        self.entries.iter().any(|entry| !entry.local)
    }

    /// Renumber the entries from `at`: they moved, so their cached heights, which
    /// are keyed by position and revision, must not be reused.
    fn reindex(&mut self, at: usize) {
        for position in at..self.entries.len() {
            self.next_rev += 1;
            let stored = &mut self.entries[position];
            stored.rev = self.next_rev;
            let id = stored.id.clone();
            self.indices.insert(id, position);
        }
    }

    /// Rewrite a client-owned entry in place and re-derive its typed projection.
    pub fn patch_local(&mut self, id: &str, edit: impl FnOnce(&mut Value)) {
        let Some(&index) = self.indices.get(id) else {
            return;
        };
        let mut raw = std::mem::take(&mut self.entries[index].raw);
        edit(&mut raw);
        self.insert(raw, false);
    }

    /// Drop an entry, renumbering the indices and revisions that shift with it.
    pub fn remove(&mut self, id: &str) {
        self.live_tools.remove(id);
        let Some(index) = self.indices.remove(id) else {
            return;
        };
        self.entries.remove(index);
        self.reindex(index);
        self.next_rev += 1;
    }

    /// Hide a row for good: a client row is dropped, a server row stays stored but hidden.
    pub fn dismiss(&mut self, id: &str) {
        let Some(&index) = self.indices.get(id) else {
            return;
        };
        if self.entries[index].local {
            self.remove(id);
            return;
        }
        self.dismissed.insert(id.to_owned());
        self.next_rev += 1;
    }

    /// Whether any row belongs to `turn_id`.
    pub fn has_turn(&self, turn_id: &str) -> bool {
        self.entries
            .iter()
            .any(|stored| stored.raw["turnId"].as_str() == Some(turn_id))
    }

    /// The `turn_id` rows the server settled as output the model never kept.
    pub fn discarded_ids(&self, turn_id: &str) -> Vec<String> {
        self.entries
            .iter()
            .filter(|stored| {
                stored.raw["turnId"].as_str() == Some(turn_id)
                    && stored.raw.pointer("/outcome/type").and_then(Value::as_str)
                        == Some("discarded")
            })
            .map(|stored| stored.id.clone())
            .collect()
    }

    /// The raw `content` array of an entry.
    pub fn entry_content(&self, id: &str) -> Option<Value> {
        let index = *self.indices.get(id)?;
        Some(self.entries[index].raw.get("content")?.clone())
    }

    /// The raw stored entry, for handlers reading post-patch settled state.
    pub fn entry_raw(&self, id: &str) -> Option<&Value> {
        let index = *self.indices.get(id)?;
        Some(&self.entries[index].raw)
    }

    fn bump_event(&mut self, params: &Value) {
        if let Some(id) = params["eventId"].as_u64() {
            self.last_event_id = id;
        }
    }

    /// Shown entries in order, minus hidden hook notices and hidden reasoning.
    pub fn lines_from(&self, start: usize) -> impl Iterator<Item = TranscriptEntry<'_>> + '_ {
        (start..self.entries.len())
            .filter(|&index| !self.is_hidden(index))
            .filter_map(self.ordered_reader())
    }

    fn is_hidden(&self, index: usize) -> bool {
        let stored = &self.entries[index];
        if is_hidden_hook_notice(&stored.typed, &self.entries[..index])
            || self.hangs_under_prompt(index)
        {
            return true;
        }
        if self.hidden.contains(&stored.id)
            || self.dismissed.contains(&stored.id)
            || scheduled_loop::is_fired(&stored.typed)
            || goal_notice::is_told_by_notice(&self.entries, index)
        {
            return true;
        }
        // A running wait paints nothing: the waiting status line says it.
        if self.is_live_wait(stored) {
            return true;
        }
        !self.show_reasoning && matches!(stored.typed, HistoryEntry::Reasoning(_))
    }

    fn borrow<'a>(
        &'a self,
        index: usize,
        stored: &'a StoredEntry,
        span: &mut Option<GroupSpan<'a>>,
    ) -> TranscriptEntry<'a> {
        let group = self.group_at(index, stored, span);
        TranscriptEntry {
            index,
            id: &stored.id,
            rev: stored.rev,
            local: stored.local,
            group,
            failed: matches!(&stored.typed, HistoryEntry::Effect(effect) if effect.outcome() == EffectOutcome::Failed),
            live: span
                .as_ref()
                .and_then(|span| span.previews.get(&index))
                .copied(),
            file_preview: self
                .file_preview
                .as_ref()
                .is_some_and(|(id, _)| id == &stored.id)
                || (!stored.local
                    && !stored.historical
                    && matches!(&stored.typed,
                    HistoryEntry::Effect(effect) if grouping::is_file(effect)
                        && (effect.status() == Some("failed")
                            || (effect.status() == Some("completed") && !effect.success())))),
            pending: stored.pending,
            follows_user: stored.follows_user,
            follows_tool: Self::joins_tool_group(stored) && self.previous_is_tool(index),
            followed_by_user: stored.followed_by_user,
            steer: crate::server::is_steer(&stored.raw),
            queue_header: stored.pending && !self.previous_is_pending(index),
            stream_delta: stored.stream_delta.as_deref(),
            attached_output: stored.attached_output.as_deref(),
            spawn_label: self
                .spawn_state(stored)
                .filter(|state| *state != "completed"),
            fired_loop: stored.fired_loop.as_ref(),
            hook_lines: self.prompt_hook_lines(index),
            entry: &stored.typed,
        }
    }

    /// One queue header sits above the whole queued run, so only its first
    /// prompt carries the header.
    fn previous_is_pending(&self, index: usize) -> bool {
        self.entries[..index]
            .iter()
            .enumerate()
            .rev()
            .find(|(position, _)| !self.is_hidden(*position))
            .is_some_and(|(_, previous)| previous.pending)
    }

    fn joins_tool_group(stored: &StoredEntry) -> bool {
        (!stored.local || stored.historical) && groups_with_tools(&stored.typed)
    }

    fn previous_is_tool(&self, index: usize) -> bool {
        (0..index)
            .rev()
            .find(|&i| {
                let stored = &self.entries[i];
                !self.is_hidden(i) && !grouping::renders_nothing(&stored.typed, stored.local)
            })
            .is_some_and(|i| Self::joins_tool_group(&self.entries[i]))
    }

    /// Hidden and widget-less rows stay in `entries` but must not open a new
    /// tool group: consecutive call blocks with nothing painted between them
    /// fold into one (AGERE-4587).
    fn splits_tool_group(&self, index: usize) -> bool {
        let stored = &self.entries[index];
        !self.is_hidden(index)
            && !Self::joins_tool_group(stored)
            && !grouping::renders_nothing(&stored.typed, stored.local)
    }

    /// The visible part of the consecutive effect/reasoning group, or `None` for a single member.
    /// `span` carries the group's shared facts from one member to the next.
    fn group_at<'a>(
        &'a self,
        index: usize,
        stored: &'a StoredEntry,
        span: &mut Option<GroupSpan<'a>>,
    ) -> Option<Group<'a>> {
        if !Self::joins_tool_group(stored) {
            return None;
        }
        if span.as_ref().is_none_or(|span| index >= span.end) {
            *span = Some(self.group_span(index));
        }
        let span = span.as_ref()?;
        if span.visible.len() < 2 {
            return None;
        }
        let (first_index, first_entry) = span.visible.first()?;
        let first = index == *first_index;
        let finalized = stored.local || stored.historical || !span.open;
        let mut spawns = subagent::Spawns::default();
        let counts = if first {
            let effects = span
                .visible
                .iter()
                .filter_map(|(_, entry)| match &entry.typed {
                    HistoryEntry::Effect(effect) => {
                        if let Some(state) = self.spawn_state(entry) {
                            spawns.add(state);
                            None
                        } else {
                            Some(effect.as_ref())
                        }
                    }
                    _ => None,
                });
            grouping::count_kinds(effects, !finalized)
        } else {
            grouping::GroupCounts::default()
        };
        Some(Group {
            key: format!(
                "{}{}",
                grouping::KEY_PREFIX,
                span.anchor.unwrap_or(&first_entry.id)
            ),
            first,
            last: index == span.visible.last()?.0,
            last_failed: span.last_failed == Some(index),
            finalized,
            agents: spawns.summary(),
            kinds: counts.settled,
            running: counts.running,
            tracked_calls: counts.tracked_calls,
            reasoning: span.reasoning,
            thinking: !finalized && span.thinking,
            hooks: span.hooks,
            failed: counts.failed,
            missing: counts.missing,
            cancelled: counts.cancelled,
            skipped: counts.skipped,
            cancelled_target: counts.cancelled_target,
            skipped_target: counts.skipped_target,
            edited_target: counts.edited_target,
            elapsed_ms: span
                .elapsed_ms
                .filter(|&ms| first && finalized && ms >= 1_000),
        })
    }

    fn group_span(&self, index: usize) -> GroupSpan<'_> {
        let visible_at = |i: usize| {
            let stored = &self.entries[i];
            !self.is_hidden(i) && !grouping::renders_nothing(&stored.typed, stored.local)
        };
        // Neutral rows join the next activity, or the previous one at the end of a run.
        let mut activity = None;
        let mut pending = None;
        let mut end = self.entries.len();
        for i in (index..end).filter(|&i| visible_at(i)) {
            let stored = &self.entries[i];
            if !Self::joins_tool_group(stored) {
                end = i;
                break;
            }
            if let Some(next) = grouping::activity(&stored.typed) {
                if activity.is_some_and(|kind| kind != next) {
                    end = pending.unwrap_or(i);
                    break;
                }
                activity = Some(next);
                pending = None;
            } else if activity.is_some() {
                pending.get_or_insert(i);
            }
        }
        let mut start = index;
        for i in (0..index).rev().filter(|&i| visible_at(i)) {
            let stored = &self.entries[i];
            if !Self::joins_tool_group(stored) {
                break;
            }
            if let Some(previous) = grouping::activity(&stored.typed) {
                if activity.is_some_and(|kind| kind != previous) {
                    break;
                }
                activity = Some(previous);
            }
            start = i;
        }
        let visible = (start..end)
            .filter(|&i| visible_at(i))
            .map(|i| (i, &self.entries[i]))
            .collect::<Vec<_>>();
        // A group whose only calls still running are hidden waits reads as done:
        // the waiting status line says the rest.
        let mut live = self.entries[start..end]
            .iter()
            .filter(|stored| {
                matches!(&stored.typed, HistoryEntry::Effect(effect)
                    if !stored.local && effect.is_running())
            })
            .peekable();
        let running = live.peek().is_some();
        // A steer or a reply can split a group off the tail while its call still runs.
        let (mut only_waits, mut in_flight) = (running, false);
        for stored in live {
            let wait = self.is_live_wait(stored);
            only_waits &= wait;
            in_flight |= !wait
                && self.active_turn.is_some()
                && stored.raw["turnId"].as_str() == self.active_turn.as_deref();
        }
        let tail = end == self.entries.len() && self.live_tail_open;
        GroupSpan {
            end,
            // Showing reasoning can move the header without changing the group's identity.
            anchor: visible.iter().find(|(_, e)| !matches!(e.typed, HistoryEntry::Reasoning(_))).map(|(_, e)| e.id.as_str()),
            previews: self.live_previews(&visible),
            last_failed: visible.iter().rev().find_map(|&(at, entry)| {
                matches!(&entry.typed, HistoryEntry::Effect(effect) if effect.outcome() == EffectOutcome::Failed)
                    .then_some(at)
            }),
            open: !only_waits && (tail || in_flight),
            reasoning: visible
                .iter()
                .any(|(_, entry)| matches!(entry.typed, HistoryEntry::Reasoning(_))),
            thinking: visible.iter().any(|(_, entry)| {
                matches!(entry.typed, HistoryEntry::Reasoning(_)) && entry.typed.in_progress()
            }),
            hooks: visible
                .iter()
                .filter(|(_, entry)| matches!(entry.typed, HistoryEntry::Notice(_)))
                .count(),
            // A call still running, a hidden wait included, has not set the group's end yet.
            elapsed_ms: (!running)
                .then(|| grouping::span_ms(visible.iter().map(|(_, entry)| *entry)))
                .flatten(),
            visible,
        }
    }

    /// Borrow renderable entries in order without rebuilding their typed values.
    pub fn lines(&self) -> impl Iterator<Item = TranscriptEntry<'_>> + '_ {
        self.lines_from(0)
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Prepare 25 older entries, keeping a tool group together at the boundary.
    pub fn history_batch_start(&self, end: usize) -> usize {
        let mut start = end.min(self.entries.len()).saturating_sub(25);
        while start > 0 && !self.splits_tool_group(start) && !self.splits_tool_group(start - 1) {
            start -= 1;
        }
        start
    }

    /// Monotonic content revision used to invalidate ordered render layouts.
    pub fn revision(&self) -> u64 {
        self.next_rev
    }

    /// The main transcript: a running `wait` hides behind the waiting status line.
    pub fn main() -> Self {
        Self {
            hides_live_waits: true,
            ..Self::default()
        }
    }

    pub fn set_show_reasoning(&mut self, show: bool) {
        if self.show_reasoning != show {
            self.show_reasoning = show;
            self.next_rev += 1;
        }
    }

    /// The group the entry `id` belongs to, if any.
    pub fn group_of(&self, id: &str) -> Option<Group<'_>> {
        self.entry_by_id(id)?.group
    }

    /// Borrow the entry `id`, wherever inserts moved it.
    pub fn entry_by_id(&self, id: &str) -> Option<TranscriptEntry<'_>> {
        self.entry(*self.indices.get(id)?)
    }

    /// Reuse group membership when walking a layout in increasing index order.
    pub(crate) fn ordered_reader<'a>(&'a self) -> impl FnMut(usize) -> Option<TranscriptEntry<'a>> {
        let mut span = None;
        move |index| {
            let stored = self.entries.get(index)?;
            Some(self.borrow(index, stored, &mut span))
        }
    }

    /// Borrow one entry by its stable position in the append-only transcript.
    pub fn entry(&self, index: usize) -> Option<TranscriptEntry<'_>> {
        let stored = self.entries.get(index)?;
        Some(self.borrow(index, stored, &mut None))
    }

    /// Whether any entry would render (cheaper than building `lines`). A
    /// bottom-pinned banner does not count: the loading area keeps its
    /// fresh-session height while the messages area itself is empty, and the
    /// what's-new banner mounts outside it.
    pub fn is_empty(&self) -> bool {
        !self
            .entries
            .iter()
            .enumerate()
            .any(|(index, stored)| !stored.pinned_bottom && !self.is_hidden(index))
    }

    /// Whether an entry with this id is currently in the transcript.
    pub fn contains(&self, id: &str) -> bool {
        self.indices.contains_key(id)
    }

    /// Whether the entry `id` is a prompt shown under the `» Queued` header.
    pub fn is_pending(&self, id: &str) -> bool {
        self.indices
            .get(id)
            .is_some_and(|&index| self.entries[index].pending)
    }

    /// Whether the entry `id` toggles on click: a tool row, reasoning trace, loop prompt or `Worked for` group.
    pub fn is_expandable(&self, id: &str) -> bool {
        if let Some(prompt) = id.strip_prefix(turn_details::KEY_PREFIX) {
            return self.contains(prompt);
        }
        if let Some(entry_id) = id.strip_prefix(BODY_PREFIX) {
            return self
                .indices
                .get(entry_id)
                .and_then(|&index| self.entries.get(index))
                .is_some_and(|stored| matches!(&stored.typed, HistoryEntry::Effect(effect) if effect.is_agent_shell()));
        }
        if let Some(entry_id) = [grouping::KEY_PREFIX, grouping::FAILURES_PREFIX]
            .into_iter()
            .find_map(|prefix| id.strip_prefix(prefix))
        {
            return self
                .indices
                .get(entry_id)
                .and_then(|&index| self.entries.get(index))
                .is_some_and(|stored| groups_with_tools(&stored.typed));
        }
        match self
            .indices
            .get(id)
            .and_then(|&index| self.entries.get(index))
        {
            // An effect whose section has nothing to unfold gives a click nothing to reveal.
            Some(stored) => match &stored.typed {
                HistoryEntry::Effect(effect) => {
                    (effect.kind() == Some("shell") && self.live_tools.contains_key(id))
                        || effect.has_body()
                        || stored
                            .attached_output
                            .as_deref()
                            .is_some_and(|output| !output.is_empty())
                }
                HistoryEntry::Reasoning(_) => true,
                HistoryEntry::Checkpoint(checkpoint) => checkpoint.kind == grouping::SUMMARY,
                HistoryEntry::Message(_) => stored.fired_loop.is_some(),
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether `id` names a reasoning entry: reasoning rows mount with the bulk
    /// fold state, both live and on history rebuilds.
    pub fn is_reasoning(&self, id: &str) -> bool {
        self.indices
            .get(id)
            .and_then(|&index| self.entries.get(index))
            .is_some_and(|stored| matches!(stored.typed, HistoryEntry::Reasoning(_)))
    }

    /// Whether the entry `id` defaults open: a question or a `!` command, see [`TranscriptEntry::is_open`].
    pub fn opens_unfolded(&self, id: &str) -> bool {
        self.indices
            .get(id)
            .and_then(|&index| self.entries.get(index))
            .is_some_and(|stored| grouping::opens_unfolded(&stored.typed))
    }

    /// Ctrl+O closes the current previews without changing defaults for later edits.
    pub(crate) fn close_file_previews(&self, expanded: &mut HashSet<String>) {
        for entry in self.lines().filter(|entry| entry.file_preview) {
            expanded.insert(entry.preview_fold_key());
        }
    }

    pub(crate) fn set_tools_open(&self, expanded: &mut HashSet<String>, open: bool) {
        expanded.retain(|id| is_paste_key(id) || self.opens_unfolded(id));
        if open {
            self.expand_all(expanded);
        } else {
            self.close_file_previews(expanded);
        }
    }

    pub(crate) fn expand_all(&self, expanded: &mut HashSet<String>) {
        self.reconcile_group_folds(expanded);
        for stored in &self.entries {
            self.expand_stored(stored, expanded);
        }
    }

    pub(crate) fn expand_entry(&self, id: &str, expanded: &mut HashSet<String>) {
        if let Some(&index) = self.indices.get(id) {
            if index > 0
                && matches!(self.entries[index - 1].typed, HistoryEntry::Reasoning(_))
                && matches!(self.entries[index].typed, HistoryEntry::Effect(_))
            {
                self.reconcile_group_folds(expanded);
            }
            self.expand_stored(&self.entries[index], expanded);
            if let Some(prompt) = self.loop_prompt_of(id)
                && prompt != id
            {
                Self::open_default(expanded, prompt.to_owned());
            }
        }
    }

    /// Seed the possible future group on its first member, before a second one arrives.
    fn expand_stored(&self, stored: &StoredEntry, expanded: &mut HashSet<String>) {
        let id = stored.id.as_str();
        if Self::joins_tool_group(stored) {
            Self::open_default(expanded, format!("{}{id}", grouping::KEY_PREFIX));
        }
        if grouping::opens_unfolded(&stored.typed) {
            return;
        }
        if let HistoryEntry::Effect(effect) = &stored.typed {
            if effect.is_agent_shell() {
                Self::open_default(expanded, format!("{BODY_PREFIX}{id}"));
            }
            if effect.is_running() || effect.is_subagent() {
                Self::open_default(expanded, id.to_owned());
                return;
            }
        }
        if self.is_expandable(id) {
            Self::open_default(expanded, id.to_owned());
        }
    }

    /// Every toggle key Ctrl+O unfolds: each folded group plus each entry a click can
    /// fold, except questions and `!` commands. The id set does not depend on the group's running state.
    pub fn expandable_ids(&self) -> Vec<String> {
        let mut ids = Vec::new();
        for value in self.lines() {
            if let Some(group) = value.group.as_ref().filter(|group| group.first) {
                ids.push(group.key.clone());
            }
            if self.is_expandable(value.id) && !grouping::opens_unfolded(value.entry) {
                ids.push(value.id.to_owned());
            }
        }
        ids
    }

    /// Whether `id` names an assistant message entry, so a text append patch
    /// can feed the narrator's turn summary.
    pub fn is_assistant_message(&self, id: &str) -> bool {
        self.indices
            .get(id)
            .and_then(|&index| self.entries.get(index))
            .is_some_and(
                |stored| matches!(&stored.typed, HistoryEntry::Message(m) if m.role == "assistant"),
            )
    }

    /// `(loadingStatus, terminal)` for the effect `id`: prefers non-empty `statusText`, else falls back by kind.
    pub fn effect_loading_status(&self, id: &str) -> Option<(String, bool)> {
        let stored = self
            .indices
            .get(id)
            .and_then(|&index| self.entries.get(index))?;
        let HistoryEntry::Effect(effect) = &stored.typed else {
            return None;
        };
        let status = effect
            .loading_status()
            .unwrap_or_else(|| effect.status_text().to_owned());
        Some((status, !effect.is_running()))
    }

    /// Whether the stored entry `id` is a reasoning row still in progress.
    pub fn is_live_reasoning(&self, id: &str) -> bool {
        self.indices
            .get(id)
            .and_then(|&index| self.entries.get(index))
            .is_some_and(|stored| {
                matches!(&stored.typed, HistoryEntry::Reasoning(_)) && stored.typed.in_progress()
            })
    }

    /// The loading label for `turn_id`: parallel foreground tool count, single running tool, live reasoning, then wait.
    pub fn live_loading_status(&self, turn_id: &str) -> Option<String> {
        self.live_activity(turn_id).0
    }

    /// The oldest unfinished call bounds how far a child history refresh must reach.
    pub(crate) fn live_activity(&self, turn_id: &str) -> (Option<String>, Option<&str>, usize) {
        let mut oldest = None;
        let mut foreground_count = 0usize;
        let mut first_foreground = None;
        let mut wait_status = None;
        let mut live_reasoning = false;
        for stored in self.turn_entries(turn_id) {
            match &stored.typed {
                HistoryEntry::Effect(effect) if effect.is_running() => {
                    oldest = Some(stored.id.as_str());
                    if effect.is_model_wait() {
                        if wait_status.is_none() {
                            wait_status = effect.loading_status();
                        }
                    } else {
                        foreground_count += 1;
                        if first_foreground.is_none() {
                            first_foreground = effect.loading_status();
                        }
                    }
                }
                HistoryEntry::Reasoning(_) if stored.typed.in_progress() => {
                    live_reasoning = true;
                }
                _ => {}
            }
        }
        let label = if foreground_count > 1 {
            Some(format!("Running {foreground_count} tools"))
        } else if let Some(label) = first_foreground {
            Some(label)
        } else if live_reasoning {
            Some(crate::ui::loading::THINKING_LOADING_STATUS.to_owned())
        } else {
            wait_status
        };
        (label, oldest, foreground_count)
    }

    /// The `statusText` of the latest call of `turn_id` still running, which the loading line
    /// shows whenever no newer call claims it. A call an earlier turn left unsettled never counts.
    pub fn live_status_text<'a>(&'a self, turn_id: &str) -> Option<&'a str> {
        self.turn_entries(turn_id)
            .find_map(|stored| match &stored.typed {
                HistoryEntry::Effect(effect) if effect.is_running() => {
                    Some(effect.status_text()).filter(|text| !text.trim().is_empty())
                }
                _ => None,
            })
    }

    /// Whether `turn_id` produced a non-empty assistant reply.
    pub fn turn_has_answer(&self, turn_id: &str) -> bool {
        self.turn_entries(turn_id)
            .any(|stored| match &stored.typed {
                HistoryEntry::Message(msg) => {
                    msg.role == "assistant" && !msg.text("").trim().is_empty()
                }
                _ => false,
            })
    }

    /// Whether the agent did anything in `turn_id`. Messages count only from
    /// the assistant and notices never do; any other entry, an unknown kind
    /// included, counts as the agent's.
    pub fn turn_has_agent_activity(&self, turn_id: &str) -> bool {
        self.turn_entries(turn_id)
            .any(|stored| match &stored.typed {
                HistoryEntry::Message(msg) => msg.role == "assistant",
                HistoryEntry::Notice(_) => false,
                _ => true,
            })
    }

    /// The server entries of `turn_id`, newest first. The walk stops at the
    /// first entry of another turn, so its cost follows the turn, not the
    /// session: the loader asks on every frame.
    fn turn_entries<'a>(&'a self, turn_id: &str) -> impl Iterator<Item = &'a StoredEntry> {
        self.entries
            .iter()
            .rev()
            .filter(|stored| !stored.local)
            .take_while(move |stored| {
                stored.raw["turnId"]
                    .as_str()
                    .is_none_or(|turn| turn == turn_id)
            })
            .filter(move |stored| stored.raw["turnId"].as_str() == Some(turn_id))
    }

    /// A standalone `wait` of the latest turn that has not settled. One an
    /// earlier turn left unsettled is not live: it paints like any other call.
    fn is_live_wait(&self, stored: &StoredEntry) -> bool {
        let HistoryEntry::Effect(effect) = &stored.typed else {
            return false;
        };
        self.hides_live_waits
            && !stored.local
            && effect.is_model_wait()
            && !effect.is_terminal()
            && stored.raw["turnId"].as_str() == self.latest_turn_id()
    }

    /// The turn of the latest server entry that belongs to a turn. Entries
    /// outside any turn, like hook notices recorded before hooks named their turn,
    /// carry a null `turnId`.
    fn latest_turn_id(&self) -> Option<&str> {
        self.entries
            .iter()
            .rev()
            .filter(|stored| !stored.local)
            .find_map(|stored| stored.raw["turnId"].as_str())
    }

    /// Whether the agent only runs a standalone `wait` for its background work:
    /// some call of `turn_id` still runs, and every one is such a wait. A call
    /// an earlier turn left unsettled never counts.
    pub fn only_model_waiting(&self, turn_id: &str) -> bool {
        let mut live = self
            .turn_entries(turn_id)
            .filter_map(|stored| match &stored.typed {
                HistoryEntry::Effect(effect) if effect.is_running() => Some(effect),
                _ => None,
            })
            .peekable();
        live.peek().is_some() && live.all(|effect| effect.is_model_wait())
    }
}

fn entry_id(entry: &Value) -> Option<String> {
    entry.get("id").and_then(Value::as_str).map(str::to_owned)
}

/// The snapshot's page must be a contiguous
/// suffix of the loaded history for the older prefix to be retained; any
/// mismatch replaces the page wholesale. `None` means "no prefix retained".
fn merge_snapshot_suffix(mut previous: Vec<Value>, current: &[Value]) -> Option<Vec<Value>> {
    if previous.is_empty() || current.is_empty() {
        return None;
    }
    let first = current.first()?.get("id")?.as_str()?;
    let overlap_start = previous
        .iter()
        .rposition(|entry| entry["id"].as_str() == Some(first))?;
    let overlap = &previous[overlap_start..];
    if overlap.len() > current.len() {
        return None;
    }
    if !overlap
        .iter()
        .zip(current)
        .all(|(old, new)| old["id"].is_string() && old["id"] == new["id"])
    {
        return None;
    }
    previous.truncate(overlap_start);
    previous.extend_from_slice(current);
    Some(previous)
}
