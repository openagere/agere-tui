//! Folding one entry or group open or shut, the same in the conversation and the Sessions page preview.

use std::collections::HashSet;

use super::Transcript;
use super::grouping::{FAILURES_PREFIX, KEY_PREFIX};

pub(super) fn pin_key(id: &str) -> String {
    format!("open-preview:{id}")
}

pub(super) fn manually_closed(expanded: &HashSet<String>, id: &str) -> bool {
    expanded.contains(&format!("folded:{id}"))
}

fn remember_fold(expanded: &mut HashSet<String>, id: &str) {
    let key = format!("folded:{id}");
    if expanded.contains(id) {
        expanded.remove(&key);
    } else {
        expanded.insert(key);
    }
}

impl Transcript {
    /// Prepending a page or adding the first tool can move a group's anchor.
    pub(super) fn reconcile_group_folds(&self, expanded: &mut HashSet<String>) {
        let moves: Vec<_> = expanded
            .iter()
            .filter_map(|key| {
                let old = key.strip_prefix("folded:")?;
                let id = old.strip_prefix(KEY_PREFIX)?;
                let group = self.entry_by_id(id)?.group?;
                (group.key != old).then(|| (key.clone(), group.key))
            })
            .collect();
        for (old, current) in moves {
            expanded.remove(&old);
            expanded.remove(&current);
            remember_fold(expanded, &current);
        }
    }

    /// A manual fold survives a same-session rebuild until the next bulk toggle.
    pub(crate) fn open_default(expanded: &mut HashSet<String>, key: String) {
        if !manually_closed(expanded, &key) {
            expanded.insert(key);
        }
    }

    /// Fold `id` open or shut in `expanded`; `None` when it does not fold, else whether it opened.
    pub fn toggle_fold(&self, expanded: &mut HashSet<String>, id: &str) -> Option<bool> {
        if super::is_paste_key(id) {
            return self.toggle_paste(expanded, id);
        }
        if !self.can_toggle(id, expanded) {
            return None;
        }
        if let Some(first) = id
            .strip_prefix(KEY_PREFIX)
            .or_else(|| id.strip_prefix(FAILURES_PREFIX))
        {
            let open = self.toggle_group(expanded, id, first)?;
            remember_fold(expanded, &format!("{KEY_PREFIX}{first}"));
            return Some(open);
        }
        let entry = self.entry_by_id(id);
        if let Some(preview) = entry.as_ref().filter(|entry| entry.file_preview) {
            let key = preview.preview_fold_key();
            if preview.is_open(expanded) {
                expanded.remove(id);
                expanded.remove(&pin_key(id));
                expanded.insert(key);
                remember_fold(expanded, id);
                return Some(false);
            }
            expanded.remove(&key);
            if let Some(group) = &preview.group {
                expanded.remove(&group.failures_key());
                expanded.insert(group.key.clone());
                remember_fold(expanded, &group.key);
            }
        }
        let pin = entry
            .as_ref()
            .is_some_and(|preview| preview.grouped_preview(expanded))
            && !expanded.contains(&pin_key(id));
        let flip = pin || !expanded.remove(id);
        if !flip {
            expanded.remove(&pin_key(id));
        } else if pin {
            expanded.insert(pin_key(id));
        }
        let lone = entry.is_some_and(|entry| {
            entry.group.is_none() && super::grouping::groups_with_tools(entry.entry)
        });
        let default_open = self.opens_unfolded(id);
        let reveal = flip != default_open;
        // A lone call carries its fold into the group a later call may open under its id.
        if lone {
            let group_key = format!("{KEY_PREFIX}{id}");
            expanded.remove(&group_key);
            if reveal {
                expanded.insert(group_key.clone());
            }
            remember_fold(expanded, &group_key);
        }
        if flip {
            expanded.insert(id.to_owned());
        }
        if !default_open {
            remember_fold(expanded, id);
        }
        Some(reveal)
    }

    fn toggle_group(&self, expanded: &mut HashSet<String>, id: &str, first: &str) -> Option<bool> {
        let span = self.group_span(*self.indices.get(first)?);
        // Invisible notices can separate members of the same painted group.
        for (_, member) in span.visible {
            expanded.remove(&pin_key(&member.id));
        }
        if expanded.remove(id) {
            return Some(false);
        }
        if id.starts_with(FAILURES_PREFIX) {
            expanded.remove(&format!("{KEY_PREFIX}{first}"));
            if let Some(last) = span.last_failed {
                expanded.insert(self.entries[last].id.clone());
            }
        } else {
            expanded.remove(&format!("{FAILURES_PREFIX}{first}"));
        }
        expanded.insert(id.to_owned());
        Some(true)
    }

    /// Search or a live preview may have opened a command that now has no output.
    pub(crate) fn can_toggle(&self, id: &str, expanded: &HashSet<String>) -> bool {
        self.is_expandable(id) || (expanded.contains(id) && self.contains(id))
    }

    /// Whether navigation mode can fold `id`: an expandable entry, or a prompt holding a collapsed paste.
    pub fn folds(&self, id: &str) -> bool {
        self.is_expandable(id) || self.holds_paste(id)
    }
}
