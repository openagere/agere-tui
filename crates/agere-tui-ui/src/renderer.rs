//! Pure `Renderer` consuming `&Store` and producing a [`HitMap`] for `agere-tui-core`.

use agere_protocol::PanelSlot;
use agere_tui_core::geom::HitMap;
use agere_tui_core::Store;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::Frame;

use crate::primitives::{
    draw_catalog, draw_form, draw_notice, draw_observer_banner, draw_slot_panels,
};
use crate::theme::Theme;

/// Stateless Ratatui renderer over [`Store`].
#[derive(Debug, Default)]
pub struct Renderer;

impl Renderer {
    pub fn render(&mut self, frame: &mut Frame<'_>, store: &Store) -> HitMap {
        let theme = Theme::from_branding(&store.branding);
        let mut hit_map = HitMap::default();
        let full = frame.area();
        let banner_rows = u16::from(store.sharing.is_read_only());
        let notice_rows = u16::from(store.notices.front().is_some());

        let chunks = Layout::vertical([
            Constraint::Length(banner_rows),
            Constraint::Min(0),
            Constraint::Length(notice_rows),
        ])
        .split(full);

        if banner_rows > 0 {
            draw_observer_banner(frame, chunks[0], &store.sharing, &theme);
        }
        draw_slot_panels(frame, chunks[1], &store.panels, PanelSlot::Sidebar, &theme);
        if let Some(notice) = store.notices.front() {
            draw_notice(frame, chunks[2], notice, &theme);
        }

        let overlay = centered_rect(chunks[1], 60, 12);
        if let Some(catalog) = &store.catalog {
            draw_catalog(frame, overlay, catalog, &theme, &mut hit_map);
        } else if let Some(form) = &store.form {
            draw_form(frame, overlay, form, &theme, &mut hit_map);
        }
        hit_map
    }
}

fn centered_rect(area: Rect, max_w: u16, max_h: u16) -> Rect {
    let w = area.width.min(max_w);
    let h = area.height.min(max_h);
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w, h)
}

#[cfg(test)]
mod tests;
