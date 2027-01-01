//! Child transcript cache: tail merge, LRU, parent instruction, ready states.

use agere_tui::mouse::MouseTarget;
use agere_tui::server::{PublicChildSession, SessionStatus};
use agere_tui::subagents::transcripts::merge_history_tail;
use agere_tui::subagents::{READY_MESSAGE, Severity, SubagentTranscripts, failed_message};
use ratatui::layout::Rect;
use serde_json::{Value, json};

use crate::common::entries::{Entry, assistant, user};
use crate::support::{down, send_mouse};

fn stamped(entry: Entry) -> Entry {
    entry
        .completed()
        .set("createdAt", 1_787_593_260_000u64)
        .set("updatedAt", 1_787_593_260_000u64)
        .turn("t1")
        .set("relatedEntryId", Value::Null)
}

fn entry(id: &str, text: &str) -> Value {
    stamped(assistant(id, text).set("sessionId", "child")).json()
}

fn user_entry(id: &str, text: &str, source: &str) -> Value {
    let entry = user(id, text).set("source", source);
    stamped(entry.set("sessionId", "child")).json()
}

/// Two calls, the fewest that still fold into a tool group.
fn tool_group() -> Vec<Value> {
    ["e1", "e2"]
        .map(|id| {
            json!({
                "id": id,
                "type": "effect",
                "detail": {"kind": "shell", "display": {"verb": "Running"}},
                "state": {"status": "completed"},
            })
        })
        .to_vec()
}

fn child(id: &str, status: SessionStatus) -> PublicChildSession {
    PublicChildSession {
        id: id.into(),
        name: "explore-1".into(),
        agent_type: "explore".into(),
        status,
        created_at: 1,
        updated_at: 2,
        ..Default::default()
    }
}

fn failed_child(id: &str, error: &str) -> PublicChildSession {
    PublicChildSession {
        failure: Some(error.into()),
        ..child(id, SessionStatus::Failed)
    }
}

fn ids(history: &[Value]) -> Vec<&str> {
    history
        .iter()
        .map(|entry| entry.get("id").and_then(Value::as_str).unwrap_or_default())
        .collect()
}

#[test]
fn tail_merge_keeps_the_cached_prefix_up_to_the_first_shared_id() {
    let history = vec![
        entry("a", "old a"),
        entry("b", "old b"),
        entry("c", "old c"),
    ];
    let latest = vec![entry("b", "new b"), entry("d", "new d")];
    let merged = merge_history_tail(&history, &latest);
    assert_eq!(ids(&merged), ["a", "b", "d"]);
    assert_eq!(
        merged[1].pointer("/content/0/text").and_then(Value::as_str),
        Some("new b")
    );
}

#[test]
fn tail_merge_without_overlap_appends_the_whole_tail() {
    let history = vec![entry("a", "old"), entry("b", "old")];
    let latest = vec![entry("x", "new"), entry("y", "new")];
    assert_eq!(
        ids(&merge_history_tail(&history, &latest)),
        ["a", "b", "x", "y"]
    );
    assert!(
        merge_history_tail(&history, &[]).is_empty(),
        "an empty tail clears the history"
    );
}

#[test]
fn a_complete_history_replaces_the_cached_one_wholesale() {
    let mut cache = SubagentTranscripts::default();
    cache.replace_history("child", vec![entry("a", "old")], true, false);
    assert!(cache.child("child").unwrap().history_complete);
    assert!(cache.select(Some("child")));
    // Leaving for another child drops the cached completeness.
    cache.select(Some("other"));
    assert!(!cache.child("child").unwrap().history_complete);
    cache.replace_history("child", vec![entry("b", "new")], false, false);
    assert_eq!(
        ids(cache.child("child").unwrap().history.as_ref().unwrap()),
        ["b"]
    );
}

#[test]
fn an_identical_tail_merge_is_a_no_op() {
    let mut cache = SubagentTranscripts::default();
    let history = vec![entry("a", "same"), entry("b", "same")];
    assert!(
        cache.replace_history("child", history, true, false),
        "first apply rebuilds"
    );
    let before = cache.child("child").unwrap().history.clone().unwrap();
    assert!(!cache.replace_history(
        "child",
        vec![entry("a", "same"), entry("b", "same")],
        true,
        false
    ));
    assert_eq!(
        cache.child("child").unwrap().history.as_ref().unwrap(),
        &before
    );
}

