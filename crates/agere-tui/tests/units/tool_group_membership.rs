//! Which runs fold into a tool group, and how its header counts calls and distinct files.

use agere_tui::transcript::Transcript;
use serde_json::{Value, json};

use crate::common::entries::{self, assistant, user};
use crate::support::live;

fn effect(id: &str, state: &str) -> Value {
    effect_of_kind(id, state, Some("shell"))
}

fn effect_of_kind(id: &str, state: &str, kind: Option<&str>) -> Value {
    json!({"id": id, "type": "effect", "detail": {"kind": kind}, "state": {"status": state}})
}

fn reasoning(id: &str) -> Value {
    entries::reasoning(id, "thinking").json()
}

#[test]
fn a_single_call_stays_ungrouped() {
    let transcript = live(&[
        effect("e1", "completed"),
        user("m1", "hi").json(),
        effect("e2", "completed"),
        effect("e3", "completed"),
    ]);
    assert!(transcript.entry(0).unwrap().group.is_none());
    assert_eq!(
        transcript.expandable_ids(),
        vec!["tool-group:e2".to_owned()]
    );
}

#[test]
fn a_second_call_groups_the_first() {
    let mut transcript = live(&[effect("e1", "running")]);
    assert!(transcript.entry(0).unwrap().group.is_none());
    transcript.add(&json!({"entry": effect("e2", "running")}));
    let group = transcript.entry(0).unwrap().group.expect("groups");
    assert!(group.first);
    assert_eq!(group.running, vec![("shell", 2)]);
}

/// Only painted rows count: a hidden thinking node leaves its call alone.
#[test]
fn a_call_groups_with_reasoning_only_while_reasoning_shows() {
    let mut transcript = live(&[reasoning("r1"), effect("e1", "completed")]);
    assert!(transcript.entry(1).unwrap().group.is_none());
    transcript.set_show_reasoning(true);
    let group = transcript.entry(1).unwrap().group.expect("groups");
    assert!(group.reasoning);
    let header = transcript.entry(0).unwrap().group.expect("groups");
    assert_eq!(header.kinds, vec![("shell", 1)]);
}

/// Hiding thinking drops a reasoning-only run entirely but keeps the calls of a mixed one.
#[test]
fn hiding_reasoning_removes_reasoning_only_runs_and_keeps_calls() {
    let mut transcript = live(&[
        reasoning("r1"),
        reasoning("r2"),
        assistant("m1", "separator").json(),
        reasoning("r3"),
        effect("e1", "completed"),
    ]);
    let ids = |transcript: &Transcript| -> Vec<String> {
        transcript.lines().map(|line| line.id.to_owned()).collect()
    };
    transcript.set_show_reasoning(true);
    assert_eq!(ids(&transcript), ["r1", "r2", "m1", "r3", "e1"]);
    let reasoning_only = transcript.group_of("r1").expect("groups");
    assert!(reasoning_only.reasoning && reasoning_only.kinds.is_empty());
    assert!(transcript.group_of("e1").expect("groups").reasoning);

    transcript.set_show_reasoning(false);
    assert_eq!(ids(&transcript), ["m1", "e1"]);
    assert!(transcript.group_of("r1").is_none());
    assert!(transcript.group_of("e1").is_none());
}

#[test]
fn unknown_and_missing_kinds_count_as_one_tool_label() {
    let transcript = live(&[
        effect_of_kind("e1", "completed", Some("cron")),
        effect_of_kind("e2", "completed", Some("scratchpad")),
        effect_of_kind("e3", "completed", None),
    ]);
    let group = transcript.group_of("e1").expect("groups");
    assert_eq!(group.kinds, vec![("tool", 3)]);
    assert_eq!(group.label(), "Called 3 tools");
}

#[test]
fn uncategorized_kinds_fold_with_the_categorized_call_after_them() {
    let transcript = live(&[
        effect_of_kind("e1", "completed", Some("tool")),
        effect_of_kind("e2", "completed", Some("file_read")),
        effect_of_kind("e3", "completed", Some("tool")),
        effect_of_kind("e4", "completed", Some("shell")),
        effect_of_kind("e5", "completed", Some("todo")),
    ]);
    let read = transcript.group_of("e1").expect("groups");
    assert_eq!(read.label(), "Called 1 tool, read 1 file");
    assert_eq!(read.key, "tool-group:e1");
    let shell = transcript.group_of("e3").expect("groups");
    assert_eq!(
        shell.label(),
        "Called 1 tool, ran 1 command, updated todos 1 time"
    );
    assert_eq!(shell.key, "tool-group:e3");
}

