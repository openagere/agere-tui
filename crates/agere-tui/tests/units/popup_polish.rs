//! Rounded popup breathing dots, stable rail height, hit padding, and click drift tolerance.

use agere_tui::app::App;
use agere_tui::rail::{self, Item};
use agere_tui::server::{PublicChildSession, SessionStatus};
use agere_tui::subagents;
use agere_tui::todo_tracker::{TodoItem, TodoStatus};
use agere_tui::ui::{pulse, theme};
use crossterm::event::{MouseButton, MouseEventKind};
use serde_json::json;

use crate::support::{mouse, redraw, send_mouse, stub};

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