#[test]
fn the_parent_instruction_is_prepended_once() {
    let mut cache = SubagentTranscripts::default();
    let spawn = json!({
        "id": "spawn",
        "createdAt": 5,
        "updatedAt": 6,
        "type": "effect",
        "detail": {
            "kind": "subagent",
            "toolName": "subagent.spawn",
            "childSessionId": "child",
            "input": {"task": "go investigate"},
        },
    });
    let mut app = agere_tui::app::App::default();
    agere_tui::subagents::remember_parent_instruction_from_entry(&mut app, &spawn);
    cache.remember_instruction(
        app.subagents
            .transcripts
            .parent_instructions
            .get("child")
            .unwrap()
            .clone(),
    );
    // The fetched history already carries a turn_start user message: it wins.
    cache.replace_history(
        "child",
        vec![
            user_entry("real", "go investigate", "turn_start"),
            entry("a", "work"),
        ],
        true,
        false,
    );
    assert_eq!(
        ids(cache.child("child").unwrap().history.as_ref().unwrap()),
        ["real", "a"]
    );
    // Without it, the synthesized one is prepended.
    cache.parent_instructions.insert(
        "child2".into(),
        json!({"id": "parent-instruction:child2", "sessionId": "child2", "type": "message", "role": "user", "source": "turn_start", "content": [{"type": "text", "text": "go investigate"}]}),
    );
    cache.replace_history("child2", vec![entry("a", "work")], true, false);
    assert_eq!(
        ids(cache.child("child2").unwrap().history.as_ref().unwrap()),
        ["parent-instruction:child2", "a"]
    );
}

#[test]
fn the_parent_instruction_is_remembered_for_both_spawn_tool_names() {
    // `subagent.spawn` is the deprecated pre-rename spelling of `agents.spawn`.
    for tool_name in ["agents.spawn", "subagent.spawn"] {
        let spawn = json!({
            "id": "spawn",
            "type": "effect",
            "detail": {
                "kind": "subagent",
                "toolName": tool_name,
                "childSessionId": "child",
                "input": {"task": "go investigate"},
            },
        });
        let mut app = agere_tui::app::App::default();
        agere_tui::subagents::remember_parent_instruction_from_entry(&mut app, &spawn);
        let instruction = app
            .subagents
            .transcripts
            .parent_instructions
            .get("child")
            .unwrap_or_else(|| panic!("{tool_name} records the parent instruction"));
        assert_eq!(instruction["id"], "parent-instruction:child");
    }
}

#[test]
fn the_lru_caps_at_five_and_keeps_the_viewed_child() {
    let mut cache = SubagentTranscripts::default();
    for index in 0..6 {
        cache.prepare(&format!("child-{index}"));
        cache.select(Some(&format!("child-{index}")));
    }
    assert_eq!(cache.len(), 5, "the sixth prepare evicted the oldest");
    cache.select(Some("child-3"));
    for index in 0..4 {
        cache.prepare(&format!("extra-{index}"));
    }
    assert!(
        cache.child("child-3").is_some(),
        "the viewed child is never evicted"
    );
    assert!(cache.child("child-1").is_none());
    assert_eq!(cache.len(), 5);
}

#[test]
fn ready_message_lands_once_per_active_period() {
    let mut cache = SubagentTranscripts::default();
    let session = child("child", SessionStatus::Running);
    assert!(!cache.announce_transition(&session));
    let idle = child("child", SessionStatus::Idle);
    assert!(cache.announce_transition(&idle));
    assert!(!cache.announce_transition(&idle), "only once");
    // A new active period retires the parked row; completing it appends a
    // fresh one, so exactly one shows and only while the child is idle.
    assert!(!cache.announce_transition(&session));
    assert_eq!(
        cache
            .child("child")
            .unwrap()
            .local_user_messages
            .iter()
            .filter(|(message, _)| message == READY_MESSAGE)
            .count(),
        0,
        "the parked row retires while the child runs again"
    );
    assert!(cache.announce_transition(&idle));
    assert_eq!(
        cache
            .child("child")
            .unwrap()
            .local_user_messages
            .iter()
            .filter(|(message, _)| message == READY_MESSAGE)
            .count(),
        1
    );
    // A failed child never seen as active does not announce, and nothing mounts for it.
    let failed = child("other", SessionStatus::Failed);
    assert!(!cache.announce_transition(&failed));
    assert!(cache.child("other").is_none());
}

