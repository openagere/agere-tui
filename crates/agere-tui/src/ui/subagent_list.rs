//! Subagent status list inside the rail window, open while focused from the rail or viewing a child.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::{list_cursor, pulse, scrollbar, theme};
use crate::app::App;
use crate::mouse;
use crate::server::{PublicChildSession, SessionStatus};
use crate::subagents::{MAX_ROWS, display_name, status_label};

/// List height: the Main row and the children, up to one page; the rail window frames it.
pub fn height(app: &App) -> u16 {
    if !open(app) {
        return 0;
    }
    let rows = app.subagents.list.rows.len() + 1;
    let rows = match crate::rail::expanded(app) {
        true => rows,
        false => rows.min(MAX_ROWS),
    };
    u16::try_from(rows).unwrap_or(u16::MAX)
}

/// The list opens from the rail's agents item and stays while a child is viewed.
fn open(app: &App) -> bool {
    app.subagents.list.shown
        && (app.subagents.list.focused || app.subagents.viewed_subagent_id.is_some())
}

pub fn draw(app: &mut App, f: &mut Frame, area: Rect) {
    if !open(app) || area.height == 0 {
        app.subagents.list.options.layout(&[], Rect::default());
        return;
    }
    mouse::register_region(app, area, mouse::MouseTarget::SubagentList);
    app.subagents.list.area = area;
    let total = app.subagents.list.rows.len() + 1;
    let viewport = match crate::rail::expanded(app) {
        true => area.height as usize,
        false => (area.height as usize).min(MAX_ROWS),
    };
    let list_area = Rect {
        height: viewport as u16,
        ..area
    };
    let scroll = app.subagents.list.options.layout_rows(total, list_area);
    let overflows = total > viewport;
    for (top, index) in (area.y..).zip((scroll..total).take(viewport)) {
        let row_area = Rect {
            y: top,
            width: area.width.saturating_sub(u16::from(overflows)),
            height: 1,
            ..area
        };
        let list = &app.subagents.list;
        let marked = list.focused && list.options.selected() == index;
        let line = match index {
            0 => main_row(app, marked),
            _ => child_row(app, &list.rows[index - 1], marked),
        };
        if marked {
            f.buffer_mut().set_style(row_area, list_cursor::style());
        }
        let padded = Rect {
            x: area.x + 1,
            width: area.width.saturating_sub(2),
            ..row_area
        };
        f.render_widget(ratatui::widgets::Paragraph::new(line), padded);
    }
    if area.width > 0 {
        let target = mouse::MouseTarget::SubagentList;
        scrollbar::column(app, f, target, area.right() - 1, list_area, total, scroll);
    }
}

/// The main row: bold `Main conversation`, current while in main chat.
fn main_row(app: &App, marked: bool) -> Line<'static> {
    let style = row_style(marked);
    let status = if app.main_running() {
        SessionStatus::Running
    } else {
        SessionStatus::Idle
    };
    Line::from(vec![
        current_marker(app.subagents.list.selected_session_id.is_none(), marked),
        status_dot(
            status,
            app.main_running(),
            false,
            app.view.pulse_frame,
            style,
            marked,
        ),
        Span::styled("Main conversation", style.add_modifier(Modifier::BOLD)),
    ])
}

/// The green `›` on the session being viewed (the list's current value).
fn current_marker(current: bool, marked: bool) -> Span<'static> {
    let style = match marked {
        true => list_cursor::style(),
        false => Style::default().fg(list_cursor::current_color()),
    };
    Span::styled(list_cursor::marker(current), style)
}

/// Leading 2-column status dot: native geometric icons for active and terminal states.
fn status_dot(
    status: SessionStatus,
    breathing: bool,
    is_child: bool,
    pulse_frame: usize,
    style: Style,
    marked: bool,
) -> Span<'static> {
    let muted = match marked {
        true => list_cursor::styles(true).1,
        false => theme::muted_style(),
    };
    match status {
        SessionStatus::Running if breathing => Span::styled(
            format!("{} ", pulse::GLYPH),
            pulse::row_breathing(pulse_frame, theme::success(), marked),
        ),
        SessionStatus::Running => Span::styled("▪ ", muted),
        SessionStatus::Blocked => Span::styled("◆ ", list_cursor::accent(style, theme::warning())),
        SessionStatus::Failed => Span::styled("× ", list_cursor::accent(style, theme::error())),
        SessionStatus::Idle if is_child => {
            Span::styled("✓ ", list_cursor::accent(style, theme::success()))
        }
        SessionStatus::Idle | SessionStatus::Archived | SessionStatus::Unknown => {
            Span::styled("○ ", muted)
        }
    }
}

/// A child row: `AgentType (name) [status] · model · N tokens` when a model is declared.
fn child_row(app: &App, session: &PublicChildSession, marked: bool) -> Line<'static> {
    let stopping =
        crate::subagents::is_active(session.status) && app.subagents.stop_requested(session);
    let breathing = app.backend_alive() && session.status == SessionStatus::Running && !stopping;
    let current = app.subagents.list.selected_session_id.as_deref() == Some(session.id.as_str());
    let style = row_style(marked);
    let (label, status_color) = if stopping {
        ("stopping", theme::muted())
    } else if session.status == SessionStatus::Running && !breathing {
        (status_label(session.status), theme::muted())
    } else if session.status == SessionStatus::Idle {
        (status_label(session.status), theme::success())
    } else {
        let color = match crate::subagents::status_tone(session.status) {
            crate::subagents::StatusTone::Success => theme::success(),
            crate::subagents::StatusTone::Warning => theme::warning(),
            crate::subagents::StatusTone::Error => theme::error(),
            crate::subagents::StatusTone::Muted => theme::muted(),
        };
        (status_label(session.status), color)
    };
    let muted = match marked {
        true => list_cursor::styles(true).1,
        false => theme::muted_style(),
    };
    let is_acp = session.execution_kind.as_deref() == Some("acp");
    let primary = if is_acp {
        session
            .provider_label
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(display_name)
            .unwrap_or_else(|| "ACP".to_owned())
    } else {
        display_name(&session.agent_type)
    };
    let secondary = if is_acp {
        session
            .purpose
            .as_deref()
            .filter(|value| !value.is_empty())
            .map_or_else(
                || format!(" ({}) ", display_name(&session.name)),
                |purpose| format!(" ({purpose}) "),
            )
    } else {
        format!(" ({}) ", display_name(&session.name))
    };
    let mut spans = vec![
        current_marker(current, marked),
        status_dot(
            session.status,
            breathing,
            true,
            app.view.pulse_frame,
            style,
            marked,
        ),
        Span::styled(primary, style.add_modifier(Modifier::BOLD)),
        Span::styled(secondary, style),
        Span::styled(
            format!("[{label}]"),
            list_cursor::accent(style, status_color),
        ),
    ];
    if let Some(model) = &session.model {
        spans.push(Span::styled(format!(" · {}", model.display_name), muted));
    }
    if !is_acp || session.context_usage.is_some() {
        spans.push(Span::styled(
            format!(
                " · {} tokens",
                crate::utils::text::format_compact_count(session.context_tokens())
            ),
            muted,
        ));
    }
    Line::from(spans)
}

/// A row's text: the list-cursor bar under keyboard focus, plain otherwise.
fn row_style(marked: bool) -> Style {
    match marked {
        true => list_cursor::style(),
        false => Style::default().fg(theme::foreground()),
    }
}
