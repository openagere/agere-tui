//! Status badges shared by the rail and its windows.

use crate::app::App;
use crate::server::{GoalStatus, SessionStatus};
use crate::todo_tracker::TodoStatus;
use crate::ui::{pulse, theme};
use ratatui::style::{Color, Style};

fn dot(app: &App, color: Color) -> (&'static str, Style) {
    (
        pulse::GLYPH,
        pulse::breathing(app.view.pulse_frame, color, theme::background(), false),
    )
}

pub(super) fn task_chip_badge(app: &App) -> (&'static str, Style) {
    if app.backend_alive() {
        dot(app, theme::text_accent())
    } else {
        ("○", theme::muted_style())
    }
}

/// Rail chip badge for todos: active > paused > all done > all cancelled > pending.
pub fn todo_chip_badge(app: &App) -> (&'static str, Style) {
    let todos = app.todo_tracker.todos();
    if todos
        .iter()
        .any(|todo| todo.status == TodoStatus::InProgress)
    {
        return if app.main_running() {
            dot(app, theme::warning())
        } else {
            ("▪", theme::text(theme::warning()))
        };
    }
    let countable = todos
        .iter()
        .filter(|todo| todo.status != TodoStatus::Cancelled)
        .count();
    let done = todos
        .iter()
        .filter(|todo| todo.status == TodoStatus::Completed)
        .count();
    if countable > 0 && done == countable {
        ("✓", theme::text(theme::success()))
    } else if countable == 0 && !todos.is_empty() {
        ("−", theme::muted_style())
    } else {
        ("≡", theme::dim(theme::muted()))
    }
}

/// Rail chip badge and count for subagents: running > blocked > failed > ready > stopped.
pub fn agent_chip_badge(app: &App) -> (&'static str, Style, usize) {
    let (running, listed) = crate::rail::agent_counts(app);
    if running > 0 {
        let (glyph, style) = dot(app, theme::success());
        return (glyph, style, running);
    }
    let sessions = &app.subagents.list.rows;
    if app.backend_alive()
        && sessions
            .iter()
            .any(|child| child.status == SessionStatus::Blocked)
    {
        ("◆", theme::text(theme::warning()), listed)
    } else if sessions
        .iter()
        .any(|child| child.status == SessionStatus::Failed)
    {
        ("×", theme::text(theme::error()), listed)
    } else if sessions
        .iter()
        .any(|child| child.status == SessionStatus::Idle)
    {
        ("✓", theme::text(theme::success()), listed)
    } else {
        ("○", theme::muted_style(), listed)
    }
}

/// Shared badge for the goal rail chip and goal window title.
pub fn goal_badge(app: &App, status: GoalStatus) -> (&'static str, Style) {
    match status {
        GoalStatus::Active if app.backend_alive() => dot(app, theme::primary()),
        GoalStatus::Active => ("▪", theme::muted_style()),
        _ => crate::ui::goal_row::icon(status),
    }
}
