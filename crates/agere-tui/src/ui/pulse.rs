//! Shared 100 ms pulse used by in-progress transcript indicators.

use ratatui::style::{Color, Modifier, Style};

use super::theme;
use crate::app::{App, Status};
use crate::server::{GoalStatus, PublicBackgroundProcess, PublicChildSession, SessionStatus};
use crate::todo_tracker::TodoStatus;

pub const TICK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);
const BREATH_PERIOD: usize = 18;

pub const GLYPH: &str = "●";

pub fn style(frame: usize) -> Style {
    let bright = frame % 12 < 6;
    if theme::is_ansi() || !theme::color_system::truecolor() {
        return if bright {
            theme::text(theme::foreground())
        } else {
            theme::muted_style()
        };
    }
    // Keep the solid marker softer than the command text.
    let contrast = if bright { 0.85 } else { 0.28 };
    theme::text(theme::blend(
        theme::background(),
        theme::foreground(),
        contrast,
    ))
}

/// Smooth 1.8s cosine breathing dot over `bg`; frame 0 starts at peak brightness.
pub fn breathing(frame: usize, color: Color, bg: Color, highlighted: bool) -> Style {
    let phase = (frame % BREATH_PERIOD) as f32 / BREATH_PERIOD as f32;
    let wave = 0.5 + 0.5 * (phase * std::f32::consts::TAU).cos();
    if theme::is_ansi() || !theme::color_system::truecolor() {
        let base = if highlighted {
            Style::default().fg(color).bg(bg)
        } else {
            theme::text(color)
        };
        return if wave >= 0.5 {
            base
        } else {
            base.add_modifier(Modifier::DIM)
        };
    }
    let min_alpha = if highlighted { 0.45 } else { 0.28 };
    let alpha = min_alpha + (1.0 - min_alpha) * wave;
    let blended = theme::blend(bg, color, alpha);
    if highlighted {
        Style::default().fg(blended).bg(bg)
    } else {
        theme::text(blended)
    }
}

/// Breathing dot adapted for list rows: uses cursor bar colors when highlighted.
pub fn row_breathing(frame: usize, color: Color, highlighted: bool) -> Style {
    if highlighted {
        let (fg, bg) = super::list_cursor::colors();
        breathing(frame, fg, bg, true).add_modifier(Modifier::BOLD)
    } else {
        breathing(frame, color, theme::background(), false)
    }
}

/// Whether the app server is still connected and not in a fatal failure state.
pub fn backend_alive(app: &App) -> bool {
    !app.server_closed && app.session.status != Status::Failed
}

/// Whether the main conversation turn is actively generating on a live backend.
pub fn main_running(app: &App) -> bool {
    backend_alive(app) && matches!(app.session.status, Status::Generating { .. })
}

/// Whether any in-progress todo should breathe (requires an active main turn).
pub fn todo_active(app: &App) -> bool {
    main_running(app)
        && app
            .todo_tracker
            .todos()
            .iter()
            .any(|todo| todo.status == TodoStatus::InProgress)
}

/// Whether a child subagent should breathe (running, live backend, and not stop-requested).
pub fn agent_active(app: &App, child: &PublicChildSession) -> bool {
    backend_alive(app)
        && child.status == SessionStatus::Running
        && !app.subagents.stop_requested(child)
}

/// Number of subagents that should currently breathe.
pub fn running_agents(app: &App) -> usize {
    app.subagents
        .sessions
        .iter()
        .filter(|child| agent_active(app, child))
        .count()
}

/// Whether a background task should breathe (running on a live backend).
pub fn task_active(app: &App, task: &PublicBackgroundProcess) -> bool {
    backend_alive(app) && task.status == "running"
}

/// Whether any background task should currently breathe.
pub fn any_task_active(app: &App) -> bool {
    app.session
        .background_tasks
        .iter()
        .any(|task| task_active(app, task))
}

/// Whether the task currently shown in the task output window should breathe.
pub fn shown_task_active(app: &App) -> bool {
    crate::tasks_panel::shown_index(app)
        .and_then(|index| app.session.background_tasks.get(index))
        .is_some_and(|task| task_active(app, task))
}