#[test]
fn failed_child_shows_its_error_until_resumed() {
    let mut cache = SubagentTranscripts::default();
    let running = child("child", SessionStatus::Running);
    let failed = failed_child("child", "ReadError");
    let rows =
        |cache: &SubagentTranscripts| cache.child("child").unwrap().local_user_messages.clone();
    assert!(!cache.announce_transition(&running));
    assert!(cache.announce_transition(&failed));
    assert!(!cache.announce_transition(&failed), "only once");
    let expected = failed_message(Some("ReadError"));
    assert!(expected.starts_with("This subagent failed: ReadError\n"));
    assert!(rows(&cache) == vec![(expected, Severity::Error)]);
    // Resumed by the main agent: the error row retires like the ready row.
    assert!(!cache.announce_transition(&running));
    assert!(rows(&cache).is_empty());
}

#[test]
fn a_child_running_in_the_attach_snapshot_still_shows_its_failure() {
    let mut subagents = agere_tui::subagents::Subagents::default();
    subagents.seed_snapshot(vec![child("child", SessionStatus::Running)]);
    let failed = failed_child("child", "ReadError");
    assert!(subagents.transcripts.announce_transition(&failed));
}

#[test]
fn a_reseed_drops_children_no_longer_active() {
    let mut subagents = agere_tui::subagents::Subagents::default();
    subagents.seed_snapshot(vec![child("child", SessionStatus::Running)]);
    subagents.seed_snapshot(vec![child("child", SessionStatus::Idle)]);
    let failed = child("child", SessionStatus::Failed);
    assert!(!subagents.transcripts.announce_transition(&failed));
    subagents.seed_snapshot(vec![child("child", SessionStatus::Running)]);
    subagents.seed_snapshot(Vec::new());
    assert!(subagents.transcripts.active_session_ids.is_empty());
}

#[test]
fn the_failed_row_shows_a_clean_bounded_error() {
    let fallback = "This subagent failed.\n";
    assert!(failed_message(None).starts_with(fallback));
    assert!(failed_message(Some("  ")).starts_with(fallback));
    assert!(failed_message(Some("\x1b[0m")).starts_with(fallback));
    let message = failed_message(Some("\x1b[31mRead\x1b[0mError\rReadError\x07"));
    assert!(
        message.starts_with("This subagent failed: ReadError\n"),
        "{message:?}"
    );
    let long = "x".repeat(10_000);
    assert!(failed_message(Some(&long)).len() < long.len());
}

#[test]
fn a_same_length_rebuild_bumps_the_revision() {
    let mut cache = SubagentTranscripts::default();
    cache.replace_history("child", vec![entry("a", "short")], true, false);
    let before = cache.child("child").unwrap().transcript.revision();
    // Same entry count, grown text: the render cache must not reuse the old
    // heights keyed by the same revision.
    cache.replace_history("child", vec![entry("a", "grown text")], true, false);
    let after = cache.child("child").unwrap().transcript.revision();
    assert!(
        after > before,
        "revisions must stay monotonic across rebuilds"
    );
}

#[test]
fn toggling_tools_expands_the_viewed_children_groups() {
    let mut app = agere_tui::app::App::default();
    app.subagents
        .transcripts
        .replace_history("a", tool_group(), true, false);
    let ids = app
        .subagents
        .transcripts
        .child("a")
        .unwrap()
        .transcript
        .expandable_ids();
    assert!(
        !ids.is_empty(),
        "the fixture must carry an expandable group"
    );
    agere_tui::subagents::show_subagent_chat(&mut app, "a");
    app.toggle_tools();
    assert!(
        ids.iter()
            .all(|id| app.subagents.active_expanded(&app.view).contains(id))
    );
}