#[test]
fn kinds_sharing_a_verb_merge_into_one_segment() {
    let transcript = live(&[
        effect_of_kind("e1", "completed", Some("tool")),
        effect_of_kind("e2", "completed", Some("connector")),
        effect_of_kind("e3", "completed", Some("file_read")),
    ]);
    assert_eq!(
        transcript.group_of("e1").expect("groups").label(),
        "Called 2 tools, read 1 file"
    );
    let searches = live(&[
        effect_of_kind("s1", "completed", Some("file_search")),
        effect_of_kind("s2", "completed", Some("file_read")),
        effect_of_kind("s3", "running", Some("file_read")),
    ]);
    assert_eq!(
        searches.group_of("s1").expect("groups").label(),
        "Reading 1 file, ran 1 search, read 1 file"
    );
}

/// A live group counts each call as running until it settles, next to the settled calls of its kind.
#[test]
fn a_live_group_counts_running_calls_apart_from_settled_ones() {
    let mut transcript = live(&[effect_of_kind("e1", "running", Some("tool"))]);
    transcript.add(&json!({"entry": effect_of_kind("e2", "running", Some("tool"))}));
    let label = |transcript: &Transcript| transcript.group_of("e1").expect("groups").label();
    assert_eq!(label(&transcript), "Calling 2 tools");

    transcript.add(&json!({"entry": effect_of_kind("e1", "completed", Some("tool"))}));
    assert_eq!(label(&transcript), "Calling 1 tool, called 1 tool");

    transcript.add(&json!({"entry": effect_of_kind("e3", "running", Some("tool"))}));
    transcript.add(&json!({"entry": effect_of_kind("e4", "running", Some("shell"))}));
    assert_eq!(
        label(&transcript),
        "Calling 2 tools, running 1 command, called 1 tool"
    );

    transcript.add(&json!({"entry": effect_of_kind("e2", "completed", Some("tool"))}));
    transcript.add(&json!({"entry": effect_of_kind("e3", "completed", Some("tool"))}));
    assert_eq!(label(&transcript), "Running 1 command, called 3 tools");
}

/// A running command after settled ones reads `Running 1 command, ran 2 commands`.
#[test]
fn a_running_command_reads_apart_from_settled_commands() {
    let transcript = live(&[
        effect_of_kind("e1", "completed", Some("shell")),
        effect_of_kind("e2", "completed", Some("shell")),
        effect_of_kind("e3", "running", Some("shell")),
    ]);
    let label = transcript.group_of("e1").expect("groups").label();
    assert_eq!(label, "Running 1 command, ran 2 commands");
}

/// A call of another activity never folds into a command's group, running or settled.
#[test]
fn a_running_search_reads_apart_from_a_settled_command() {
    let transcript = live(&[
        effect_of_kind("e1", "completed", Some("shell")),
        effect_of_kind("e2", "running", Some("file_search")),
        effect_of_kind("e3", "running", Some("file_read")),
    ]);
    assert!(transcript.group_of("e1").is_none());
    assert_eq!(
        transcript.group_of("e2").expect("groups").label(),
        "Running 1 search, reading 1 file"
    );
}

/// A running subagent keeps its own group: it can run for minutes.
#[test]
fn a_running_subagent_does_not_fold_into_settled_commands() {
    let transcript = live(&[
        effect_of_kind("e1", "completed", Some("shell")),
        effect_of_kind("e2", "completed", Some("shell")),
        effect_of_kind("e3", "running", Some("subagent")),
    ]);
    assert_eq!(
        transcript.group_of("e1").expect("groups").label(),
        "Ran 2 commands"
    );
    assert!(transcript.group_of("e3").is_none());
}

/// A finalized group reads as settled even when a call never reported its verdict.
#[test]
fn a_finalized_group_reads_as_settled() {
    let mut transcript = live(&[
        effect_of_kind("e1", "running", Some("tool")),
        effect_of_kind("e2", "completed", Some("tool")),
    ]);
    transcript.finalize_tool_group();
    assert_eq!(
        transcript.group_of("e1").expect("groups").label(),
        "Called 2 tools"
    );
}

/// A steer below a group leaves it live while its call runs and the turn does, then settled.
#[test]
fn a_steer_keeps_a_running_call_live_until_it_settles() {
    let mut transcript = split_while_running(user("s1", "also check the docs").json());
    assert!(!finalized(&transcript));

    transcript.add(&json!({"entry": in_turn(effect("e2", "completed"), "t1")}));
    assert!(finalized(&transcript));
}

/// A turn that ends, or is interrupted, with the call still running settles the split group.
#[test]
fn a_split_group_settles_when_its_turn_stops_running() {
    let mut transcript = split_while_running(user("s1", "also check the docs").json());
    transcript.set_active_turn(None);
    assert!(finalized(&transcript));
}

