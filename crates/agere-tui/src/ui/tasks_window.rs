//! The background tasks window: the running tasks, or one task's output.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

use super::{list_cursor, pulse, task_output, theme};
use crate::app::App;
use crate::hints::{self, action, key};
use crate::utils::text::ellipsize;

/// Rows the content needs at `width`, up to `cap`: one per task, or the output's search and last lines.
pub fn content_rows(app: &App, width: u16, cap: u16) -> u16 {
    let rows = match app.tasks_panel.shown() {
        Some(view) => {
            let running = crate::tasks_panel::shown_index(app).is_some();
            task_output::content_rows(view, running, width, cap)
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
            let running = crate::tasks_panel::shown_index(app).is_some();
            let (dot, dot_style) = if running {
                (
                    pulse::GLYPH,
                    pulse::breathing(
                        app.view.pulse_frame,
                        theme::text_accent(),
                        theme::background(),
                        false,
                    ),
                )
            } else {
                ("○", theme::muted_style())
            };
            spans.push(Span::styled(format!("{dot} "), dot_style));
            let room = command_room(running, width);
            (
                ellipsize(&view.output.command, room),
                detail(running).to_owned(),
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

/// Whether the shown task still runs, as its title says it.
fn detail(running: bool) -> &'static str {
    if running { "running" } else { "ended" }
}

/// Columns a `width` wide window's title leaves the shown task's command.
pub fn command_room(running: bool, width: u16) -> usize {
    usize::from(width).saturating_sub(detail(running).len() + 9)
}

/// The framed window with the task list in `content`, or the output in its place.
pub fn draw(app: &mut App, f: &mut Frame, area: Rect, content: Rect) {
    if app.tasks_panel.shown().is_some() {
        return task_output::draw(app, f, area, content);
    }
    app.rail.scroll_max = 0;
    let list_hints = [
        hints::NAVIGATE,
        (key::ENTER, action::VIEW),
        ("s", action::STOP),
        hints::CLOSE,
    ];
    let list_hints = hints::with_expand(list_hints.to_vec(), app.rail.expanded);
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
    let pulse_frame = app.view.pulse_frame;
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
        let (text, dim) = list_cursor::styles(highlighted);
        let task = &app.session.background_tasks[index];
        let (glyph, glyph_style) = if task.status == "running" {
            (
                pulse::GLYPH,
                pulse::row_breathing(pulse_frame, theme::text_accent(), highlighted),
            )
        } else if highlighted {
            ("○", dim)
        } else {
            ("○", theme::muted_style())
        };
        let command = task.command.clone();
        let line = Line::from(vec![
            Span::styled(format!("{glyph} "), glyph_style),
            Span::styled(command, text),
        ]);
        let text_w = content.width.saturating_sub(u16::from(scrolls));
        f.buffer_mut()
            .set_line(content.x, line_area.y, &line, text_w);
    }
    let x = inner.right().saturating_sub(1);
    super::scrollbar::column(app, f, target, x, inner, rows, offset);
}
