//! Rounded popup breathing dots, stable rail height, hit padding, and click drift tolerance.

use agere_tui::app::{App, Status};
use agere_tui::event_loop::tick_spin;
use agere_tui::rail::{self, Item};
use agere_tui::server::{PublicChildSession, SessionStatus};
use agere_tui::subagents;
use agere_tui::todo_tracker::{TodoItem, TodoStatus};
use agere_tui::ui::{pulse, rail::badges, theme};
use agere_tui::{background_work, tasks_panel};
use crossterm::event::{MouseButton, MouseEventKind};
use serde_json::json;

use crate::support::{mouse, redraw, row, send_mouse, stub};

fn seed_tasks(app: &mut App, count: usize) {
    app.session.background_tasks = (0..count)
        .map(|index| {
            let command = format!("task-{index:02}");
            serde_json::from_value(json!({
                "processId": command, "command": command, "status": "running",
            }))
            .unwrap()
        })
        .collect();
}

fn seed_todos(app: &mut App, count: usize) {
    let todos = (0..count)
        .map(|index| TodoItem {
            id: index.to_string(),
            content: format!("todo {index}"),
            status: if index == 0 {
                TodoStatus::InProgress
            } else {
                TodoStatus::Pending
            },
        })
        .collect();
    app.todo_tracker.record(todos);
}

#[test]
fn breathing_style_modulates_over_cycle_and_keeps_contrast() {
    let bg = theme::background();
    for color in [
        theme::text_accent(),
        theme::warning(),
        theme::success(),
        theme::primary(),
    ] {
        let peak = pulse::breathing(0, color, bg, false);
        let trough = pulse::breathing(9, color, bg, false);
        assert_ne!(peak.fg, Some(bg));
        assert_ne!(trough.fg, Some(bg));
        assert!(peak.fg != trough.fg || peak.add_modifier != trough.add_modifier);
    }
    let hi_peak = pulse::row_breathing(0, theme::success(), true);
    let hi_trough = pulse::row_breathing(9, theme::success(), true);
    assert_eq!(hi_peak.bg, Some(theme::block_cursor_bg()));
    assert_ne!(hi_peak.fg, Some(theme::block_cursor_bg()));
    assert!(hi_peak.fg != hi_trough.fg || hi_peak.add_modifier != hi_trough.add_modifier);
}

#[test]
fn switching_rail_windows_keeps_stable_rail_row_until_closed() {
    let mut app = App::default();
    seed_tasks(&mut app, 2);
    seed_todos(&mut app, 3);
    app.subagents.replace_child_session(PublicChildSession {
        id: "child-1".into(),
        status: SessionStatus::Running,
        ..Default::default()
    });
    subagents::refresh(&mut app);

    rail::open(&mut app, &stub(), Item::Tasks);
    redraw(&mut app);
    let rail_y = app.rail.area.y;

    rail::open(&mut app, &stub(), Item::Plan);
    redraw(&mut app);
    assert_eq!(app.rail.area.y, rail_y);

    rail::open(&mut app, &stub(), Item::Agents);
    redraw(&mut app);
    assert_eq!(app.rail.area.y, rail_y);

    subagents::leave_list(&mut app);
    assert_eq!(app.rail.locked_rows, 0);

    rail::open(&mut app, &stub(), Item::Tasks);
    redraw(&mut app);
    assert!(app.rail.locked_rows > 0);
    rail::close_window(&mut app);
    assert_eq!(app.rail.locked_rows, 0);
}