/// A reply splits a group like a steer does: its running call still keeps it live.
#[test]
fn a_reply_keeps_a_running_call_live_too() {
    let transcript = split_while_running(assistant("m1", "still building").json());
    assert!(!finalized(&transcript));
}

/// A call left running by an earlier turn never keeps its group live.
#[test]
fn a_call_of_another_turn_does_not_keep_a_split_group_live() {
    let mut transcript = split_while_running(user("s1", "next").json());
    transcript.set_active_turn(Some("t2".to_owned()));
    assert!(finalized(&transcript));
}

fn in_turn(mut entry: Value, turn: &str) -> Value {
    entry["turnId"] = json!(turn);
    entry
}

/// Turn `t1` runs `e1` (settled) and `e2` (running), then `row` splits them off the tail.
fn split_while_running(row: Value) -> Transcript {
    let mut transcript = live(&[
        in_turn(effect("e1", "completed"), "t1"),
        in_turn(effect("e2", "running"), "t1"),
    ]);
    transcript.set_active_turn(Some("t1".to_owned()));
    transcript.add(&json!({"entry": in_turn(row, "t1")}));
    transcript
}

fn finalized(transcript: &Transcript) -> bool {
    transcript.group_of("e1").expect("groups").finalized
}

fn tool_call(id: &str, state: &str, tool_name: &str) -> Value {
    json!({"id": id, "type": "effect",
           "detail": {"kind": "tool", "toolName": tool_name},
           "state": {"status": state}})
}

/// A running wait is hidden: the waiting status line says it. A sleep runs
/// inside its program, so it stays a visible call.
#[test]
fn a_running_wait_is_hidden_until_it_settles_and_a_sleep_stays_visible() {
    let mut transcript = live(&[
        effect_of_kind("e1", "completed", Some("subagent")),
        effect_of_kind("e2", "completed", Some("subagent")),
        tool_call("e3", "running", "self.wait"),
    ]);
    let ids = |transcript: &Transcript| -> Vec<String> {
        transcript.lines().map(|line| line.id.to_owned()).collect()
    };
    assert_eq!(ids(&transcript), ["e1", "e2"]);
    assert_eq!(
        transcript.group_of("e1").expect("groups").label(),
        "Ran 2 subagents"
    );

    transcript.add(&json!({"entry": tool_call("e3", "completed", "self.wait")}));
    assert_eq!(ids(&transcript), ["e1", "e2", "e3"]);
    assert_eq!(
        transcript.group_of("e1").expect("groups").label(),
        "Ran 2 subagents, waited for background work"
    );

    let transcript = live(&[
        effect_of_kind("e1", "running", Some("tool")),
        tool_call("e2", "running", "self.sleep"),
    ]);
    assert_eq!(ids(&transcript), ["e1", "e2"]);
    assert_eq!(
        transcript.group_of("e1").expect("groups").label(),
        "Calling 2 tools"
    );
}

/// A settled wait reads as what the agent did; a sleep counts as an ordinary call.
#[test]
fn a_settled_wait_reads_as_waiting_and_a_sleep_as_a_call() {
    let transcript = live(&[
        tool_call("e1", "completed", "self.wait"),
        tool_call("e2", "completed", "self.sleep"),
        effect_of_kind("e3", "completed", Some("tool")),
    ]);
    assert_eq!(
        transcript.group_of("e1").expect("groups").label(),
        "Waited for background work, called 2 tools"
    );
}

fn file_call(id: &str, kind: &str, path: Option<&str>) -> Value {
    let mut call = effect_of_kind(id, "completed", Some(kind));
    call["detail"]["input"] = json!(path.map(|path| json!({"filePath": path})));
    call
}

#[test]
fn file_kinds_count_distinct_paths() {
    let transcript = live(&[
        file_call("e1", "file_read", Some("a.py")),
        file_call("e2", "file_read", Some("b.py")),
        file_call("e3", "file_read", Some("a.py")),
        file_call("e4", "file_read", None),
        file_call("e5", "file_read", None),
    ]);
    let group = transcript.group_of("e1").expect("groups");
    assert_eq!(group.kinds, vec![("file_read", 4)]);
    assert_eq!(group.label(), "Read 4 files");
}

#[test]
fn file_calls_without_a_path_count_each_call() {
    let transcript = live(&[
        file_call("e1", "file_read", None),
        file_call("e2", "file_read", None),
        file_call("e3", "file_read", Some("a.py")),
        file_call("e4", "file_read", Some("a.py")),
    ]);
    let group = transcript.group_of("e1").expect("groups");
    assert_eq!(group.label(), "Read 3 files");
}

