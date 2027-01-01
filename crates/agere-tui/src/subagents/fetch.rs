//! Child history fetch pipeline.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::server::{Client, method};

use super::child::{Event, HISTORY_PAGE_LIMIT, HISTORY_RESUME_TAIL_MESSAGES};
use super::transcripts::entry_id;

/// Fetch one child's history.
pub fn fetch_history(
    client: Arc<Client>,
    session_id: String,
    tx: Option<crate::ui_event::Sender>,
    known_ids: HashSet<String>,
    cached_complete: bool,
    oldest_tool: Option<String>,
) {
    crate::work::spawn(async move {
        let event = match fetch(
            &client,
            &session_id,
            &known_ids,
            cached_complete,
            oldest_tool,
        )
        .await
        {
            Ok((history, complete)) => Event::Fetched {
                session_id,
                history,
                complete,
            },
            Err(_) => Event::Failed { session_id },
        };
        crate::input::deliver(tx, event).await;
    });
}

async fn fetch(
    client: &Arc<Client>,
    session_id: &str,
    known_ids: &HashSet<String>,
    cached_complete: bool,
    oldest_tool: Option<String>,
) -> anyhow::Result<(Vec<Value>, bool)> {
    let params = json!({
        "sessionId": session_id,
        "history": {"cursor": null, "limit": HISTORY_RESUME_TAIL_MESSAGES, "direction": "backward"},
        "turns": null,
    });
    let mut result = client.request(method::SESSION_READ, params).await?;
    let mut history: Vec<Value> = result
        .pointer_mut("/state/history")
        .and_then(Value::as_array_mut)
        .map(std::mem::take)
        .unwrap_or_default();
    let mut complete = history.len() < HISTORY_RESUME_TAIL_MESSAGES as usize;
    let full_read = needs_complete(known_ids, cached_complete, &history);
    let reached = |page: &[Value]| {
        oldest_tool
            .as_deref()
            .is_none_or(|id| page.iter().any(|entry| entry_id(entry) == Some(id)))
    };
    if !complete && (full_read || !reached(&history)) {
        let mut cursor = history.first().and_then(entry_id).map(str::to_owned);
        let mut pages = vec![history];
        while let Some(before) = cursor {
            let params = json!({
                "sessionId": session_id,
                "page": {"cursor": before, "limit": HISTORY_PAGE_LIMIT, "direction": "backward"},
            });
            let mut page = client.request(method::SESSION_HISTORY_LIST, params).await?;
            let items = page
                .get_mut("items")
                .and_then(Value::as_array_mut)
                .map(std::mem::take)
                .unwrap_or_default();
            cursor = page
                .get("nextCursor")
                .and_then(Value::as_str)
                .filter(|cursor| !cursor.is_empty())
                .map(str::to_owned);
            complete = cursor.is_none();
            let enough = !full_read && reached(&items);
            pages.push(items);
            if enough {
                break;
            }
        }
        history = pages.into_iter().rev().flatten().collect();
    }
    Ok((history, complete))
}

/// Whether the complete history must be read, judged against the cached snapshot.
pub fn needs_complete(known_ids: &HashSet<String>, cached_complete: bool, tail: &[Value]) -> bool {
    if !cached_complete {
        return true;
    }
    if tail.is_empty() {
        return false;
    }
    !tail
        .iter()
        .filter_map(entry_id)
        .any(|id| known_ids.contains(id))
}
