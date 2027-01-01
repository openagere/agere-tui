//! Which entries render, and the summary of each packed tool group.

use std::collections::HashSet;

use serde_json::Value;

use super::StoredEntry;
use crate::server::{CheckpointEntry, EffectEntry, EffectOutcome, HistoryEntry, NoticeDetail};

pub(crate) const KEY_PREFIX: &str = "tool-group:";
/// Key prefix of a group folded open on its failed calls alone.
pub const FAILURES_PREFIX: &str = "tool-group-failures:";

/// Calls per kind in first-seen order.
pub type KindCounts<'a> = Vec<(&'a str, usize)>;

/// Aggregated counts and display targets for one tool group.
#[derive(Default)]
pub(super) struct GroupCounts<'a> {
    pub running: KindCounts<'a>,
    pub tracked_calls: usize,
    pub settled: KindCounts<'a>,
    pub failed: usize,
    pub missing: usize,
    pub cancelled: usize,
    pub skipped: usize,
    pub cancelled_target: Option<String>,
    pub skipped_target: Option<String>,
    pub edited_target: Option<(bool, String)>,
}

pub struct Group<'a> {
    pub key: String,
    pub first: bool,
    pub last: bool,
    /// The last failed call of the group, which closes the rail of a failures-only fold.
    pub last_failed: bool,
    pub finalized: bool,
    /// Executed calls by kind, on the group's first entry.
    pub kinds: KindCounts<'a>,
    pub agents: Option<String>,
    /// Calls of a live group still running; empty except on the group's first entry.
    pub running: KindCounts<'a>,
    /// Running calls before file paths are deduplicated.
    pub tracked_calls: usize,
    pub reasoning: bool,
    /// A reasoning row of the live group is still streaming.
    pub thinking: bool,
    /// Hook lines in the group: the header counts them when it has nothing else.
    pub hooks: usize,
    pub failed: usize,
    pub missing: usize,
    pub cancelled: usize,
    pub skipped: usize,
    pub cancelled_target: Option<String>,
    pub skipped_target: Option<String>,
    /// Single successfully modified file `(is_write, display_path)` when no calls failed.
    pub edited_target: Option<(bool, String)>,
    /// How long the settled group took; `None` while a call has no result, off its first entry, under a second,
    /// or without a real end (no timestamps, or history rebuilt with each entry stamped once).
    pub elapsed_ms: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum GroupFold {
    Closed,
    All,
    Failures,
}

impl GroupFold {
    pub(crate) fn open(self) -> bool {
        self != Self::Closed
    }

    pub(crate) fn failures_only(self) -> bool {
        self == Self::Failures
    }
}

