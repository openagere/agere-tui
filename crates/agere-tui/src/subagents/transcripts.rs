//! Bounded LRU of child transcripts.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::server::{PublicChildSession, SessionStatus};
use crate::subagents::child::{
    ACP_DONE_MESSAGE, ChildTranscript, FetchState, MAX_CACHED_SUBAGENT_TRANSCRIPTS, READY_MESSAGE,
    Severity, acp_failed_message, failed_message,
};
use crate::subagents::is_active;
use crate::transcript::local;

/// Bounded LRU of child transcripts.
#[derive(Default)]
pub struct SubagentTranscripts {
    ordered: Vec<(String, ChildTranscript)>,
    selected: Option<String>,
    pub parent_instructions: HashMap<String, Value>,
    /// Transition-driven, not pruned here: an id drops on every non-active
    /// status, so it stays bounded while the session observes its children.
    pub active_session_ids: HashSet<String>,
    pub scroll_offsets: HashMap<Option<String>, u16>,
}

impl SubagentTranscripts {
    pub fn child(&self, session_id: &str) -> Option<&ChildTranscript> {
        self.ordered
            .iter()
            .find(|(id, _)| id == session_id)
            .map(|(_, transcript)| transcript)
    }

    /// Entries currently cached, for tests.
    pub fn len(&self) -> usize {
        self.ordered.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ordered.is_empty()
    }

    pub fn child_mut(&mut self, session_id: &str) -> Option<&mut ChildTranscript> {
        self.ordered
            .iter_mut()
            .find(|(id, _)| id == session_id)
            .map(|(_, transcript)| transcript)
    }

    /// Apply `show_thinking_nodes` to every cached child.
    pub fn set_show_reasoning(&mut self, show: bool) {
        for (_, child) in &mut self.ordered {
            child.transcript.set_show_reasoning(show);
        }
    }

    /// Drop the previous selection's completeness and prepared rows,
    /// keep the picked one most recent; false when not cached.
    pub fn select(&mut self, session_id: Option<&str>) -> bool {
        if self.selected.as_deref() != session_id
            && let Some(previous) = self.selected.clone()
            && let Some(entry) = self.child_mut(&previous)
        {
            entry.history_complete = false;
            entry.markdown_cache = Default::default();
        }
        self.selected = session_id.map(str::to_owned);
        let Some(session_id) = session_id else {
            return true;
        };
        let found = self.position(session_id);
        if let Some(index) = found {
            let entry = self.ordered.remove(index);
            self.ordered.push(entry);
        }
        found.is_some()
    }

    /// Mount the loading placeholder, evicting the oldest
    /// entry beyond the cap while never evicting the viewed child.
    pub fn prepare(&mut self, session_id: &str) {
        if let Some(index) = self.position(session_id) {
            let entry = self.ordered.remove(index);
            self.ordered.push(entry);
            return;
        }
        self.ordered
            .push((session_id.to_owned(), ChildTranscript::default()));
        while self.ordered.len() > MAX_CACHED_SUBAGENT_TRANSCRIPTS {
            let Some(index) = self
                .ordered
                .iter()
                .position(|(id, _)| Some(id) != self.selected.as_ref())
            else {
                break;
            };
            let (evicted, _) = self.ordered.remove(index);
            // The per-child maps stay bounded with the cache: an evicted
            // child re-derives its parent instruction from fetched history and
            // anchors at the newest content instead of a parked scroll offset.
            self.parent_instructions.remove(&evicted);
            self.scroll_offsets.remove(&Some(evicted));
        }
    }

    pub(crate) fn set_tools_open(&mut self, open: bool) {
        for (_, child) in &mut self.ordered {
            child.expand_new = open;
            child.transcript.set_tools_open(&mut child.expanded, open);
            child.transcript_cache.invalidate_layout();
        }
    }