#[test]
fn local_messages_survive_a_history_rebuild() {
    let mut cache = SubagentTranscripts::default();
    cache.append_local_user_message("child", "stay put", agere_tui::subagents::Severity::Error);
    cache.replace_history("child", vec![entry("a", "work")], true, false);
    let stored = cache.child("child").unwrap();
    assert_eq!(stored.local_user_messages.len(), 1);
    let id = "subagent-local-child-0";
    assert!(stored.transcript.contains(id));
    // The severity rides the entry role.
    assert_eq!(
        stored.transcript.entry_raw(id).unwrap().get("role"),
        Some(&serde_json::json!("subagent_error"))
    );
}

#[test]
fn placeholders_follow_the_fetch_state() {
    let mut cache = SubagentTranscripts::default();
    cache.prepare("child");
    assert_eq!(
        cache.child("child").unwrap().placeholder(),
        Some("Loading subagent transcript…")
    );
    cache.show_error("child");
    assert_eq!(
        cache.child("child").unwrap().placeholder(),
        Some("This subagent is closed. Its transcript is no longer available.")
    );
    cache.replace_history("child", vec![], true, false);
    assert_eq!(
        cache.child("child").unwrap().placeholder(),
        Some("No transcript yet.")
    );
    cache.replace_history("child", vec![entry("a", "work")], true, false);
    assert_eq!(cache.child("child").unwrap().placeholder(), None);
}

#[test]
fn needs_complete_pages_only_without_a_shared_tail_id() {
    let known: std::collections::HashSet<String> =
        ["a", "b"].iter().map(|id| (*id).to_owned()).collect();
    assert!(
        agere_tui::subagents::fetch::needs_complete(&known, false, &[]),
        "an incomplete cache pages"
    );
    assert!(
        !agere_tui::subagents::fetch::needs_complete(&known, true, &[entry("b", "tail")]),
        "shared id"
    );
    assert!(
        agere_tui::subagents::fetch::needs_complete(&known, true, &[entry("z", "tail")]),
        "no shared id"
    );
    assert!(
        !agere_tui::subagents::fetch::needs_complete(&known, true, &[]),
        "empty tail"
    );
}

#[test]
fn clicking_a_group_header_expands_the_viewed_children_group() {
    let mut app = agere_tui::app::App::default();
    app.subagents
        .transcripts
        .replace_history("a", tool_group(), true, false);
    let group_key = app
        .subagents
        .transcripts
        .child("a")
        .unwrap()
        .transcript
        .expandable_ids()
        .into_iter()
        .find(|id| id.starts_with("tool-group:"))
        .expect("the fixture must carry a tool group");
    agere_tui::subagents::show_subagent_chat(&mut app, "a");
    // The render-time hitmap carries the child's group key; the event-time
    // toggle must resolve it against the child, not the main transcript.
    app.view.entry_hitmap = vec![(2, 5, None, group_key.clone())];
    agere_tui::mouse::toggle_effect_at(&mut app, (5, 3));
    assert!(
        app.subagents
            .active_expanded(&app.view)
            .contains(&group_key)
    );
}

