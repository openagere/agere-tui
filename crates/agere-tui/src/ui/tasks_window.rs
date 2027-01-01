//! The background tasks window: the running tasks, or one task's output.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

use super::{list_cursor, pulse, task_output, theme};
use crate::app::App;
use crate::hints::{self, action, key};
use crate::tasks_panel::{self, TaskState};
use crate::utils::text::ellipsize;

/// Rows the content needs at `width`, up to `cap`: one per task, or the output's search and last lines.
pub fn content_rows(app: &App, width: u16, cap: u16) -> u16 {
    let rows = match app.tasks_panel.shown() {
        Some(view) => {
            let state = tasks_panel::shown_state(app);
            task_output::content_rows(view, state, width, cap)
        }
        None => app.session.background_tasks.len(),
    };
    u16::try_from(rows).unwrap_or(u16::MAX)
}

/// `Background tasks 2`, or the shown task's bold command with its status dot, cut to keep whether it still runs in `width`.
pub fn title(app: &App, width: u16) -> Vec<Span<'static>> {
    let bold = theme::text(theme::foreground()).add_modifier(Modifier::BOLD);
    let mut spans = Vec::new();
    let (head, detail) = match app.tasks_panel.shown() {
        Some(view) => {
            let state = tasks_panel::shown_state(app);
            let (dot, dot_style) = match state {
                TaskState::Running => (
                    pulse::GLYPH,
                    pulse::breathing(
                        app.view.pulse_frame,
                        theme::text_accent(),
                        theme::background(),
                        false,
                    ),
                ),
                TaskState::Failed => ("×", theme::text(theme::error())),
                TaskState::Completed => ("✓", theme::text(theme::success())),
                TaskState::Ended => ("○", theme::muted_style()),
            };
            spans.push(Span::styled(format!("{dot} "), dot_style));
            let room = command_room(state, width);
            (
                ellipsize(&view.output.command, room),
                detail(state).to_owned(),
            )
        }
        None => (
            "Background tasks".to_owned(),
            app.session.background_tasks.len().to_string(),
        ),
    };
    spans.push(Span::styled(head, bold));
    spans.push(Span::styled(format!(" {detail}"), theme::muted_style()));
    spans
}

fn detail(state: TaskState) -> &'static str {
    match state {
        TaskState::Running => "running",
        TaskState::Failed => "failed",
        TaskState::Completed => "completed",
        TaskState::Ended => "ended",
    }
}

pub(super) fn command_room(state: TaskState, width: u16) -> usize {
    usize::from(width).saturating_sub(detail(state).len() + 9)
}

/// The framed window with the task list in `content`, or the output in its place.
pub fn draw(app: &mut App, f: &mut Frame, area: Rect, content: Rect) {
    if app.tasks_panel.shown().is_some() {
        return task_output::draw(app, f, area, content);
    }
    app.rail.scroll_max = 0;
    let mut list_hints = vec![hints::NAVIGATE];
    if app.backend_alive() {
        list_hints.extend([(key::ENTER, action::VIEW), ("s", action::STOP)]);
    }
    list_hints.push(hints::CLOSE);
    let list_hints = hints::with_expand(list_hints, app.rail.expanded);
    super::rail_window::frame(f, area, title(app, area.width), &list_hints);
    list(app, f, area, content);
}

/// One `● command` row per running task, the highlighted one on the list-cursor bar, a scrollbar on overflow.
fn list(app: &mut App, f: &mut Frame, area: Rect, content: Rect) {
    let rows = app.session.background_tasks.len();
    let inner = Rect {
        x: area.x + 1,
        width: area.width.saturating_sub(2),
        ..content
    };
    let scrolls = rows > usize::from(inner.height);
    let options = Rect {
        width: inner.width.saturating_sub(if scrolls { 2 } else { 0 }),
        ..inner
    };
    let offset = app.tasks_panel.list.layout_rows(rows, options);
    let target = crate::mouse::MouseTarget::TasksPanel;
    crate::mouse::register_region(app, inner, target);
    for (row, index) in (offset..rows).take(options.height.into()).enumerate() {
        let row = row as u16;
        let highlighted = index == app.tasks_panel.list.selected();
        let line_area = Rect {
            y: options.y + row,
            height: 1,
            ..options
        };
        if highlighted {
            list_cursor::paint(f, line_area);
        }
        let (text, _) = list_cursor::styles(highlighted);
        let task = &app.session.background_tasks[index];
        let (glyph, glyph_style) = if app.backend_alive() {
            (
                pulse::GLYPH,
                pulse::row_breathing(app.view.pulse_frame, theme::text_accent(), highlighted),
            )
        } else {
            ("○", list_cursor::styles(highlighted).1)
        };
        let line = Line::from(vec![
            Span::styled(format!("{glyph} "), glyph_style),
            Span::styled(task.command.as_str(), text),
        ]);
        let text_w = content.width.saturating_sub(u16::from(scrolls));
        f.buffer_mut()
            .set_line(content.x, line_area.y, &line, text_w);
    }
    let x = inner.right().saturating_sub(1);
    super::scrollbar::column(app, f, target, x, inner, rows, offset);
}