    /// Compare just the fetched suffix. Only changed entries need a new render projection.
    pub fn replace_history(
        &mut self,
        session_id: &str,
        mut latest: Vec<Value>,
        history_complete: bool,
        show_thinking: bool,
    ) -> bool {
        self.prepare(session_id);
        self.remember_parent_instruction_from_history(session_id, &latest);
        let instruction = self.parent_instructions.get(session_id);
        let child = &mut self.ordered.last_mut().expect("prepared child").1;
        let history = child.history.as_deref().unwrap_or_default();
        let start = if history_complete || !child.history_complete {
            0
        } else {
            tail_start(history, &latest)
        };
        let previous = &history[start..];
        if let Some(instruction) = instruction
            && let Some(id) = entry_id(instruction)
            && !latest.iter().any(|entry| entry_id(entry) == Some(id))
            && (start == 0
                || !child.transcript.contains(id)
                || previous.iter().any(|entry| entry_id(entry) == Some(id)))
        {
            latest.insert(0, instruction.clone());
        }
        child.history_complete |= history_complete;
        child.fetch_state = None;
        child.transcript.set_show_reasoning(show_thinking);
        if child.history.is_some() && previous == latest {
            return false;
        }
        let append = previous.len() <= latest.len()
            && previous.iter().zip(&latest).all(|(old, new)| {
                entry_id(old)
                    .is_some_and(|id| entry_id(new) == Some(id) && child.transcript.contains(id))
            });
        if append {
            for (old, new) in previous.iter().zip(&latest) {
                if old != new {
                    child.transcript.replace_entry(new);
                }
            }
            for entry in &latest[previous.len()..] {
                child.add_server_entry(entry);
            }
            if let Some(mut anchor) = latest.last().and_then(entry_id).map(str::to_owned) {
                for index in 0..child.local_user_messages.len() {
                    let id = local_message_id(session_id, index);
                    child.transcript.place_after(&id, &anchor);
                    anchor = id;
                }
            }
        }
        let history = child.history.get_or_insert_with(Vec::new);
        history.truncate(start);
        history.extend(latest);
        if !append {
            child.transcript.clear();
            for entry in history.iter() {
                child.transcript.add_entry(entry);
            }
            if child.expand_new {
                child.transcript.expand_all(&mut child.expanded);
            }
            for (index, (message, severity)) in child.local_user_messages.iter().enumerate() {
                local::add_message(
                    &mut child.transcript,
                    &local_message_id(session_id, index),
                    severity_role(*severity),
                    message,
                );
            }
        }
        true
    }

    /// Once per active period, append the
    /// ready message when a child leaves running/blocked for idle, or its
    /// error when it leaves for failed. A new active period retires the parked
    /// row first, so at most one shows and only while the child stays put.
    pub fn announce_transition(&mut self, session: &PublicChildSession) -> bool {
        if is_active(session.status) {
            if self.active_session_ids.insert(session.id.clone()) {
                self.remove_parked_message(&session.id);
            }
            return false;
        }
        let is_acp = session.execution_kind.as_deref() == Some("acp");
        let (message, severity) = match session.status {
            SessionStatus::Idle => (
                if is_acp {
                    ACP_DONE_MESSAGE
                } else {
                    READY_MESSAGE
                }
                .to_owned(),
                Severity::Info,
            ),
            SessionStatus::Failed => (
                if is_acp {
                    acp_failed_message(session.failure.as_deref())
                } else {
                    failed_message(session.failure.as_deref())
                },
                Severity::Error,
            ),
            _ => {
                self.active_session_ids.remove(&session.id);
                return false;
            }
        };
        if !self.active_session_ids.remove(&session.id) {
            return false;
        }
        self.append_local_user_message(&session.id, &message, severity);
        if let Some(transcript) = self.child_mut(&session.id) {
            transcript.parked_row = transcript.local_user_messages.len().checked_sub(1);
        }
        true
    }