#[test]
fn micro_drag_drift_on_tasks_and_subagents_still_clicks() {
    let mut app = App::default();
    seed_tasks(&mut app, 3);
    rail::open(&mut app, &stub(), Item::Tasks);
    redraw(&mut app);
    let row = app.tasks_panel.list.rows_of(1).next().expect("task row");
    send_mouse(
        &mut app,
        mouse(MouseEventKind::Down(MouseButton::Left), row.x + 4, row.y),
    );
    send_mouse(
        &mut app,
        mouse(MouseEventKind::Drag(MouseButton::Left), row.x + 6, row.y),
    );
    send_mouse(
        &mut app,
        mouse(MouseEventKind::Up(MouseButton::Left), row.x + 6, row.y),
    );
    assert_eq!(app.tasks_panel.list.selected(), 1);

    app.subagents.replace_child_session(PublicChildSession {
        id: "child-1".into(),
        status: SessionStatus::Running,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    rail::open(&mut app, &stub(), Item::Agents);
    redraw(&mut app);
    let child = app
        .subagents
        .list
        .options
        .rows_of(1)
        .next()
        .expect("child row");
    send_mouse(
        &mut app,
        mouse(
            MouseEventKind::Down(MouseButton::Left),
            child.x + 4,
            child.y,
        ),
    );
    send_mouse(
        &mut app,
        mouse(
            MouseEventKind::Drag(MouseButton::Left),
            child.x + 6,
            child.y,
        ),
    );
    send_mouse(
        &mut app,
        mouse(MouseEventKind::Up(MouseButton::Left), child.x + 6, child.y),
    );
    assert_eq!(app.subagents.viewed_subagent_id.as_deref(), Some("child-1"));
}

#[test]
fn rail_hit_padding_and_hover_width_freeze() {
    let mut app = App::default();
    seed_tasks(&mut app, 2);
    seed_todos(&mut app, 2);
    redraw(&mut app);
    assert!(app.rail.hits.len() >= 2);
    let (item, x, w) = app.rail.hits[0];
    let y = app.rail.area.y;
    assert_eq!(rail::item_at(&app, x.saturating_sub(1), y), Some(item));
    assert_eq!(rail::item_at(&app, x + w, y), Some(item));
    assert_eq!(rail::item_at(&app, x + w + 1, y), None);

    assert!(app.rail.hint_painted);
    send_mouse(&mut app, mouse(MouseEventKind::Moved, x, y));
    crate::support::click(&mut app, x, y);
    for _ in 0..2 {
        redraw(&mut app);
        assert!(!app.rail.hint_painted);
        assert_eq!(app.rail.hits[0], (item, x, w));
    }
}

#[test]
fn task_count_changes_keep_the_hovered_plan_clickable() {
    let mut app = App::default();
    app.set_status(Status::Ready);
    seed_tasks(&mut app, 1);
    seed_todos(&mut app, 1);
    rail::enter(&mut app);
    rail::leave(&mut app);
    redraw(&mut app);
    let hits = app.rail.hits.clone();
    let (Item::Plan, x, w) = hits[1] else {
        panic!("missing plan")
    };
    let y = app.rail.area.y;
    send_mouse(&mut app, mouse(MouseEventKind::Moved, x + w - 1, y));
    for n in [2, 10, 1, 2] {
        seed_tasks(&mut app, n);
        let frame = redraw(&mut app);
        assert_eq!(app.rail.hits, hits);
        assert_eq!(rail::hovered(&app), Some(Item::Plan));
        assert!(row(&frame, y).contains(&format!("● {n}")));
    }
    crate::support::click(&mut app, x + w - 1, y);
    assert_eq!(rail::open_item(&app), Some(Item::Plan));
    redraw(&mut app);
    redraw(&mut app);
    assert_eq!(app.rail.hits[0].2, hits[0].2 + 1);
}

#[test]
fn hidden_subagents_do_not_schedule_frames() {
    let mut app = App::default();
    app.set_status(Status::Ready);
    app.subagents.replace_child_session(PublicChildSession {
        id: "background".into(),
        status: SessionStatus::Running,
        ..Default::default()
    });
    for visible in [false, true, false] {
        app.subagents.status_list_enabled = visible;
        subagents::refresh(&mut app);
        assert_eq!(tick_spin(&mut app), visible);
    }
    assert_eq!(app.view.pulse_frame, 1);
}

#[test]
fn interrupting_main_turn_stops_todo_breathing_everywhere() {
    let mut app = App::default();
    seed_todos(&mut app, 2);
    app.set_status(Status::Generating {
        since: agere_tui::clock::now(),
    });
    assert!(app.main_running());
    assert!(tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 1);

    app.set_status(Status::Ready);
    assert!(!app.main_running());
    assert!(!tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 1);

    let chip = row(&crate::support::rail(&mut app, 40), 0);
    assert!(chip.contains("▪ 0/2"), "{chip:?}");
    assert!(!chip.contains(pulse::GLYPH), "{chip:?}");

    rail::open(&mut app, &stub(), Item::Plan);
    app.todo_sidebar.open = true;
    let buf = redraw(&mut app);
    let screen: Vec<String> = (0..buf.area.height).map(|y| row(&buf, y)).collect();
    assert!(
        screen.iter().any(|line| line.contains("▪ todo 0")),
        "{screen:?}"
    );
    assert!(
        screen.iter().any(|line| line.contains("○ todo 1")),
        "{screen:?}"
    );
    assert!(
        !screen.iter().any(|line| line.contains("● todo 0")),
        "{screen:?}"
    );
}

#[test]
fn independent_subagent_breathes_until_stop_requested() {
    let mut app = App::default();
    app.set_status(Status::Ready);
    let child = PublicChildSession {
        id: "child-1".into(),
        name: "explore-1".into(),
        agent_type: "explore".into(),
        status: SessionStatus::Running,
        active_turn_id: Some("turn-1".into()),
        ..Default::default()
    };
    app.subagents.replace_child_session(child);
    subagents::refresh(&mut app);

    assert!(rail::agent_counts(&app).0 == 1);
    assert!(tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 1);

    rail::open(&mut app, &stub(), Item::Agents);
    let buf = redraw(&mut app);
    let screen: Vec<String> = (0..buf.area.height).map(|y| row(&buf, y)).collect();
    assert!(
        screen.iter().any(|line| line.contains("● 1 agent")),
        "{screen:?}"
    );
    assert!(
        screen
            .iter()
            .any(|line| line.contains("○ Main conversation")),
        "{screen:?}"
    );
    assert!(
        screen
            .iter()
            .any(|line| line.contains("● Explore (Explore 1)")),
        "{screen:?}"
    );

    app.subagents
        .stop_requested
        .insert("child-1".into(), "turn-1".into());
    assert_eq!(rail::agent_counts(&app).0, 0);
    assert!(!tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 1);

    let buf = redraw(&mut app);
    let screen: Vec<String> = (0..buf.area.height).map(|y| row(&buf, y)).collect();
    assert!(
        screen.iter().any(|line| line.contains("○ 1 agent")),
        "{screen:?}"
    );
    assert!(
        screen
            .iter()
            .any(|line| line.contains("▪ Explore (Explore 1) [stopping]")),
        "{screen:?}"
    );
}

#[test]
fn todo_chip_aggregates_terminal_states() {
    let mut app = App::default();
    app.set_status(Status::Ready);

    // Pending only -> ≡
    app.todo_tracker.record(vec![TodoItem {
        id: "1".into(),
        content: "p".into(),
        status: TodoStatus::Pending,
    }]);
    assert_eq!(badges::todo_chip_badge(&app).0, "≡");

    // Interrupted InProgress -> ▪
    seed_todos(&mut app, 2);
    assert_eq!(badges::todo_chip_badge(&app).0, "▪");

    // All completed (ignoring cancelled) -> ✓
    app.todo_tracker.record(vec![
        TodoItem {
            id: "1".into(),
            content: "done".into(),
            status: TodoStatus::Completed,
        },
        TodoItem {
            id: "2".into(),
            content: "drop".into(),
            status: TodoStatus::Cancelled,
        },
    ]);
    assert_eq!(badges::todo_chip_badge(&app).0, "✓");

    // All cancelled -> −
    app.todo_tracker.record(vec![TodoItem {
        id: "1".into(),
        content: "drop".into(),
        status: TodoStatus::Cancelled,
    }]);
    assert_eq!(badges::todo_chip_badge(&app).0, "−");
}

#[test]
fn agent_chip_and_rows_prioritize_terminal_states() {
    let mut app = App::default();
    app.set_status(Status::Ready);
    app.subagents.replace_child_session(PublicChildSession {
        id: "c-stopped".into(),
        name: "build-1".into(),
        agent_type: "build".into(),
        status: SessionStatus::Running,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    app.subagents.replace_child_session(PublicChildSession {
        id: "c-stopped".into(),
        name: "build-1".into(),
        agent_type: "build".into(),
        status: SessionStatus::Archived,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    assert_eq!(badges::agent_chip_badge(&app).0, "○");

    app.subagents.replace_child_session(PublicChildSession {
        id: "c-ready".into(),
        name: "plan-1".into(),
        agent_type: "plan".into(),
        status: SessionStatus::Idle,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    assert_eq!(badges::agent_chip_badge(&app).0, "✓");

    app.subagents.replace_child_session(PublicChildSession {
        id: "c-failed".into(),
        name: "test-1".into(),
        agent_type: "test".into(),
        status: SessionStatus::Failed,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    assert_eq!(badges::agent_chip_badge(&app).0, "×");

    app.subagents.replace_child_session(PublicChildSession {
        id: "c-blocked".into(),
        name: "review-1".into(),
        agent_type: "review".into(),
        status: SessionStatus::Blocked,
        ..Default::default()
    });
    app.subagents.replace_child_session(PublicChildSession {
        id: "c-stopped".into(),
        name: "build-1".into(),
        agent_type: "build".into(),
        status: SessionStatus::Running,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    app.subagents.replace_child_session(PublicChildSession {
        id: "c-stopped".into(),
        name: "build-1".into(),
        agent_type: "build".into(),
        status: SessionStatus::Archived,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    assert_eq!(badges::agent_chip_badge(&app).0, "◆");

    rail::open(&mut app, &stub(), Item::Agents);
    let buf = redraw(&mut app);
    let screen: Vec<String> = (0..buf.area.height).map(|y| row(&buf, y)).collect();
    assert!(
        screen
            .iter()
            .any(|line| line.contains("◆ Review (Review 1) [blocked]")),
        "{screen:?}"
    );
    assert!(
        screen
            .iter()
            .any(|line| line.contains("× Test (Test 1) [failed]")),
        "{screen:?}"
    );
    assert!(
        screen
            .iter()
            .any(|line| line.contains("✓ Plan (Plan 1) [ready]")),
        "{screen:?}"
    );
    assert!(
        screen
            .iter()
            .any(|line| line.contains("○ Build (Build 1) [stopped]")),
        "{screen:?}"
    );
}

#[test]
fn output_follows_snapshots_without_counting_finished_tasks() {
    for (status, title) in [
        ("failed", "× cargo build failed"),
        ("completed", "✓ cargo build completed"),
        ("stopped", "○ cargo build ended"),
        ("exited", "○ cargo build ended"),
    ] {
        let mut app = App::default();
        app.set_status(Status::Ready);
        let snapshot = |app: &mut App, processes| {
            let state = serde_json::from_value(json!({
                "eventId": 1, "session": {"id":"s"}, "backgroundProcesses":processes,
            }))
            .unwrap();
            background_work::adopt_state(app, &state);
        };
        let task =
            |status: &str| json!({"processId":"p", "command":"cargo build", "status":status});
        snapshot(&mut app, json!([task("running")]));
        rail::open(&mut app, &stub(), Item::Tasks);
        tasks_panel::show_output(&mut app, &stub());
        assert_eq!(tasks_panel::shown_index(&app), Some(0));
        let other = json!({"processId":"other","command":"other","status":"running"});
        snapshot(&mut app, json!([other, task(status)]));
        assert_eq!(app.session.background_tasks.len(), 1);
        assert_eq!(
            app.session.wait_target.as_deref(),
            Some("1 background task")
        );
        assert_eq!(tasks_panel::shown_index(&app), None);
        assert!(
            crate::support::rows(&redraw(&mut app))
                .join("\n")
                .contains(title)
        );
        snapshot(&mut app, json!([]));
        assert!(!rail::items(&app).contains(&Item::Tasks));
        assert!(!tick_spin(&mut app));
        let screen = crate::support::rows(&redraw(&mut app)).join("\n");
        assert!(screen.contains(title), "{screen}");
        assert!(!screen.contains("s stop"));
    }
}

#[test]
fn server_closed_or_failed_stops_all_breathing_indicators() {
    for close in [true, false] {
        let mut app = App::default();
        app.set_status(Status::Generating {
            since: agere_tui::clock::now(),
        });
        seed_todos(&mut app, 1);
        seed_tasks(&mut app, 1);
        app.goal.goal = Some(
            serde_json::from_value(json!({
                "goalId": "goal-1", "revision": 1, "objectiveRevision": 1,
                "objective": "Ship it", "status": "active", "tokenBudget": 50000,
                "tokensUsed": 12500, "timeUsedSeconds": 240,
            }))
            .unwrap(),
        );
        app.subagents.replace_child_session(PublicChildSession {
            id: "child-1".into(),
            status: SessionStatus::Running,
            active_turn_id: Some("turn-1".into()),
            ..Default::default()
        });
        subagents::refresh(&mut app);

        assert!(tick_spin(&mut app));
        if close {
            app.server_closed = true;
        } else {
            app.set_status(Status::Failed);
        }
        assert!(!app.backend_alive());
        assert!(!app.main_running());
        assert_eq!(rail::agent_counts(&app).0, 0);
        assert!(subagents::stop::hints(&app).is_empty());
        subagents::stop::key(&mut app, &stub(), 'a');
        assert!(app.subagents.stop_requested.is_empty());
        rail::open(&mut app, &stub(), Item::Tasks);
        tasks_panel::show_output(&mut app, &stub());
        assert!(app.tasks_panel.shown().is_none());
        let screen = crate::support::rows(&redraw(&mut app)).join("\n");
        assert!(!screen.contains("s stop"));
        assert!(!screen.contains("Enter view"));
        let chip = row(&crate::support::rail(&mut app, 80), 0);
        assert!(!chip.contains(pulse::GLYPH), "{chip:?}");
        assert!(!tick_spin(&mut app));
        assert_eq!(
            badges::goal_badge(&app, agere_tui::server::GoalStatus::Active).0,
            "▪"
        );
    }
}
