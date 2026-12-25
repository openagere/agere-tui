//! Rounded popup breathing dots, stable rail height, hit padding, and click drift tolerance.

use agere_tui::app::{App, Status};
use agere_tui::event_loop::tick_spin;
use agere_tui::rail::{self, Item};
use agere_tui::server::{PublicChildSession, SessionStatus};
use agere_tui::subagents;
use agere_tui::todo_tracker::{TodoItem, TodoStatus};
use agere_tui::ui::{pulse, theme};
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

    let items = rail::items(&app);
    let natural = agere_tui::ui::rail::width_beside(&app, 80, 0);
    let frozen = natural + 3;
    app.rail.frozen_width = Some((80, items, frozen));
    assert_eq!(agere_tui::ui::rail::width_beside(&app, 80, 0), natural);

    app.view.mouse_position = Some((app.rail.area.x, y));
    assert_eq!(agere_tui::ui::rail::width_beside(&app, 80, 0), frozen);
}

#[test]
fn interrupting_main_turn_stops_todo_breathing_everywhere() {
    let mut app = App::default();
    seed_todos(&mut app, 2);
    app.set_status(Status::Generating {
        since: agere_tui::clock::now(),
    });
    assert!(pulse::todo_active(&app));
    assert!(tick_spin(&mut app));
    assert_eq!(app.view.pulse_frame, 1);

    app.set_status(Status::Ready);
    assert!(!pulse::todo_active(&app));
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

    assert!(pulse::running_agents(&app) == 1);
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
        .insert(("child-1".into(), "turn-1".into()));
    assert_eq!(pulse::running_agents(&app), 0);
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
    assert_eq!(pulse::todo_chip_badge(&app).0, "≡");

    // Interrupted InProgress -> ▪
    seed_todos(&mut app, 2);
    assert_eq!(pulse::todo_chip_badge(&app).0, "▪");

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
    assert_eq!(pulse::todo_chip_badge(&app).0, "✓");

    // All cancelled -> −
    app.todo_tracker.record(vec![TodoItem {
        id: "1".into(),
        content: "drop".into(),
        status: TodoStatus::Cancelled,
    }]);
    assert_eq!(pulse::todo_chip_badge(&app).0, "−");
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
    assert_eq!(pulse::agent_chip_badge(&app).0, "○");

    app.subagents.replace_child_session(PublicChildSession {
        id: "c-ready".into(),
        name: "plan-1".into(),
        agent_type: "plan".into(),
        status: SessionStatus::Idle,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    assert_eq!(pulse::agent_chip_badge(&app).0, "✓");

    app.subagents.replace_child_session(PublicChildSession {
        id: "c-failed".into(),
        name: "test-1".into(),
        agent_type: "test".into(),
        status: SessionStatus::Failed,
        ..Default::default()
    });
    subagents::refresh(&mut app);
    assert_eq!(pulse::agent_chip_badge(&app).0, "×");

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
    assert_eq!(pulse::agent_chip_badge(&app).0, "◆");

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
fn task_chip_list_and_title_show_failed_and_completed_states() {
    let mut app = App::default();
    app.set_status(Status::Ready);
    app.session.background_tasks = vec![
        serde_json::from_value(json!({
            "processId": "p1", "command": "cargo build", "status": "completed",
        }))
        .unwrap(),
    ];
    assert_eq!(pulse::task_chip_badge(&app).0, "✓");
    agere_tui::tasks_panel::show_output(&mut app, &stub());
    let title: String = agere_tui::ui::tasks_window::title(&app, 40)
        .into_iter()
        .map(|span| span.content.into_owned())
        .collect();
    assert!(title.starts_with("✓ "), "{title:?}");
    assert!(title.ends_with(" completed"), "{title:?}");

    app.session.background_tasks.push(
        serde_json::from_value(json!({
            "processId": "p2", "command": "pytest", "status": "failed",
        }))
        .unwrap(),
    );
    assert_eq!(pulse::task_chip_badge(&app).0, "×");
    app.tasks_panel.close_output();
    rail::open(&mut app, &stub(), Item::Tasks);
    let buf = redraw(&mut app);
    let screen: Vec<String> = (0..buf.area.height).map(|y| row(&buf, y)).collect();
    assert!(
        screen.iter().any(|line| line.contains("✓ cargo build")),
        "{screen:?}"
    );
    assert!(
        screen.iter().any(|line| line.contains("× pytest")),
        "{screen:?}"
    );
}

#[test]
fn non_running_task_stops_breathing_in_chip_list_and_title() {
    let mut app = App::default();
    app.set_status(Status::Ready);
    app.session.background_tasks = vec![
        serde_json::from_value(json!({
            "processId": "proc-1", "command": "sleep 60", "status": "stopped",
        }))
        .unwrap(),
    ];
    assert!(!pulse::any_task_active(&app));
    assert!(!tick_spin(&mut app));

    let chip = row(&crate::support::rail(&mut app, 40), 0);
    assert!(chip.contains("○ 1 task"), "{chip:?}");
    assert!(!chip.contains(pulse::GLYPH), "{chip:?}");

    rail::open(&mut app, &stub(), Item::Tasks);
    let buf = redraw(&mut app);
    let screen: Vec<String> = (0..buf.area.height).map(|y| row(&buf, y)).collect();
    assert!(
        screen.iter().any(|line| line.contains("○ sleep 60")),
        "{screen:?}"
    );

    agere_tui::tasks_panel::show_output(&mut app, &stub());
    assert!(!pulse::shown_task_active(&app));
    let title: String = agere_tui::ui::tasks_window::title(&app, 40)
        .into_iter()
        .map(|span| span.content.into_owned())
        .collect();
    assert!(title.starts_with("○ "), "{title:?}");
    assert!(title.ends_with(" ended"), "{title:?}");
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

        assert!(pulse::any_active(&app));
        if close {
            app.server_closed = true;
        } else {
            app.set_status(Status::Failed);
        }
        assert!(!pulse::backend_alive(&app));
        assert!(!pulse::todo_active(&app));
        assert_eq!(pulse::running_agents(&app), 0);
        assert!(!pulse::any_task_active(&app));
        assert!(!pulse::goal_active(&app));
        assert!(!pulse::any_active(&app));
        assert!(!tick_spin(&mut app));
        assert_eq!(
            pulse::goal_badge(&app, agere_tui::server::GoalStatus::Active).0,
            "▪"
        );
    }
}