impl Group<'_> {
    /// The key folding this group open on its failed calls alone.
    pub fn failures_key(&self) -> String {
        self.key.replacen(KEY_PREFIX, FAILURES_PREFIX, 1)
    }

    pub(crate) fn matches_key(&self, key: &str) -> bool {
        key == self.key
            || key
                .strip_prefix(FAILURES_PREFIX)
                .is_some_and(|id| self.key.strip_prefix(KEY_PREFIX) == Some(id))
    }

    /// Running calls, then settled ones, then reasoning, then the settled duration: `Called 2 tools, thought · 12s`.
    pub fn label(&self) -> String {
        let label = self.summary();
        match self.elapsed_ms {
            Some(ms) => format!("{label} · {}", crate::utils::datetime::elapsed(ms)),
            None => label,
        }
    }

    pub(crate) fn shows_header(&self, fold: GroupFold) -> bool {
        self.first && (fold.open() || self.has_summary())
    }

    pub(crate) fn has_summary(&self) -> bool {
        self.agents.is_some()
            || !self.kinds.is_empty()
            || self.reasoning
            || self.hooks > 0
            || self.missing > 0
            || self.cancelled > 0
            || self.skipped > 0
            || self
                .running
                .iter()
                .any(|(kind, _)| !super::commands::tracked(Some(kind)))
    }

    pub fn completed_summary(&self) -> String {
        self.describe(&self.untracked_running(), Mode::Completed)
    }

    /// The counts without their nouns, for a header too narrow for `completed_summary`.
    pub fn terse_summary(&self) -> String {
        self.describe(&self.untracked_running(), Mode::Terse)
    }

    fn untracked_running(&self) -> KindCounts<'_> {
        self.running
            .iter()
            .copied()
            .filter(|(kind, _)| !super::commands::tracked(Some(kind)))
            .collect()
    }

    fn summary(&self) -> String {
        self.describe(&self.running, Mode::Label)
    }

    fn describe(&self, running: &KindCounts<'_>, mode: Mode) -> String {
        let compact = mode != Mode::Label;
        let terse = mode == Mode::Terse;
        let mut labels = segments(running, true, false, terse);
        let featured_edit = (compact && !terse && self.failed == 0)
            .then_some(self.edited_target.as_ref())
            .flatten();
        if let Some(agents) = &self.agents {
            labels.push(agents.clone());
        }
        if let Some((is_write, path)) = featured_edit {
            let verb = if *is_write { "wrote" } else { "edited" };
            labels.push(format!("{verb} {path}"));
            let rest: Vec<_> = self
                .kinds
                .iter()
                .copied()
                .filter(|(kind, _)| !matches!(*kind, "file_edit" | "file_write"))
                .collect();
            labels.extend(segments(&rest, false, compact, terse));
        } else {
            labels.extend(segments(&self.kinds, false, compact, terse));
        }
        if self.reasoning {
            labels.push(if self.thinking { "thinking" } else { "thought" }.to_owned());
        }
        // Model-call hooks can line up with no tool between them.
        if labels.is_empty() && self.hooks > 0 {
            let noun = if self.hooks == 1 { "hook" } else { "hooks" };
            let verb = if self.finalized { "ran" } else { "running" };
            labels.push(format!("{verb} {} {noun}", self.hooks));
        }
        if self.missing > 0 {
            labels.push(format!("{} no result", self.missing));
        }
        if labels.is_empty() && (self.cancelled > 0 || self.skipped > 0) {
            return outcome_only_label(
                self.cancelled,
                self.cancelled_target.as_deref().filter(|_| !terse),
                self.skipped,
                self.skipped_target.as_deref().filter(|_| !terse),
            );
        }
        if !compact && self.failed > 0 {
            labels.push(format!("{} failed", self.failed));
        }
        if self.cancelled > 0 {
            labels.push(format!("{} cancelled", self.cancelled));
        }
        if self.skipped > 0 {
            labels.push(format!("{} skipped", self.skipped));
        }
        let mut label = labels.join(", ");
        if let Some(first) = label.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        label
    }
}

/// Summary label for a group containing only cancelled and/or skipped calls.
fn outcome_only_label(
    cancelled: usize,
    cancelled_target: Option<&str>,
    skipped: usize,
    skipped_target: Option<&str>,
) -> String {
    match (cancelled, skipped) {
        (1, 0) => match cancelled_target {
            Some(target) => format!("Cancelled · {target}"),
            None => "Cancelled".to_owned(),
        },
        (n, 0) => format!("Cancelled {n}"),
        (0, 1) => match skipped_target {
            Some(target) => format!("Skipped · {target}"),
            None => "Skipped".to_owned(),
        },
        (0, n) => format!("Skipped {n}"),
        (c, s) => format!("{c} cancelled, {s} skipped"),
    }
}

/// How much of a group's summary a header spells out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// The expanded header: every count and tally.
    Label,
    /// The folded header: the featured edit, the tallies `bordered::summary` does not add itself.
    Completed,
    /// A folded header too narrow for the nouns: `Ran 8 · Read 2`.
    Terse,
}

/// Kinds sharing a verb merge into one segment: `ran 2 commands and 1 search`.
/// A wait reads as what the agent does, not as a counted call. The main view
/// hides a running one behind the waiting status line; a subagent's view
/// shows it, so it reads as still waiting there.
fn segments(kinds: &[(&str, usize)], running: bool, compact: bool, terse: bool) -> Vec<String> {
    // Each verb keeps its counted nouns and their total, which is all a terse header spells.
    let mut verbs: Vec<(String, Vec<String>, usize)> = Vec::new();
    for &(kind, count) in kinds {
        if let Some(phrase) = uncounted(kind, running) {
            verbs.push((phrase.to_owned(), Vec::new(), 0));
            continue;
        }
        let (verb, noun) = category_terms(kind, count, running);
        let prefix = if compact && kind == "shell" {
            "shell "
        } else {
            ""
        };
        let counted = format!("{count} {prefix}{noun}");
        match verbs.iter_mut().find(|(seen, _, _)| seen == verb) {
            Some((_, nouns, total)) => {
                nouns.push(counted);
                *total += count;
            }
            None => verbs.push((verb.to_owned(), vec![counted], count)),
        }
    }
    verbs
        .into_iter()
        .map(|(verb, nouns, total)| match nouns.is_empty() {
            true => verb,
            false if terse => format!("{verb} {total}"),
            false => format!("{verb} {}", join_and(&nouns)),
        })
        .collect()
}