#[test]
fn assistant_text_still_splits_call_rounds() {
    let transcript = live(&[
        effect("e1", "completed"),
        effect("e2", "completed"),
        assistant("m1", "Working on it.").json(),
        effect("e3", "completed"),
        effect("e4", "completed"),
    ]);
    assert_eq!(
        transcript.expandable_ids(),
        vec!["tool-group:e1".to_owned(), "tool-group:e3".to_owned()]
    );
}

#[test]
fn cancelled_and_skipped_calls_do_not_count_as_ran() {
    let shell_msg = |id: &str, status: &str, msg: &str| {
        json!({
            "id": id, "type": "effect",
            "detail": {"kind": "shell", "display": {"verb": "Ran", "message": msg}},
            "state": {"status": status},
        })
    };
    let only_cancelled = live(&[
        shell_msg("c1", "cancelled", "rm -rf tmp"),
        shell_msg("c2", "cancelled", "rm -rf out"),
    ]);
    assert_eq!(
        only_cancelled.group_of("c1").unwrap().label(),
        "Cancelled 2"
    );

    let mixed = live(&[
        shell_msg("s1", "completed", "cargo check"),
        shell_msg("s2", "skipped", "cargo publish"),
    ]);
    assert_eq!(
        mixed.group_of("s1").unwrap().label(),
        "Ran 1 command, 1 skipped"
    );
}

#[test]
fn folded_group_counts_a_later_success_and_keeps_the_failure_tally() {
    let shell = |id: &str, status: &str, msg: &str| {
        json!({
            "id": id, "type": "effect",
            "detail": {"kind": "shell", "display": {"verb": "Ran", "message": msg}},
            "state": {"status": status},
        })
    };
    let transcript = live(&[
        shell("e1", "failed", "cargo test -p auth"),
        shell("e2", "completed", "cargo fmt"),
    ]);
    let group = transcript.group_of("e1").unwrap();
    assert_eq!(group.failed, 1);
    assert_eq!(group.completed_summary(), "Ran 2 shell commands");
    assert_eq!(group.terse_summary(), "Ran 2");
}

#[test]
fn single_edited_file_surfaces_its_disambiguated_name_unless_failed() {
    let transcript = live(&[
        file_call("r1", "file_read", Some("src/auth.rs")),
        file_call("e1", "file_edit", Some("src/auth.rs")),
        file_call("e2", "file_edit", Some("src/auth.rs")),
        effect("c1", "completed"),
    ]);
    assert!(
        transcript.group_of("r1").is_none(),
        "a lone read groups with nothing"
    );
    assert_eq!(
        transcript.group_of("e1").unwrap().edited_target,
        Some((false, "auth.rs".to_owned()))
    );

    let two_files = live(&[
        file_call("e1", "file_edit", Some("a/mod.rs")),
        file_call("e2", "file_edit", Some("b/mod.rs")),
    ]);
    assert_eq!(two_files.group_of("e1").unwrap().edited_target, None);

    let cjk = live(&[
        file_call("e1", "file_edit", Some("文档/鉴权说明.md")),
        file_call("e2", "file_write", Some("文档/鉴权说明.md")),
    ]);
    assert_eq!(
        cjk.group_of("e1").unwrap().edited_target,
        Some((false, "鉴权说明.md".to_owned()))
    );

    let mut failed_edit = file_call("e2", "file_edit", Some("src/auth.rs"));
    failed_edit["state"]["status"] = json!("failed");
    let with_failure = live(&[
        file_call("e1", "file_edit", Some("src/auth.rs")),
        failed_edit,
    ]);
    assert_eq!(with_failure.group_of("e1").unwrap().edited_target, None);
    // A failed command is another group's business: the edit keeps its name.
    let failed_command = live(&[
        file_call("e1", "file_edit", Some("src/auth.rs")),
        file_call("e2", "file_edit", Some("src/auth.rs")),
        effect("c1", "completed"),
        effect("c2", "failed"),
    ]);
    assert_eq!(
        failed_command.group_of("e1").unwrap().edited_target,
        Some((false, "auth.rs".to_owned()))
    );
}

