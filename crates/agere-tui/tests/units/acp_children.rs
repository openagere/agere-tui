//! The ACP entry's data half: which children run in an adapter, and which one
//! the entry opens.

use agere_tui::server::{PublicChildSession, SessionStatus};
use agere_tui::subagents::Subagents;

fn child(id: &str, execution: Option<&str>, status: SessionStatus) -> PublicChildSession {
    PublicChildSession {
        id: id.into(),
        execution_kind: execution.map(str::to_owned),
        status,
        ..Default::default()
    }
}

fn with(children: Vec<PublicChildSession>) -> Subagents {
    let mut subagents = Subagents::default();
    for child in children {
        subagents.replace_child_session(child);
    }
    subagents
}

#[test]
fn only_children_in_an_external_adapter_count_as_acp() {
    let subagents = with(vec![
        child("model", None, SessionStatus::Running),
        child("acp", Some("acp"), SessionStatus::Running),
    ]);

    assert_eq!(subagents.acp_count(), 1);
    assert_eq!(
        subagents
            .acp_children()
            .map(|child| child.id.as_str())
            .collect::<Vec<_>>(),
        ["acp"]
    );
}

#[test]
fn the_acp_entry_opens_the_child_that_waits_for_the_user_first() {
    let subagents = with(vec![
        child("running", Some("acp"), SessionStatus::Running),
        child("waiting", Some("acp"), SessionStatus::Blocked),
        child("idle", Some("acp"), SessionStatus::Idle),
    ]);

    assert_eq!(
        subagents.acp_target().map(|child| child.id.as_str()),
        Some("waiting")
    );
}

#[test]
fn the_acp_entry_keeps_the_viewed_child_and_otherwise_takes_the_newest() {
    let mut subagents = with(vec![
        child("first", Some("acp"), SessionStatus::Idle),
        child("second", Some("acp"), SessionStatus::Idle),
    ]);
    assert_eq!(
        subagents.acp_target().map(|child| child.id.as_str()),
        Some("second")
    );

    subagents.viewed_subagent_id = Some("first".into());
    assert_eq!(
        subagents.acp_target().map(|child| child.id.as_str()),
        Some("first")
    );

    subagents.viewed_subagent_id = Some("model".into());
    assert_eq!(
        subagents.acp_target().map(|child| child.id.as_str()),
        Some("second")
    );
}

#[test]
fn acp_child_transition_uses_acp_done_and_failed_messages() {
    use agere_tui::subagents::{ACP_DONE_MESSAGE, READY_MESSAGE, SubagentTranscripts};

    let mut transcripts = SubagentTranscripts::default();
    let mut acp = child("acp-1", Some("acp"), SessionStatus::Running);
    assert!(!transcripts.announce_transition(&acp));
    acp.status = SessionStatus::Idle;
    assert!(transcripts.announce_transition(&acp));
    let messages = &transcripts.child("acp-1").unwrap().local_user_messages;
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].0, ACP_DONE_MESSAGE);
    assert_ne!(messages[0].0, READY_MESSAGE);

    let mut acp_fail = child("acp-2", Some("acp"), SessionStatus::Running);
    transcripts.announce_transition(&acp_fail);
    acp_fail.status = SessionStatus::Failed;
    acp_fail.failure = Some("adapter error".into());
    assert!(transcripts.announce_transition(&acp_fail));
    let fail_messages = &transcripts.child("acp-2").unwrap().local_user_messages;
    assert!(
        fail_messages[0]
            .0
            .contains("This ACP run failed: adapter error")
    );
    assert!(fail_messages[0].0.contains("retry the command"));
}

#[test]
fn main_loading_line_matches_normal_turns_when_acp_is_active() {
    use agere_tui::app::App;
    use agere_tui::server::ChildProgress;
    use agere_tui::ui;

    use crate::support::wired::generating;
    use crate::support::{render, rows};

    let mut app = App::default();
    app.set_status(generating());
    app.subagents.replace_child_session(PublicChildSession {
        id: "acp-1".into(),
        name: "agy-1".into(),
        agent_type: "agy:agy".into(),
        execution_kind: Some("acp".into()),
        provider_label: Some("AGY".into()),
        purpose: Some("plan".into()),
        status: SessionStatus::Running,
        progress: Some(ChildProgress {
            completed_steps: 1,
            total_steps: 3,
            running_tools: 2,
            failed_tools: 0,
            tools: Vec::new(),
        }),
        ..Default::default()
    });
    let screen = rows(&render(140, 12, |frame| ui::draw(&mut app, frame))).join("\n");
    assert!(!screen.contains("AGY · plan"), "{screen}");
}