/// The whole segment of a kind that reads without a count.
fn uncounted(kind: &str, running: bool) -> Option<&'static str> {
    (kind == "wait").then_some(match running {
        true => "waiting for background work",
        false => "waited for background work",
    })
}

/// The activity a tool call belongs to: calls of different activities fold into different groups.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Explore,
    Edit,
    Shell,
    Web,
    Subagent,
    Approval,
}

/// The activity of a call; `None` for a wait, a reasoning row, a hook or an uncategorized kind,
/// which fold with the calls after them.
pub fn activity(entry: &HistoryEntry) -> Option<Activity> {
    let HistoryEntry::Effect(effect) = entry else {
        return None;
    };
    if effect.is_model_wait() {
        return None;
    }
    if effect.is_permission_question() {
        return Some(Activity::Approval);
    }
    Some(match effect.kind() {
        Some("file_read" | "file_search") => Activity::Explore,
        Some("file_edit" | "file_write") => Activity::Edit,
        Some("shell") => Activity::Shell,
        Some("web_search" | "web_fetch") => Activity::Web,
        Some("subagent") => Activity::Subagent,
        _ => return None,
    })
}

/// Reasoning, hook notices, ACP approval prompts, and agent effects share one group. A user's `!`
/// command uses the same effect kind as an agent shell call but stays standalone.
pub fn groups_with_tools(entry: &HistoryEntry) -> bool {
    match entry {
        HistoryEntry::Reasoning(_) => true,
        HistoryEntry::Notice(notice) => notice
            .detail
            .as_ref()
            .and_then(|detail| detail.kind.as_deref())
            .is_some_and(|kind| kind.starts_with("hook_")),
        HistoryEntry::Effect(effect) => {
            !effect.is_manual_shell() && (!effect.is_question() || effect.is_permission_question())
        }
        _ => false,
    }
}

pub(crate) fn is_file(effect: &EffectEntry) -> bool {
    matches!(
        effect.kind(),
        Some("file_read" | "file_write" | "file_edit")
    )
}

/// An `ask_user_question` call, which shows open by default.
pub fn is_question(entry: &HistoryEntry) -> bool {
    matches!(entry, HistoryEntry::Effect(effect) if effect.is_question())
}

/// An ACP permission approval prompt routed through `ask_user_question`.
pub fn is_permission_question(entry: &HistoryEntry) -> bool {
    matches!(entry, HistoryEntry::Effect(effect) if effect.is_permission_question())
}

/// Entries that show open until the user folds them: a model question (not an
/// ACP permission approval), and the user's own `!` command, whose output is
/// what they asked to see.
pub fn opens_unfolded(entry: &HistoryEntry) -> bool {
    (is_question(entry) && !is_permission_question(entry))
        || matches!(entry, HistoryEntry::Effect(effect) if effect.is_manual_shell())
}

/// Answered questions: the user's input, which sits outside `Worked for` groups like a steer.
/// ACP permission approvals stay inside `Worked for` so they collapse with the turn's work.
pub fn is_answered_question(entry: &HistoryEntry) -> bool {
    matches!(entry, HistoryEntry::Effect(effect) if effect.is_answered() && !effect.is_permission_question())
}

pub fn effect_kind(entry: &HistoryEntry) -> Option<&str> {
    let HistoryEntry::Effect(effect) = entry else {
        return None;
    };
    effect.kind()
}

/// Whether the entry paints no transcript row: a callback (the approval panel
/// is transient), a server notice that only drives side effects (`push_notice`
/// in `ui/transcript/entry/notice.rs` is the dispatch this must mirror), a
/// server checkpoint other than a painted compaction, resume, summary or model change, or an
/// unrecognized type. Such rows must not break a run of tool calls into
/// consecutive blocks: all calls between them collapse into one block.
pub fn renders_nothing(entry: &HistoryEntry, local: bool) -> bool {
    if groups_with_tools(entry) {
        return false;
    }
    match entry {
        HistoryEntry::Callback(_) | HistoryEntry::Unknown => true,
        HistoryEntry::Checkpoint(checkpoint) => {
            !local
                && !(checkpoint.kind == "model_change"
                    || checkpoint.kind == RELOCATION
                    || checkpoint.kind == SUMMARY
                    || paints_compaction(checkpoint)
                    || paints_resumed(checkpoint))
        }
        // A fired loop paints on its prompt; goal notices are the only server notices with a row.
        HistoryEntry::Notice(_) => !local && !super::goal_notice::is_goal(entry),
        // A subagent's answer attaches to its effect; only a Turn that ended early has a row.
        HistoryEntry::AgentResult(result) => !result.ended_early(),
        _ => false,
    }
}