#[test]
fn silent_parallel_shell_keeps_earlier_output_preview() {
    let mut app = agere_tui::app::App::default();
    app.set_status(agere_tui::app::Status::Generating {
        since: agere_tui::clock::now(),
    });
    app.set_active_turn(Some("t1".to_owned()));
    let shell = |id: &str, out: &str| {
        json!({
            "id": id, "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
            "detail": {"kind": "shell", "display": {"verb": "Running", "message": id}},
            "state": {"status": "running", "outputText": out},
        })
    };
    app.view
        .transcript
        .add(&json!({"entry": shell("job-0", "worker zero: 52/100\n")}));
    app.view
        .transcript
        .add(&json!({"entry": shell("job-1", "")}));
    let screen = crate::support::rows(&crate::support::render(80, 24, |frame| {
        agere_tui::ui::draw(&mut app, frame)
    }))
    .join("\n");
    assert!(screen.contains("job-0"), "{screen}");
    assert!(screen.contains("worker zero: 52/100"), "{screen}");
    assert!(screen.contains("job-1"), "{screen}");
}

#[test]
fn neutral_rows_join_the_following_activity_even_when_layout_starts_mid_group() {
    let mut transcript = live(&[
        effect("cmd", "completed"),
        reasoning("before"),
        effect_of_kind("read", "completed", Some("file_read")),
        reasoning("after"),
    ]);
    transcript.set_show_reasoning(true);
    assert!(transcript.group_of("cmd").is_none());
    for index in 1..4 {
        let row = transcript.lines_from(index).next().unwrap();
        let group = row.group.unwrap();
        assert_eq!(group.key, "tool-group:read");
        assert_eq!(group.first, index == 1);
        assert_eq!(group.last, index == 3);
    }
}

#[test]
fn expanding_a_live_lone_shell_carries_into_its_later_group() {
    let mut transcript = Transcript::default();
    transcript.set_active_turn(Some("t1".to_owned()));
    let shell = |id: &str| {
        json!({
            "id": id, "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
            "detail": {"kind": "shell", "display": {"verb": "Running", "message": id}},
            "state": {"status": "running", "outputText": "one log\n"},
        })
    };
    transcript.add(&json!({"entry": shell("e1")}));
    assert!(transcript.group_of("e1").is_none());
    let mut expanded = std::collections::HashSet::new();
    assert_eq!(transcript.toggle_fold(&mut expanded, "e1"), Some(true));
    assert!(expanded.contains("e1"));
    assert!(expanded.contains("tool-group:e1"));
    transcript.add(&json!({"entry": shell("e2")}));
    assert_eq!(transcript.group_of("e1").unwrap().key, "tool-group:e1");
    assert!(expanded.contains("tool-group:e1"));
}

#[test]
fn opening_failures_fold_expands_only_the_last_failed_member() {
    let shell = |id: &str, status: &str, out: &str| {
        json!({
            "id": id, "type": "effect",
            "detail": {"kind": "shell", "display": {"verb": "Ran", "message": id}},
            "state": {"status": status, "outputText": out, "errorMessage": out},
        })
    };
    let transcript = live(&[
        shell("e1", "completed", "ok"),
        shell("e2", "failed", "first err"),
        shell("e3", "completed", "ok"),
        json!({"id": "n1", "type": "notice", "detail": {"kind": "session_title_updated", "title": "renamed"}}),
        shell("e4", "failed", "last err"),
    ]);
    let mut expanded = std::collections::HashSet::new();
    assert_eq!(
        transcript.toggle_fold(&mut expanded, "tool-group-failures:e1"),
        Some(true)
    );
    assert!(expanded.contains("tool-group-failures:e1"));
    assert!(expanded.contains("e4"));
    assert!(!expanded.contains("e2"));
    assert!(!expanded.contains("body:e4"));
}

#[test]
fn toggling_a_group_clears_only_its_own_preview_pins() {
    let transcript = live(&[
        effect("a", "completed"),
        effect("b", "completed"),
        assistant("text", "done").json(),
        effect("c", "completed"),
        effect("d", "completed"),
    ]);
    for key in ["tool-group:a", "tool-group-failures:a"] {
        let mut expanded = std::collections::HashSet::from(
            ["b", "open-preview:b", "d", "open-preview:d"].map(str::to_owned),
        );
        assert_eq!(transcript.toggle_fold(&mut expanded, key), Some(true));
        assert!(!expanded.contains("open-preview:b"));
        assert!(expanded.contains("b"));
        expanded.insert("open-preview:b".to_owned());
        assert_eq!(transcript.toggle_fold(&mut expanded, key), Some(false));
        assert!(!expanded.contains("open-preview:b"));
        assert!(expanded.contains("open-preview:d"));
    }
}

