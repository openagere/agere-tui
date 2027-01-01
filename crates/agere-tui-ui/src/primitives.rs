//! Ratatui widgets for ATP declarative UI primitives and shared-session banners.

use agere_protocol::{NoticeLevel, NoticePayload, PanelSlot};
use agere_tui_core::geom::HitMap;
use agere_tui_core::primitives::{CatalogState, FormState, PanelStore};
use agere_tui_core::sharing::SharingState;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, List, ListItem, Paragraph};

use crate::geom::from_ratatui_rect;
use crate::theme::Theme;

/// Render the read-only observer banner when the client does not hold write ownership.
pub fn draw_observer_banner(
    frame: &mut Frame<'_>,
    area: Rect,
    sharing: &SharingState,
    theme: &Theme,
) {
    if !sharing.is_read_only() || area.height == 0 {
        return;
    }
    let holder = sharing.holder.as_deref().unwrap_or("another client");
    let text = if sharing.parked {
        "Session parked (read-only) — run /takeover to resume writing".to_owned()
    } else {
        format!("Observing (read-only, held by {holder}) — run /takeover to take control")
    };
    let line = Line::from(Span::styled(
        text,
        Style::default().fg(theme.warn).add_modifier(Modifier::BOLD),
    ));
    frame.render_widget(Paragraph::new(line), area);
}

/// Render a server-pushed notice banner.
pub fn draw_notice(frame: &mut Frame<'_>, area: Rect, notice: &NoticePayload, theme: &Theme) {
    if area.height == 0 {
        return;
    }
    let color = match notice.level {
        NoticeLevel::Warn => theme.warn,
        NoticeLevel::Error => theme.error,
        NoticeLevel::Info | NoticeLevel::Unknown => theme.accent,
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            notice.message.as_str(),
            Style::default().fg(color),
        ))),
        area,
    );
}

/// Render panels registered for `slot`.
pub fn draw_slot_panels(
    frame: &mut Frame<'_>,
    area: Rect,
    panels: &PanelStore,
    slot: PanelSlot,
    theme: &Theme,
) {
    let entries = panels.by_slot(slot);
    if entries.is_empty() || area.height == 0 {
        return;
    }
    let lines: Vec<Line<'_>> = entries
        .into_iter()
        .map(|panel| {
            let title = panel.title.as_deref().unwrap_or(panel.id.as_str());
            let body = panel.markdown.as_deref().unwrap_or("");
            Line::from(vec![
                Span::styled(format!("{title}: "), Style::default().fg(theme.accent)),
                Span::styled(body, Style::default().fg(theme.fg)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

/// Render a generic searchable [`CatalogState`] overlay and publish its hit region.
pub fn draw_catalog(
    frame: &mut Frame<'_>,
    area: Rect,
    catalog: &CatalogState,
    theme: &Theme,
    hit_map: &mut HitMap,
) {
    frame.render_widget(Clear, area);
    hit_map.push("catalog", from_ratatui_rect(area));
    let block = Block::default()
        .title(catalog.descriptor.title.as_str())
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border));
    let items: Vec<ListItem<'_>> = catalog
        .visible_items()
        .into_iter()
        .enumerate()
        .map(|(idx, item)| {
            let prefix = if idx == catalog.selected { "> " } else { "  " };
            let style = if idx == catalog.selected {
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.fg)
            };
            ListItem::new(Line::from(Span::styled(
                format!("{prefix}{}", item.title),
                style,
            )))
        })
        .collect();
    frame.render_widget(List::new(items).block(block), area);
}

/// Render a generic declarative [`FormState`] overlay and publish its hit region.
pub fn draw_form(
    frame: &mut Frame<'_>,
    area: Rect,
    form: &FormState,
    theme: &Theme,
    hit_map: &mut HitMap,
) {
    frame.render_widget(Clear, area);
    hit_map.push("form", from_ratatui_rect(area));
    let title = form.schema.title.as_deref().unwrap_or("Form");
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme.border));
    let mut lines: Vec<Line<'_>> = form
        .schema
        .fields
        .iter()
        .enumerate()
        .map(|(idx, field)| {
            let marker = if idx == form.focused { "* " } else { "  " };
            let raw = form
                .values
                .get(&field.name)
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let shown = if field.secret && !raw.is_empty() {
                "***".to_owned()
            } else {
                raw.to_owned()
            };
            Line::from(Span::styled(
                format!("{marker}{}: {shown}", field.label),
                Style::default().fg(theme.fg),
            ))
        })
        .collect();
    if let Some(error) = &form.error {
        lines.push(Line::from(Span::styled(
            error.as_str(),
            Style::default().fg(theme.error),
        )));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}