#[test]
fn child_refresh_keeps_a_manually_folded_result_and_opens_new_results() {
    let mut app = agere_tui::app::App::default();
    agere_tui::subagents::show_subagent_chat(&mut app, "a");
    let fetch = |app: &mut agere_tui::app::App, ids: &[&str]| {
        let history = ids
            .iter()
            .map(|id| {
                json!({
                    "id": id, "type": "effect", "toolCallId": id,
                    "detail": {"kind": "shell", "toolName": "shell"},
                    "state": {"status": "completed", "outputText": "done"}
                })
            })
            .collect();
        agere_tui::subagents::apply_event(
            app,
            agere_tui::subagents::Event::Fetched {
                session_id: "a".into(),
                history,
                complete: true,
            },
        );
    };
    fetch(&mut app, &["one", "two"]);
    app.toggle_tools();
    assert!(
        app.subagents
            .active_expanded(&app.view)
            .contains("tool-group:one")
    );
    assert!(app.subagents.active_expanded(&app.view).contains("one"));
    app.view.entry_hitmap = vec![(2, 5, None, "one".into())];
    agere_tui::mouse::toggle_effect_at(&mut app, (5, 3));
    assert!(!app.subagents.active_expanded(&app.view).contains("one"));
    fetch(&mut app, &["one", "two", "three"]);
    assert!(!app.subagents.active_expanded(&app.view).contains("one"));
    assert!(app.subagents.active_expanded(&app.view).contains("two"));
    assert!(app.subagents.active_expanded(&app.view).contains("three"));
    assert!(
        app.subagents
            .active_expanded(&app.view)
            .contains("body:three")
    );
    fetch(&mut app, &["one", "three"]);
    assert!(!app.subagents.active_expanded(&app.view).contains("one"));
    assert!(app.subagents.active_expanded(&app.view).contains("three"));
}

#[test]
fn same_group_key_in_two_cached_children_is_independent_until_bulk_toggle() {
    let mut app = agere_tui::app::App::default();
    for id in ["a", "b"] {
        app.subagents
            .transcripts
            .replace_history(id, tool_group(), true, false);
    }
    app.toggle_tools();
    let key = "tool-group:e1";
    let a = app.subagents.transcripts.child_mut("a").unwrap();
    assert_eq!(a.transcript.toggle_fold(&mut a.expanded, key), Some(false));
    let mut rebuilt = tool_group();
    rebuilt.insert(0, entry("older", "new prefix"));
    app.subagents
        .transcripts
        .replace_history("a", rebuilt, true, false);
    assert!(
        !app.subagents
            .transcripts
            .child("a")
            .unwrap()
            .expanded
            .contains(key)
    );
    assert!(
        app.subagents
            .transcripts
            .child("b")
            .unwrap()
            .expanded
            .contains(key)
    );
    assert!(!app.view.expanded.contains(key));
    app.toggle_tools();
    assert!(
        !app.subagents
            .transcripts
            .child("b")
            .unwrap()
            .expanded
            .contains(key)
    );
    app.toggle_tools();
    assert!(
        app.subagents
            .transcripts
            .child("a")
            .unwrap()
            .expanded
            .contains(key)
    );
}

#[test]
fn repeated_tail_leaves_the_projection_and_unchanged_prefix_alone() {
    let mut cache = SubagentTranscripts::default();
    let history = vec![entry("a", "start"), entry("b", "partial")];
    cache.replace_history("child", history, true, false);
    let first_rev = cache
        .child("child")
        .unwrap()
        .transcript
        .entry_by_id("a")
        .unwrap()
        .rev;
    let tail = vec![entry("b", "finished"), entry("c", "next")];
    assert!(cache.replace_history("child", tail.clone(), false, false));
    let child = cache.child("child").unwrap();
    assert_eq!(child.transcript.entry_by_id("a").unwrap().rev, first_rev);
    assert_eq!(ids(child.history.as_ref().unwrap()), ["a", "b", "c"]);
    let rev = child.transcript.revision();
    assert!(!cache.replace_history("child", tail, false, false));
    assert_eq!(cache.child("child").unwrap().transcript.revision(), rev);
}

#[test]
fn toggling_tools_collapses_the_viewed_children_group_cache() {
    let mut app = agere_tui::app::App::default();
    let effect = json!({
        "id": "e1",
        "type": "effect",
        "detail": {"kind": "shell", "display": {"verb": "Running"}},
        "state": {"status": "completed"},
    });
    app.subagents
        .transcripts
        .replace_history("a", vec![effect], true, false);
    agere_tui::subagents::show_subagent_chat(&mut app, "a");
    {
        let child = app.subagents.transcripts.child_mut("a").unwrap();
        child.transcript_cache.ensure_context(40, 0, false, false);
        child.transcript_cache.store_layout(
            child.transcript.revision(),
            3,
            vec![agere_tui::utils::transcript_cache::LayoutEntry {
                index: 0,
                top: 0,
                height: 1,
                prewrapped: false,
            }],
            None,
            Vec::new(),
        );
    }
    app.toggle_tools();
    app.toggle_tools();
    let child = app.subagents.transcripts.child("a").unwrap();
    assert!(
        child
            .transcript_cache
            .layout(child.transcript.revision())
            .is_none(),
        "a collapse must not keep the cached expanded layout"
    );
}