#[test]
fn lone_failed_shell_keeps_ellipsized_title_at_exact_width_budget() {
    let mut app = agere_tui::app::App::default();
    let title = "cargo test -p agere-tui --test units long_case_name";
    app.view.transcript.add(&json!({
        "entry": {
            "id": "f1", "type": "effect",
            "detail": {"kind": "shell", "display": {"verb": "Ran", "message": title}},
            "state": {"status": "failed", "errorMessage": "boom"},
        }
    }));
    let screen = crate::support::rows(&crate::support::render(40, 12, |frame| {
        agere_tui::ui::draw(&mut app, frame)
    }))
    .join("\n");
    assert!(screen.contains("⏵ Ran cargo test"), "{screen}");
    assert!(screen.contains("1 failed"), "{screen}");
    assert!(!screen.contains("Ran 1 · 1 failed"), "{screen}");
}

#[test]
fn settled_shell_expiry_invalidates_cached_layout_height() {
    let mut app = agere_tui::app::App::default();
    app.set_status(agere_tui::app::Status::Generating {
        since: agere_tui::clock::now(),
    });
    app.set_active_turn(Some("t1".to_owned()));
    let cmd = json!({
        "id": "c1", "type": "effect", "turnId": "t1", "generationStatus": "completed",
        "detail": {"kind": "shell", "display": {"verb": "Ran", "message": "grep foo bar"}},
        "state": {"status": "completed", "outputText": "l1\nl2\nl3\nl4\nl5\nl6\n"},
    });
    let read = json!({
        "id": "r1", "type": "effect", "turnId": "t1", "generationStatus": "completed",
        "detail": {"kind": "file_read", "display": {"verb": "Read", "message": "10 lines from a.rs"}},
        "state": {"status": "completed", "output": {"content": "line\n"}},
    });
    // Render while `c1` holds a multi-line live preview at `transcript.revision() == c1.rev`.
    app.view.transcript.add(&json!({"entry": cmd}));
    let _ = crate::support::render(80, 24, |frame| agere_tui::ui::draw(&mut app, frame));
    // Adding `r1` replaces `c1`'s hold so `c1.live` becomes `None` without changing `c1.rev`.
    app.view.transcript.add(&json!({"entry": read}));
    let screen = crate::support::rows(&crate::support::render(80, 24, |frame| {
        agere_tui::ui::draw(&mut app, frame)
    }))
    .join("\n");
    let lines: Vec<&str> = screen.lines().collect();
    let cmd_row = lines
        .iter()
        .position(|line| line.contains("Ran grep foo bar"))
        .unwrap();
    let read_row = lines
        .iter()
        .position(|line| line.contains("10 lines from a.rs"))
        .unwrap();
    assert_eq!(
        read_row,
        cmd_row + 2,
        "no phantom blank rows from stale cached height:\n{screen}"
    );
    // Adding `r2` groups `r1` and `r2` into a settled Read group directly under `c1`.
    let read2 = json!({
        "id": "r2", "type": "effect", "turnId": "t1", "generationStatus": "completed",
        "detail": {"kind": "file_read", "input": {"filePath": "b.rs"}},
        "state": {"status": "completed", "output": {"content": "line\n"}},
    });
    app.view.transcript.add(&json!({"entry": read2}));
    let screen = crate::support::rows(&crate::support::render(80, 24, |frame| {
        agere_tui::ui::draw(&mut app, frame)
    }))
    .join("\n");
    let lines: Vec<&str> = screen.lines().collect();
    let cmd_row = lines
        .iter()
        .position(|line| line.contains("Ran grep foo bar"))
        .unwrap();
    let group_row = lines
        .iter()
        .position(|line| line.contains("Read 2 files"))
        .unwrap();
    assert_eq!(
        group_row,
        cmd_row + 1,
        "consecutive tool groups pack without extra blank rows:\n{screen}"
    );
}

#[test]
fn fast_finished_shell_holds_as_one_row_when_next_shell_starts() {
    let mut app = agere_tui::app::App::default();
    app.set_status(agere_tui::app::Status::Generating {
        since: agere_tui::clock::now(),
    });
    app.set_active_turn(Some("t1".to_owned()));
    let done = json!({
        "id": "c1", "type": "effect", "turnId": "t1", "generationStatus": "completed",
        "detail": {"kind": "shell", "display": {"verb": "Ran", "message": "git status"}},
        "state": {"status": "completed", "outputText": "clean\n"},
    });
    let next = json!({
        "id": "c2", "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
        "detail": {"kind": "shell", "display": {"verb": "Running", "message": "cargo check"}},
        "state": {"status": "running", "outputText": "Checking agere\n"},
    });
    app.view.transcript.add(&json!({"entry": done}));
    app.view.transcript.add(&json!({"entry": next}));
    let screen = crate::support::rows(&crate::support::render(80, 24, |frame| {
        agere_tui::ui::draw(&mut app, frame)
    }))
    .join("\n");
    assert!(screen.contains("git status"), "{screen}");
    assert!(!screen.contains("clean"), "{screen}");
    assert!(screen.contains("cargo check"), "{screen}");
    assert!(screen.contains("Checking agere"), "{screen}");
}