/// Whether the active goal should breathe on a live backend.
pub fn goal_active(app: &App) -> bool {
    backend_alive(app)
        && app
            .goal
            .goal
            .as_ref()
            .is_some_and(|goal| goal.status == GoalStatus::Active)
}

/// Whether any rail chip, popup, or sidebar indicator should currently breathe.
pub fn any_active(app: &App) -> bool {
    any_task_active(app)
        || running_agents(app) > 0
        || todo_active(app)
        || goal_active(app)
        || shown_task_active(app)
}

/// Resolved visual state of a background task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Running,
    Failed,
    Completed,
    Stopped,
}

/// Resolve a background task's visual state from live backend status.
pub fn task_state(app: &App, task: &PublicBackgroundProcess) -> TaskState {
    if task_active(app, task) {
        TaskState::Running
    } else if matches!(task.status.as_str(), "failed" | "error") {
        TaskState::Failed
    } else if matches!(task.status.as_str(), "completed" | "exited" | "done") {
        TaskState::Completed
    } else {
        TaskState::Stopped
    }
}

/// Visual state of the task currently shown in the task output window.
pub fn shown_task_state(app: &App) -> TaskState {
    crate::tasks_panel::shown_index(app)
        .and_then(|index| app.session.background_tasks.get(index))
        .map_or(TaskState::Stopped, |task| task_state(app, task))
}

/// Rail chip badge for background tasks: running > failed > all completed > stopped.
pub fn task_chip_badge(app: &App) -> (&'static str, Style) {
    if any_task_active(app) {
        return (
            GLYPH,
            breathing(
                app.view.pulse_frame,
                theme::text_accent(),
                theme::background(),
                false,
            ),
        );
    }
    let tasks = &app.session.background_tasks;
    if tasks
        .iter()
        .any(|task| task_state(app, task) == TaskState::Failed)
    {
        ("×", theme::text(theme::error()))
    } else if !tasks.is_empty()
        && tasks
            .iter()
            .all(|task| task_state(app, task) == TaskState::Completed)
    {
        ("✓", theme::text(theme::success()))
    } else {
        ("○", theme::muted_style())
    }
}

/// List-row badge for a single background task.
pub fn task_row_badge(
    app: &App,
    task: &PublicBackgroundProcess,
    highlighted: bool,
) -> (&'static str, Style) {
    let (text, dim) = super::list_cursor::styles(highlighted);
    match task_state(app, task) {
        TaskState::Running => (
            GLYPH,
            row_breathing(app.view.pulse_frame, theme::text_accent(), highlighted),
        ),
        TaskState::Failed => ("×", super::list_cursor::accent(text, theme::error())),
        TaskState::Completed => ("✓", super::list_cursor::accent(text, theme::success())),
        TaskState::Stopped => (
            "○",
            if highlighted {
                dim
            } else {
                theme::muted_style()
            },
        ),
    }
}

/// Rail chip badge for todos: active > paused > all done > all cancelled > pending.
pub fn todo_chip_badge(app: &App) -> (&'static str, Style) {
    let todos = app.todo_tracker.todos();
    if todo_active(app) {
        return (
            GLYPH,
            breathing(
                app.view.pulse_frame,
                theme::warning(),
                theme::background(),
                false,
            ),
        );
    }
    if todos
        .iter()
        .any(|todo| todo.status == TodoStatus::InProgress)
    {
        return ("▪", theme::text(theme::warning()));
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
        return (
            GLYPH,
            breathing(
                app.view.pulse_frame,
                theme::success(),
                theme::background(),
                false,
            ),
            running,
        );
    }
    let sessions = &app.subagents.sessions;
    if backend_alive(app)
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
    if goal_active(app) {
        (
            GLYPH,
            breathing(
                app.view.pulse_frame,
                theme::primary(),
                theme::background(),
                false,
            ),
        )
    } else if status == GoalStatus::Active {
        ("▪", theme::muted_style())
    } else {
        super::goal_row::icon(status)
    }
}