#[test]
fn acp_rail_item_opens_list_box_without_tool_rows() {
    use agere_tui::app::App;
    use agere_tui::rail::{self, Item};
    use agere_tui::server::{ChildProgress, ChildToolActivity, ChildToolKind, ChildToolStatus};
    use agere_tui::ui;

    use crate::support::{render, rows};

    let mut app = App::default();
    app.subagents.replace_child_session(PublicChildSession {
        id: "acp-1".into(),
        name: "agy-1".into(),
        execution_kind: Some("acp".into()),
        provider_label: Some("AGY".into()),
        purpose: Some("plan".into()),
        status: SessionStatus::Running,
        progress: Some(ChildProgress {
            completed_steps: 1,
            total_steps: 3,
            running_tools: 1,
            failed_tools: 1,
            tools: vec![ChildToolActivity {
                number: 1,
                kind: ChildToolKind::Search,
                status: ChildToolStatus::Failed,
            }],
        }),
        ..Default::default()
    });
    agere_tui::subagents::refresh(&mut app);
    assert!(agere_tui::subagents::focus_acp(&mut app));
    assert!(app.subagents.list.focused);
    assert!(app.subagents.viewed_subagent_id.is_none());
    assert_eq!(rail::open_item(&app), Some(Item::Acp));

    let screen = rows(&render(120, 14, |frame| ui::draw(&mut app, frame))).join("\n");
    assert!(screen.contains("ACP 1 running"), "{screen}");
    assert!(screen.contains("Main conversation"), "{screen}");
    assert!(screen.contains("AGY (plan) [running]"), "{screen}");
    assert!(!screen.contains("#1 Search"), "{screen}");
    assert!(!screen.contains("0 tokens"), "{screen}");
}

fn permission_entry(id: &str, question: &str, answer: &str, context: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "sessionId": "root",
        "turnId": "t1",
        "toolCallId": format!("perm-{id}"),
        "createdAt": 1_787_593_260_000u64,
        "updatedAt": 1_787_593_261_000u64,
        "generationStatus": "completed",
        "type": "effect",
        "title": "ask_user_question",
        "detail": {
            "kind": "user_question",
            "toolName": "ui.ask_user_question",
            "input": {
                "questions": [{
                    "header": "AGY · Allow",
                    "question": question,
                    "context": context,
                    "hideOther": true,
                    "options": [
                        {"label": "Allow once"},
                        {"label": "Allow all for this session"},
                        {"label": "Deny"}
                    ]
                }]
            },
            "display": {
                "summary": "Asked",
                "verb": "Asked",
                "message": question
            }
        },
        "state": {
            "status": "completed",
            "output": {
                "answers": [{"question": question, "answer": answer}],
                "cancelled": false
            },
            "display": {
                "success": true,
                "verb": "Answered",
                "message": answer
            }
        }
    })
}

#[test]
fn acp_permission_rows_show_target_collapse_and_group_into_approvals() {
    use std::collections::HashSet;

    use agere_tui::server::HistoryEntry;
    use agere_tui::transcript::{Transcript, groups_with_tools};

    let p1 = permission_entry(
        "1",
        "Allow AGY to run `git log -n 10 --oneline`?",
        "Allow once",
        "Tool: execute\nCommand: git log -n 10 --oneline",
    );
    let p2 = permission_entry(
        "2",
        "Allow AGY to run `rg TODO agere`?",
        "Allow all for this session",
        "Tool: execute\nCommand: rg TODO agere",
    );
    let ordinary = serde_json::json!({
        "id": "q-normal",
        "sessionId": "root",
        "turnId": "t1",
        "toolCallId": "call-normal",
        "createdAt": 1_787_593_262_000u64,
        "updatedAt": 1_787_593_262_000u64,
        "generationStatus": "completed",
        "type": "effect",
        "detail": {
            "kind": "user_question",
            "toolName": "ui.ask_user_question",
            "input": {
                "questions": [{
                    "header": "Approach",
                    "question": "Pick one?",
                    "options": [{"label": "A"}, {"label": "B"}]
                }]
            }
        },
        "state": {
            "status": "completed",
            "output": {
                "answers": [{"question": "Pick one?", "answer": "A"}],
                "cancelled": false
            }
        }
    });

    let typed_p1 = HistoryEntry::from_value(&p1);
    assert!(groups_with_tools(&typed_p1));
    let HistoryEntry::Effect(effect) = &typed_p1 else {
        panic!("expected effect");
    };
    assert!(effect.is_permission_question());
    let (verb, message, _) = effect.summary();
    assert_eq!(verb, "Answered");
    assert_eq!(message, "AGY · `git log -n 10 --oneline` → Allow once");

    let typed_ordinary = HistoryEntry::from_value(&ordinary);
    assert!(!groups_with_tools(&typed_ordinary));

    let mut transcript = Transcript::default();
    transcript.add(&serde_json::json!({
        "entry": {
            "id": "u1",
            "sessionId": "root",
            "turnId": "t1",
            "createdAt": 1_787_593_259_000u64,
            "updatedAt": 1_787_593_259_000u64,
            "generationStatus": "completed",
            "type": "message",
            "role": "user",
            "content": [{"type": "text", "text": "/agy inspect"}]
        }
    }));
    transcript.add(&serde_json::json!({"entry": p1}));
    transcript.add(&serde_json::json!({"entry": p2}));
    transcript.add(&serde_json::json!({"entry": ordinary}));
    transcript.add(&serde_json::json!({
        "entry": {
            "id": "a1",
            "sessionId": "root",
            "turnId": "t1",
            "createdAt": 1_787_593_263_000u64,
            "updatedAt": 1_787_593_263_000u64,
            "generationStatus": "completed",
            "type": "message",
            "role": "assistant",
            "content": [{"type": "text", "text": "Done."}]
        }
    }));

    let empty = HashSet::new();
    let first = transcript.lines_from(0).find(|e| e.id == "1").unwrap();
    assert!(
        !first.is_open(&empty),
        "permission approval defaults collapsed"
    );
    let group = first.group.as_ref().expect("approvals should group");
    assert_eq!(group.completed_summary(), "Answered 2 approvals");
    let normal = transcript
        .lines_from(0)
        .find(|e| e.id == "q-normal")
        .unwrap();
    assert!(
        normal.is_open(&empty),
        "ordinary question defaults unfolded"
    );
    let details = transcript.turn_details(0, false);
    assert_eq!(
        details.len(),
        1,
        "ordinary question splits Worked for, approvals stay inside"
    );
    assert_eq!(details[0].tools, 2);
}