#[test]
fn search_highlight_aligns_on_packed_consecutive_tool_group() {
    let mut app = agere_tui::app::App::default();
    let entries = [
        file_call("r1", "file_read", Some("a.rs")),
        file_call("r2", "file_read", Some("b.rs")),
        json!({
            "id": "s1", "type": "effect",
            "detail": {"kind": "shell", "display": {"verb": "Ran", "message": "needle-cmd"}},
            "state": {"status": "completed", "outputText": "ok"},
        }),
        json!({
            "id": "s2", "type": "effect",
            "detail": {"kind": "shell", "display": {"verb": "Ran", "message": "other-cmd"}},
            "state": {"status": "completed", "outputText": "ok"},
        }),
    ];
    for entry in entries {
        app.view.transcript.add(&json!({"entry": entry}));
    }
    agere_tui::transcript_search::command(&mut app, "needle-cmd");
    let buf = crate::support::render(80, 24, |frame| agere_tui::ui::draw(&mut app, frame));
    let lines = crate::support::rows(&buf);
    let hit_row = lines
        .iter()
        .position(|line| line.contains("needle-cmd"))
        .expect("matched command visible") as u16;
    let col = lines[hit_row as usize].find("needle-cmd").unwrap() as u16;
    assert!(
        buf[(col, hit_row)]
            .modifier
            .contains(ratatui::style::Modifier::REVERSED),
        "active hit should be reversed on row {hit_row}, col {col}:\n{}",
        lines.join("\n")
    );
    let header_row = lines
        .iter()
        .position(|line| line.contains("⏷ Ran 2 commands"))
        .expect("group header visible") as u16;
    assert!(
        !buf[(0, header_row)]
            .modifier
            .contains(ratatui::style::Modifier::REVERSED),
        "group header must not receive the member highlight"
    );
}

#[test]
fn overflow_drops_held_finished_tool_without_counting_it_as_more_running() {
    let mut app = agere_tui::app::App::default();
    app.set_status(agere_tui::app::Status::Generating {
        since: agere_tui::clock::now(),
    });
    app.set_active_turn(Some("t1".to_owned()));
    // At frame height 18 (transcript height 12), tool_limit = (12 / 3).clamp(2, 10) = 4.
    let done = json!({
        "id": "done", "type": "effect", "turnId": "t1", "generationStatus": "completed",
        "detail": {"kind": "shell", "display": {"verb": "Ran", "message": "done-cmd"}},
        "state": {"status": "completed", "outputText": "ok\n"},
    });
    app.view.transcript.add(&json!({"entry": done}));
    for n in 0..3 {
        let out = if n == 0 { "live\n" } else { "" };
        app.view.transcript.add(&json!({"entry": {
            "id": format!("j{n}"), "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
            "detail": {"kind": "shell", "display": {"verb": "Running", "message": format!("job-{n}")}},
            "state": {"status": "running", "outputText": out},
        }}));
    }
    let screen = crate::support::rows(&crate::support::render(80, 18, |frame| {
        agere_tui::ui::draw(&mut app, frame)
    }))
    .join("\n");
    assert!(screen.contains("job-0"), "{screen}");
    assert!(screen.contains("job-1"), "{screen}");
    assert!(screen.contains("job-2"), "{screen}");
    assert!(
        !screen.contains("more running"),
        "held finished row must not trigger +N more running:\n{screen}"
    );
    // Add 2 more running tools (5 running + 1 held finished at limit 4, 1 owner output => 2 shown, 3 running hidden).
    for n in 3..5 {
        app.view.transcript.add(&json!({"entry": {
            "id": format!("j{n}"), "type": "effect", "turnId": "t1", "generationStatus": "in_progress",
            "detail": {"kind": "shell", "display": {"verb": "Running", "message": format!("job-{n}")}},
            "state": {"status": "running", "outputText": ""},
        }}));
    }
    let screen = crate::support::rows(&crate::support::render(80, 18, |frame| {
        agere_tui::ui::draw(&mut app, frame)
    }))
    .join("\n");
    assert!(
        screen.contains("+3 more running"),
        "only hidden running tools should be counted:\n{screen}"
    );
}