#[test]
fn clicking_the_composer_takes_focus_from_the_subagent_list() {
    let mut app = agere_tui::app::App::default();
    agere_tui::mouse::register_region(&mut app, Rect::new(0, 10, 40, 3), MouseTarget::Composer);
    app.subagents.list.focused = true;
    send_mouse(&mut app, down(5, 11));
    assert!(!app.subagents.list.focused, "the composer takes focus");
    assert!(app.view.app_focus);
}

#[test]
fn hovering_a_child_group_header_asks_for_the_hand() {
    let mut app = agere_tui::app::App::default();
    app.subagents
        .transcripts
        .replace_history("a", tool_group(), true, false);
    let group_key = app
        .subagents
        .transcripts
        .child("a")
        .unwrap()
        .transcript
        .expandable_ids()
        .into_iter()
        .find(|id| id.starts_with("tool-group:"))
        .expect("the fixture must carry a tool group");
    agere_tui::subagents::show_subagent_chat(&mut app, "a");
    agere_tui::mouse::register_region(&mut app, Rect::new(0, 0, 40, 10), MouseTarget::Transcript);
    app.view.selection_region.area = Rect::new(0, 0, 40, 10);
    app.view.entry_hitmap = vec![(2, 5, None, group_key)];
    app.view.mouse_position = Some((5, 3));
    assert_eq!(
        agere_tui::pointer::shape(&mut app),
        agere_tui::pointer::Shape::Pointer
    );
}

#[test]
fn copying_a_child_view_selection_extracts_the_child_transcript() {
    let mut app = agere_tui::app::App::default();
    app.view
        .transcript
        .add(&stamped(assistant("m1", "main row")).wrapped());
    app.subagents
        .transcripts
        .replace_history("a", vec![entry("c1", "child row")], true, false);
    agere_tui::subagents::show_subagent_chat(&mut app, "a");
    {
        let child = app.subagents.transcripts.child_mut("a").unwrap();
        child.transcript_cache.ensure_context(40, 0, false, false);
        child.transcript_cache.store_layout(
            child.transcript.revision(),
            5,
            vec![agere_tui::utils::transcript_cache::LayoutEntry {
                index: 0,
                top: 0,
                height: 5,
                prewrapped: false,
            }],
            None,
            Vec::new(),
        );
    }
    app.view.selection_region.area = Rect::new(0, 0, 40, 10);
    app.view.selection_region.document = true;
    app.selection.region = Some(agere_tui::app::Selection {
        owner: agere_tui::selection::region::RegionId::Main,
        anchor: (0, 0),
        head: (39, 30),
        pending_copy: false,
        edge_scroll: 0,
        scroll_target: agere_tui::selection::ScrollTarget::Transcript,
        table_cell: None,
        text: String::new(),
    });
    let copied = agere_tui::selection::region::extract_document(&app).unwrap();
    assert!(copied.contains("child row"));
    assert!(!copied.contains("main row"));
}

#[test]
fn retiring_the_ready_row_keeps_later_local_rows() {
    let mut cache = SubagentTranscripts::default();
    let running = child("child", SessionStatus::Running);
    let idle = child("child", SessionStatus::Idle);
    assert!(!cache.announce_transition(&running));
    assert!(cache.announce_transition(&idle));
    cache.append_local_user_message(
        "child",
        "read-only scold",
        agere_tui::subagents::Severity::Error,
    );
    // The child starts a new task: the ready row retires, and the later
    // row must re-render under its shifted positional id, or the next
    // append would overwrite it.
    assert!(!cache.announce_transition(&running));
    cache.append_local_user_message(
        "child",
        "second note",
        agere_tui::subagents::Severity::Error,
    );
    let stored = cache.child("child").unwrap();
    assert_eq!(stored.local_user_messages.len(), 2);
    for id in ["subagent-local-child-0", "subagent-local-child-1"] {
        assert!(stored.transcript.contains(id), "{id} must stay a live row");
    }
    assert_eq!(
        stored
            .transcript
            .entry_raw("subagent-local-child-0")
            .unwrap()
            .pointer("/content/0/text")
            .and_then(Value::as_str),
        Some("read-only scold")
    );
    assert_eq!(
        stored
            .transcript
            .entry_raw("subagent-local-child-1")
            .unwrap()
            .pointer("/content/0/text")
            .and_then(Value::as_str),
        Some("second note")
    );
}