/// The checkpoint a session's move to another folder (`/cd`) leaves in its history.
pub const RELOCATION: &str = "relocation";

/// The checkpoint standing for a summarized part of the history; its details hold the summary.
pub const SUMMARY: &str = "summary";

/// Whether a server checkpoint paints as a compaction row. `/compact` paints its
/// own local row, so a manual compaction paints none, live or resumed.
pub fn paints_compaction(checkpoint: &CheckpointEntry) -> bool {
    checkpoint.kind == "compaction"
        && checkpoint.details.get("trigger").and_then(Value::as_str) != Some("manual")
}

/// Whether a server checkpoint marks a turn carried on after a restart.
pub fn paints_resumed(checkpoint: &CheckpointEntry) -> bool {
    checkpoint.kind == "resumed"
}

/// Whether a settled compaction checkpoint records a failed attempt.
pub fn compaction_failed(checkpoint: &CheckpointEntry) -> bool {
    checkpoint
        .details
        .get("error")
        .is_some_and(|error| !error.is_null())
}

/// Milliseconds from the earliest member's creation to the latest member's last update.
/// `None` unless a member was updated after its creation: history rebuilt from stored
/// messages stamps every entry once, with no real end.
pub(super) fn span_ms<'a>(members: impl Iterator<Item = &'a StoredEntry>) -> Option<u64> {
    let (mut start, mut end, mut updated) = (u64::MAX, 0, false);
    for stored in members {
        let (Some(created), Some(last)) = (
            stored.raw["createdAt"].as_u64(),
            stored.raw["updatedAt"].as_u64(),
        ) else {
            continue;
        };
        (start, end, updated) = (start.min(created), end.max(last), updated || last > created);
    }
    updated.then(|| end.saturating_sub(start))
}

/// The kind a group counts an effect under: unknown or missing kinds share `tool`.
pub fn label_kind(kind: Option<&str>) -> &str {
    match kind {
        Some(kind) if category(kind).is_some() => kind,
        _ => "tool",
    }
}

/// Kinds in first-seen order, outcomes, and the single modified file.
pub(super) fn count_kinds<'a>(
    effects: impl Iterator<Item = &'a EffectEntry>,
    live: bool,
) -> GroupCounts<'a> {
    let mut counts = GroupCounts::default();
    let mut paths = HashSet::new();
    let mut modified = None;
    let mut multiple_files = false;
    for effect in effects {
        let outcome = effect.outcome();
        match outcome {
            EffectOutcome::Cancelled => {
                counts.cancelled += 1;
                if let Some(title) = effect.short_title() {
                    counts.cancelled_target = Some(title);
                }
                continue;
            }
            EffectOutcome::Skipped => {
                counts.skipped += 1;
                if let Some(title) = effect.short_title() {
                    counts.skipped_target = Some(title);
                }
                continue;
            }
            EffectOutcome::Failed => counts.failed += 1,
            EffectOutcome::Running
                if !effect.is_model_wait()
                    && (effect.generation_status.as_deref() == Some("completed")
                        || (!live && effect.kind() == Some("shell"))) =>
            {
                counts.missing += 1;
                continue;
            }
            EffectOutcome::Succeeded | EffectOutcome::Running => {}
        }
        let kind = match (effect.is_model_wait(), effect.is_permission_question()) {
            (true, _) => "wait",
            (false, true) => "approval",
            (false, false) => label_kind(effect.kind()),
        };
        let path = file_path(kind, effect);
        if let Some(path) = path
            && outcome == EffectOutcome::Succeeded
            && matches!(kind, "file_edit" | "file_write")
        {
            let is_write = kind == "file_write";
            match &mut modified {
                Some((seen, write)) if *seen == path => *write &= is_write,
                Some(_) => multiple_files = true,
                None => modified = Some((path, is_write)),
            }
        }
        let running = live && !effect.is_terminal();
        if running && super::commands::tracked(Some(kind)) {
            counts.tracked_calls += 1;
        }
        let kinds = match running {
            true => &mut counts.running,
            false => &mut counts.settled,
        };
        let repeat = path.is_some_and(|path| !paths.insert((kind, path, running)));
        match kinds.iter_mut().find(|(seen, _)| *seen == kind) {
            Some((_, count)) => *count += usize::from(!repeat),
            None => kinds.push((kind, 1)),
        }
    }
    if counts.failed == 0
        && !multiple_files
        && let Some((path, is_write)) = modified
    {
        counts.edited_target = Some((is_write, file_label(path)));
    }
    counts
}