    /// Drop the parked ready or failed row: its period ended when the child
    /// started work on a new instruction (one shows at a time).
    /// Local ids are positional, so every later row re-renders under a fresh
    /// one; reusing the vacated id would overwrite a live row on the next append.
    fn remove_parked_message(&mut self, session_id: &str) {
        let Some(transcript) = self.child_mut(session_id) else {
            return;
        };
        let Some(index) = transcript.parked_row.take() else {
            return;
        };
        for i in index..transcript.local_user_messages.len() {
            transcript
                .transcript
                .remove(&local_message_id(session_id, i));
        }
        transcript.local_user_messages.remove(index);
        for (i, (message, severity)) in transcript
            .local_user_messages
            .iter()
            .enumerate()
            .skip(index)
        {
            let id = local_message_id(session_id, i);
            local::add_message(
                &mut transcript.transcript,
                &id,
                severity_role(*severity),
                message,
            );
        }
    }

    /// A client-owned row the server never sees.
    pub fn append_local_user_message(
        &mut self,
        session_id: &str,
        content: &str,
        severity: Severity,
    ) {
        self.prepare(session_id);
        let Some(transcript) = self.child_mut(session_id) else {
            return;
        };
        let index = transcript.local_user_messages.len();
        transcript
            .local_user_messages
            .push((content.to_owned(), severity));
        let id = local_message_id(session_id, index);
        local::add_message(
            &mut transcript.transcript,
            &id,
            severity_role(severity),
            content,
        );
    }

    /// Replace the loading placeholder unless history exists.
    pub fn show_error(&mut self, session_id: &str) {
        self.prepare(session_id);
        let Some(transcript) = self.child_mut(session_id) else {
            return;
        };
        if transcript.history.is_none() {
            transcript.fetch_state = Some(FetchState::Error);
        }
    }

    /// Remember a parent instruction from live events: first one wins.
    pub fn remember_instruction(&mut self, instruction: Value) {
        let Some(session_id) = instruction.get("sessionId").and_then(Value::as_str) else {
            return;
        };
        self.parent_instructions
            .entry(session_id.to_owned())
            .or_insert(instruction);
    }

    /// Remember the parent instruction from fetched history: latest wins.
    fn remember_parent_instruction_from_history(&mut self, session_id: &str, history: &[Value]) {
        let Some(instruction) = history.iter().find(|entry| {
            entry.get("type").and_then(Value::as_str) == Some("message")
                && entry.get("role").and_then(Value::as_str) == Some("user")
                && entry.get("source").and_then(Value::as_str) == Some("turn_start")
        }) else {
            return;
        };
        if self.parent_instructions.get(session_id) != Some(instruction) {
            self.parent_instructions
                .insert(session_id.to_owned(), instruction.clone());
        }
    }

    /// Drop every cached transcript when the subagent views reset.
    pub fn clear(&mut self) {
        self.ordered.clear();
        self.selected = None;
        self.parent_instructions.clear();
        self.active_session_ids.clear();
        self.scroll_offsets.clear();
    }

    fn position(&self, session_id: &str) -> Option<usize> {
        self.ordered.iter().position(|(id, _)| id == session_id)
    }
}

/// Keep the cached prefix up to the first shared
/// id, then append the new tail.
pub fn merge_history_tail(history: &[Value], latest: &[Value]) -> Vec<Value> {
    let mut merged = history[..tail_start(history, latest)].to_vec();
    merged.extend(latest.iter().cloned());
    merged
}

fn tail_start(history: &[Value], latest: &[Value]) -> usize {
    if latest.is_empty() {
        return 0;
    }
    latest
        .iter()
        .filter_map(entry_id)
        .find_map(|id| {
            history
                .iter()
                .rposition(|entry| entry_id(entry) == Some(id))
        })
        .unwrap_or(history.len())
}

pub(super) fn entry_id(entry: &Value) -> Option<&str> {
    entry.get("id").and_then(Value::as_str)
}

pub(super) fn local_message_id(session_id: &str, index: usize) -> String {
    format!("subagent-local-{session_id}-{index}")
}

/// Local severity rows: the role carries the
/// severity so the transcript renderer styles the border and the text.
fn severity_role(severity: Severity) -> &'static str {
    match severity {
        Severity::Info => "subagent_info",
        Severity::Error => "subagent_error",
    }
}