#[test]
fn streaming_updates_do_not_postpone_the_refresh_deadline() {
    let mut app = agere_tui::app::App::default();
    app.subagents.viewed_subagent_id = Some("child".into());
    agere_tui::subagents::schedule_refresh(&mut app);
    let deadline = app
        .subagents
        .refresh_at
        .expect("the first update arms the 50ms sleep");
    assert!(!app.subagents.refresh_requested);
    agere_tui::subagents::schedule_refresh(&mut app);
    assert_eq!(app.subagents.refresh_at, Some(deadline));
    assert!(app.subagents.refresh_requested);
}

#[test]
fn an_in_flight_read_blocks_a_second_until_it_lands() {
    let mut app = agere_tui::app::App::default();
    app.subagents.viewed_subagent_id = Some("child".into());
    app.subagents.refresh_in_flight = true;
    agere_tui::subagents::schedule_refresh(&mut app);
    assert!(
        app.subagents.refresh_at.is_none(),
        "a streaming child must not start a second read over the one in flight"
    );
    assert!(app.subagents.refresh_requested);
    agere_tui::subagents::apply_event(
        &mut app,
        agere_tui::subagents::Event::Fetched {
            session_id: "child".into(),
            history: vec![entry("a", "tail")],
            complete: true,
        },
    );
    assert!(!app.subagents.refresh_in_flight);
    assert!(app.subagents.refresh_at.is_some());
    assert!(!app.subagents.refresh_requested);
    assert_eq!(
        app.subagents
            .transcripts
            .child("child")
            .unwrap()
            .history
            .as_ref()
            .map(Vec::len),
        Some(1)
    );
}

#[test]
fn a_quiet_read_does_not_schedule_another() {
    let mut app = agere_tui::app::App::default();
    app.subagents.viewed_subagent_id = Some("child".into());
    app.subagents.refresh_in_flight = true;
    agere_tui::subagents::apply_event(
        &mut app,
        agere_tui::subagents::Event::Fetched {
            session_id: "child".into(),
            history: vec![],
            complete: true,
        },
    );
    assert!(app.subagents.refresh_at.is_none());
    assert!(!app.subagents.refresh_in_flight);
    assert!(!app.subagents.refresh_requested);
}

#[test]
fn reset_holds_the_drain_until_the_outstanding_read_lands() {
    let mut app = agere_tui::app::App::default();
    app.subagents.viewed_subagent_id = Some("child".into());
    app.subagents.refresh_in_flight = true;
    app.subagents.refresh_requested = true;
    app.subagents.refresh_at = Some(std::time::Instant::now());
    agere_tui::subagents::reset_views(&mut app);
    assert!(app.subagents.refresh_at.is_none());
    assert!(!app.subagents.refresh_requested);
    assert!(app.subagents.refresh_in_flight);
    app.subagents.viewed_subagent_id = Some("child".into());
    agere_tui::subagents::schedule_refresh(&mut app);
    assert!(
        app.subagents.refresh_at.is_none(),
        "the late read still owns the drain"
    );
}