/// A modified file's name, the shortest label that still names it within its group.
fn file_label(path: &str) -> String {
    let name = path
        .rsplit(['/', '\\'])
        .find(|part| !part.is_empty())
        .unwrap_or(path);
    crate::utils::text::single_line(name)
}

/// The target of a call whose kind counts files (`read 2 files`).
fn file_path<'a>(kind: &str, effect: &'a EffectEntry) -> Option<&'a str> {
    if !matches!(kind, "file_read" | "file_edit" | "file_write") {
        return None;
    }
    effect.input()?.get("filePath")?.as_str()
}

/// The verb and noun of `{verb} {count} {noun}`, e.g. `read 10 files`.
fn category_terms(kind: &str, count: usize, running: bool) -> (&'static str, &'static str) {
    let (done, active, one, many) =
        category(kind).unwrap_or(("called", "calling", "tool", "tools"));
    let verb = if running { active } else { done };
    let noun = if count == 1 { one } else { many };
    (verb, noun)
}

/// `a`, `a and b`, `a, b and c`.
fn join_and(items: &[String]) -> String {
    match items.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => items.join(""),
    }
}

/// Past verb, running verb, and singular and plural nouns of a known kind.
fn category(kind: &str) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    Some(match kind {
        "file_read" => ("read", "reading", "file", "files"),
        "file_edit" => ("edited", "editing", "file", "files"),
        "file_write" => ("wrote", "writing", "file", "files"),
        "file_search" => ("ran", "running", "search", "searches"),
        "shell" => ("ran", "running", "command", "commands"),
        "web_search" => ("ran", "running", "web search", "web searches"),
        "web_fetch" => ("fetched", "fetching", "page", "pages"),
        "todo" => ("updated todos", "updating todos", "time", "times"),
        "user_question" => ("asked", "asking", "question", "questions"),
        "approval" => ("answered", "answering", "approval", "approvals"),
        "skill" => ("loaded", "loading", "skill", "skills"),
        "subagent" => ("ran", "running", "subagent", "subagents"),
        "worktree" => ("created", "creating", "worktree", "worktrees"),
        _ => return None,
    })
}

/// Hook lifecycle notices are not rendered inline, except a completed hook with
/// content and a name whose `(scope, toolCallId)` container is still open.
pub(super) fn is_hidden_hook_notice(entry: &HistoryEntry, prior: &[StoredEntry]) -> bool {
    let HistoryEntry::Notice(notice) = entry else {
        return false;
    };
    match notice.detail.as_ref().and_then(|d| d.kind.as_deref()) {
        Some("hook_run_started" | "hook_run_completed" | "hook_started") => true,
        Some("hook_completed") => notice
            .detail
            .as_ref()
            .is_none_or(|d| !hook_line_mounts(d, prior)),
        _ => false,
    }
}

/// A completed hook mounts its system message line only when the
/// content and hook name are set and the `(scope, toolCallId)` container a
/// `hook_run_started` opened is still registered.
fn hook_line_mounts(detail: &NoticeDetail, prior: &[StoredEntry]) -> bool {
    let content = detail.content.as_deref().is_some_and(|c| !c.is_empty());
    let name = detail.hook_name.is_some();
    content && name && container_open(detail, prior)
}

/// The hook container key: a turn-level run keys its scope for the whole
/// turn, the tool-scoped runs key on the tool call id.
fn container_key(detail: &NoticeDetail) -> String {
    match detail.scope.as_deref() {
        Some("post_agent") => "agent_turn".to_owned(),
        Some("pre_agent") => "agent_turn_start".to_owned(),
        Some(scope @ ("pre_llm" | "post_llm")) => scope.to_owned(),
        scope => format!(
            "{}:{}",
            scope.unwrap_or(""),
            detail.tool_call_id.as_deref().unwrap_or("")
        ),
    }
}

/// Whether the key's latest run event is a `hook_run_started`, not a
/// `hook_run_completed` (`_hook_containers` is popped by the run's completion).
fn container_open(detail: &NoticeDetail, prior: &[StoredEntry]) -> bool {
    let key = container_key(detail);
    prior
        .iter()
        .rev()
        .find_map(|stored| {
            let HistoryEntry::Notice(notice) = &stored.typed else {
                return None;
            };
            let prior_detail = notice.detail.as_ref()?;
            let open = match prior_detail.kind.as_deref() {
                Some("hook_run_started") => true,
                Some("hook_run_completed") => false,
                _ => return None,
            };
            (container_key(prior_detail) == key).then_some(open)
        })
        .unwrap_or(false)
}