#[test]
fn acp_task_approval_simple_prompt_collapses_and_expands_policy_context() {
    use std::collections::HashSet;

    use agere_tui::server::HistoryEntry;
    use agere_tui::transcript::{Transcript, groups_with_tools};

    let task_entry = serde_json::json!({
        "id": "task-1",
        "sessionId": "root",
        "turnId": "t1",
        "toolCallId": "perm-task-1",
        "createdAt": 1_787_593_260_000u64,
        "updatedAt": 1_787_593_261_000u64,
        "generationStatus": "completed",
        "type": "effect",
        "title": "ask_user_question",
        "detail": {
            "kind": "user_question",
            "toolName": "ui.ask_user_question",
            "input": {
                "questions": [{
                    "header": "AGY · Allow",
                    "question": "Allow AGY to run `jq . data.json`?",
                    "context": "Approval policy: ask\nTool: execute\nTarget: jq . data.json",
                    "hideOther": true,
                    "options": [
                        {"label": "Allow once"},
                        {"label": "Allow for this task"},
                        {"label": "Deny"}
                    ]
                }]
            },
            "display": {
                "summary": "Asked",
                "verb": "Asked",
                "message": "Allow AGY to run `jq . data.json`?"
            }
        },
        "state": {
            "status": "completed",
            "output": {
                "answers": [{
                    "question": "Allow AGY to run `jq . data.json`?",
                    "answer": "Allow for this task"
                }],
                "cancelled": false
            },
            "display": {
                "success": true,
                "verb": "Answered",
                "message": "Allow for this task"
            }
        }
    });

    let typed = HistoryEntry::from_value(&task_entry);
    assert!(groups_with_tools(&typed));
    let HistoryEntry::Effect(effect) = &typed else {
        panic!("expected effect");
    };
    assert!(effect.is_permission_question());
    let (verb, message, _) = effect.summary();
    assert_eq!(verb, "Answered");
    assert_eq!(message, "AGY · `jq . data.json` → Allow for this task");
    let body = effect.body();
    assert!(
        body.iter().any(|line| line.text == "Approval policy: ask"),
        "{body:?}"
    );
    assert!(
        body.iter().any(|line| line.text == "→ Allow for this task"),
        "{body:?}"
    );

    let second = permission_entry(
        "task-2",
        "Allow AGY to fetch `https://example.org/docs`?",
        "Allow for this task",
        "Approval policy: ask\nTool: fetch\nTarget: https://example.org/docs",
    );
    let mut transcript = Transcript::default();
    transcript.add(&serde_json::json!({
        "entry": {
            "id": "u1",
            "sessionId": "root",
            "turnId": "t1",
            "createdAt": 1_787_593_259_000u64,
            "updatedAt": 1_787_593_259_000u64,
            "generationStatus": "completed",
            "type": "message",
            "role": "user",
            "content": [{"type": "text", "text": "/agy inspect"}]
        }
    }));
    transcript.add(&serde_json::json!({"entry": task_entry}));
    transcript.add(&serde_json::json!({"entry": second}));
    transcript.add(&serde_json::json!({
        "entry": {
            "id": "a1",
            "sessionId": "root",
            "turnId": "t1",
            "createdAt": 1_787_593_263_000u64,
            "updatedAt": 1_787_593_263_000u64,
            "generationStatus": "completed",
            "type": "message",
            "role": "assistant",
            "content": [{"type": "text", "text": "Done."}]
        }
    }));

    let empty = HashSet::new();
    let first = transcript.lines_from(0).find(|e| e.id == "task-1").unwrap();
    assert!(!first.is_open(&empty), "task approval defaults collapsed");
    let group = first.group.as_ref().expect("task approvals should group");
    assert_eq!(group.completed_summary(), "Answered 2 approvals");
}