#[test]
fn eviction_drops_the_evicted_children_parked_state() {
    use agere_tui::subagents::child::MAX_CACHED_SUBAGENT_TRANSCRIPTS;
    let mut transcripts = SubagentTranscripts::default();
    transcripts.scroll_offsets.insert(None, 3);
    for number in 0..=(MAX_CACHED_SUBAGENT_TRANSCRIPTS) {
        let session_id = format!("child-{number}");
        transcripts.prepare(&session_id);
        transcripts.remember_instruction(json!({"sessionId": session_id, "text": "go"}));
        transcripts
            .scroll_offsets
            .insert(Some(session_id.clone()), 7);
    }
    assert_eq!(transcripts.len(), MAX_CACHED_SUBAGENT_TRANSCRIPTS);
    assert!(
        !transcripts.parent_instructions.contains_key("child-0"),
        "the evicted child's parent instruction is dropped with it"
    );
    assert!(
        !transcripts
            .scroll_offsets
            .contains_key(&Some("child-0".into())),
        "the evicted child's parked scroll offset is dropped with it"
    );
    assert!(
        transcripts
            .parent_instructions
            .contains_key(&format!("child-{MAX_CACHED_SUBAGENT_TRANSCRIPTS}")),
        "the newest child keeps its instruction"
    );
    assert!(
        transcripts.child("child-0").is_none(),
        "the cache itself evicted the oldest child"
    );
    assert_eq!(
        transcripts.scroll_offsets.get(&None),
        Some(&3),
        "the main conversation's parked offset survives child evictions"
    );
}

#[test]
fn incremental_reconcile_preserves_live_effect_and_local_order() {
    let mut transcripts = SubagentTranscripts::default();
    let initial_effect = json!({
        "id": "acp-tool-t1-c1",
        "sessionId": "child",
        "turnId": "t1",
        "createdAt": 1_787_593_260_000u64,
        "updatedAt": 1_787_593_260_000u64,
        "generationStatus": "in_progress",
        "type": "effect",
        "title": "git log",
        "detail": {
            "kind": "shell",
            "toolName": "shell",
            "input": {"command": "git log"},
            "display": {
                "summary": "git log",
                "verb": "Running",
                "message": "git log",
                "settledVerb": "Ran",
                "settledMessage": "git log",
                "statusText": "Running git log"
            }
        },
        "state": {"status": "running", "outputText": "line 1\n"}
    });
    transcripts.replace_history("child", vec![initial_effect.clone()], false, false);
    transcripts
        .child_mut("child")
        .unwrap()
        .transcript
        .set_active_turn(Some("t1".into()));
    transcripts.append_local_user_message("child", "first note", Severity::Info);
    transcripts.append_local_user_message("child", "second note", Severity::Info);

    let updated_effect = json!({
        "id": "acp-tool-t1-c1",
        "sessionId": "child",
        "turnId": "t1",
        "createdAt": 1_787_593_260_000u64,
        "updatedAt": 1_787_593_260_500u64,
        "generationStatus": "in_progress",
        "type": "effect",
        "title": "git log",
        "detail": initial_effect["detail"],
        "state": {"status": "running", "outputText": "line 1\nline 2\n"}
    });
    let added_msg = entry("a1", "Done inspecting.");
    assert!(transcripts.replace_history("child", vec![updated_effect, added_msg], false, false));

    let child = transcripts.child("child").unwrap();
    let effect = child.transcript.entry_by_id("acp-tool-t1-c1").unwrap();
    assert_eq!(effect.stream_delta, Some("line 2\n"));
    let all_ids: Vec<&str> = child
        .transcript
        .lines_from(0)
        .map(|entry| entry.id)
        .collect();
    assert_eq!(
        all_ids,
        [
            "acp-tool-t1-c1",
            "a1",
            "subagent-local-child-0",
            "subagent-local-child-1"
        ]
    );
}

#[test]
fn a_late_instruction_in_the_retained_prefix_is_not_duplicated() {
    let mut cache = SubagentTranscripts::default();
    let history = vec![
        entry("old", "first"),
        user_entry("next", "continue", "turn_start"),
        entry("last", "done"),
    ];
    cache.replace_history("child", history, true, false);
    assert!(!cache.replace_history("child", vec![entry("last", "done")], false, false));
    assert!(cache.replace_history("child", vec![entry("last", "updated")], false, false));
    assert_eq!(
        ids(cache.child("child").unwrap().history.as_ref().unwrap()),
        ["old", "next", "last"]
    );
}