#[test]
fn selection_across_open_packed_tool_group_keeps_header_and_strips_borders() {
    let mut app = agere_tui::app::App::default();
    let entries = [
        file_call("r1", "file_read", Some("a.rs")),
        file_call("r2", "file_read", Some("b.rs")),
        json!({
            "id": "s1", "type": "effect",
            "detail": {"kind": "shell", "display": {"verb": "Ran", "message": "cmd-one"}},
            "state": {"status": "completed", "outputText": "ok"},
        }),
        json!({
            "id": "s2", "type": "effect",
            "detail": {"kind": "shell", "display": {"verb": "Ran", "message": "cmd-two"}},
            "state": {"status": "completed", "outputText": "ok"},
        }),
    ];
    for entry in entries {
        app.view.transcript.add(&json!({"entry": entry}));
    }
    app.view.expanded.insert("tool-group:s1".to_owned());
    let buf = crate::support::render(80, 24, |frame| agere_tui::ui::draw(&mut app, frame));
    let lines = crate::support::rows(&buf);
    let header_y = lines
        .iter()
        .position(|line| line.contains("⏷ Ran 2 commands"))
        .expect("open shell group header") as u16;
    let last_y = lines
        .iter()
        .position(|line| line.contains("cmd-two"))
        .expect("second command") as u16;
    agere_tui::selection::press(&mut app, (0, header_y));
    agere_tui::selection::drag(&mut app, (40, last_y));
    let _ = agere_tui::selection::release(&mut app);
    let _ = crate::support::render(80, 24, |frame| agere_tui::ui::draw(&mut app, frame));
    let text = app
        .selection
        .region
        .as_ref()
        .expect("selection")
        .text
        .clone();
    assert!(
        text.contains("Ran 2 commands"),
        "header must not lose leading columns:\n{text}"
    );
    assert!(
        !text.contains("│ "),
        "member rail border must be stripped:\n{text}"
    );
    assert!(
        !text.contains("└ "),
        "closing rail border must be stripped:\n{text}"
    );
    assert!(text.contains("cmd-one"), "{text}");
    assert!(text.contains("cmd-two"), "{text}");
}

#[test]
fn reexpanding_failed_file_preview_clears_failures_fold_key() {
    let failed_edit = json!({
        "id": "ed1", "type": "effect",
        "detail": {"kind": "file_edit", "input": {"filePath": "a.rs"}},
        "state": {"status": "failed", "errorMessage": "mismatch"},
    });
    let ok_edit = json!({
        "id": "ed2", "type": "effect",
        "detail": {"kind": "file_edit", "input": {"filePath": "b.rs"}},
        "state": {"status": "completed", "output": {"diff": "+x"}},
    });
    let transcript = live(&[failed_edit, ok_edit]);
    let mut expanded = std::collections::HashSet::new();
    assert_eq!(
        transcript.toggle_fold(&mut expanded, "tool-group-failures:ed1"),
        Some(true)
    );
    assert!(expanded.contains("tool-group-failures:ed1"));
    assert_eq!(transcript.toggle_fold(&mut expanded, "ed1"), Some(false));
    assert_eq!(transcript.toggle_fold(&mut expanded, "ed1"), Some(true));
    assert!(expanded.contains("tool-group:ed1"));
    assert!(!expanded.contains("tool-group-failures:ed1"));
    assert_eq!(
        transcript.toggle_fold(&mut expanded, "tool-group:ed1"),
        Some(false)
    );
    assert!(!expanded.contains("tool-group:ed1"));
    assert!(!expanded.contains("tool-group-failures:ed1"));
}

#[test]
fn non_shell_completed_without_terminal_status_counts_as_no_result() {
    let read = json!({
        "id": "r1", "type": "effect", "generationStatus": "completed",
        "detail": {"kind": "file_read"},
        "state": {"status": "running"},
    });
    let read2 = json!({
        "id": "r2", "type": "effect", "generationStatus": "completed",
        "detail": {"kind": "file_read"},
        "state": {"status": "completed", "display": {"success": true}},
    });
    let transcript = live(&[read, read2]);
    let group = transcript.group_of("r1").expect("groups");
    assert_eq!(group.missing, 1);
    assert_eq!(group.label(), "Read 1 file, 1 no result");
}

#[test]
fn local_non_historical_groupable_entry_splits_groups_symmetrically() {
    let mut local_hook = effect_of_kind("h1", "completed", Some("shell"));
    local_hook["local"] = json!(true);
    let transcript = live(&[
        effect("e1", "completed"),
        effect("e2", "completed"),
        local_hook,
        effect("e3", "completed"),
    ]);
    let g1 = transcript.group_of("e1").expect("first group");
    assert_eq!(g1.key, "tool-group:e1");
    assert_eq!(g1.kinds, vec![("shell", 2)]);
    assert!(transcript.group_of("h1").is_none());
    assert!(transcript.group_of("e3").is_none());
}
