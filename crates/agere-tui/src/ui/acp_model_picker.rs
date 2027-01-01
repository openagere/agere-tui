//! Native ACP model and thinking-level picker bottom-app.

use ratatui::Frame;
use ratatui::layout::Rect;
use unicode_width::UnicodeWidthStr;

use super::browser_box::{GUTTER, SCROLLBAR_GUTTER};
use super::theme::on_bg;
use super::{hint_line, list_cursor, popup_box, scrollbar, search_field};
use crate::acp_model_picker::{self, AcpModelStep};
use crate::app::App;
use crate::hints::{self, Hint, action};
use crate::model_picker::CHECKING_LABEL;
use crate::mouse::MouseTarget;
use crate::search_field as search_model;
use crate::utils::text::capitalize;

const MODEL_HINTS: &[Hint] = &[
    hints::NAVIGATE,
    hints::SELECT,
    ("r", action::REFRESH),
    hints::SEARCH,
    hints::CANCEL,
];
const THINKING_HINTS: &[Hint] = &[hints::NAVIGATE, hints::SELECT, hints::BACK];

const MODEL_CHROME: u16 = 7;
const THINKING_CHROME: u16 = 5;

/// Draw the ACP model picker replacing the input box.
pub fn draw(app: &mut App, f: &mut Frame, area: Rect) {
    let kind = super::bottom_app::Kind::AcpModel;
    match app.acp_model_picker.step {
        AcpModelStep::Models => {
            let indices = acp_model_picker::filtered_indices(&app.acp_model_picker);
            let count = indices.len().max(1);
            let footer = model_footer(app);
            let visible = (area.height as usize / 2).min(count).max(1);
            let height = visible as u16 + MODEL_CHROME + hint_line::extra(&footer, area.width);
            super::bottom_app::draw(app, f, area, height, kind, |app, f, area| {
                draw_models(app, f, area, &indices, &footer)
            });
        }
        AcpModelStep::Thinking { model_index, .. } => {
            let count = app
                .acp_model_picker
                .models
                .get(model_index)
                .map_or(0, |m| m.thought_levels.len());
            let height =
                count as u16 + THINKING_CHROME + hint_line::extra(THINKING_HINTS, area.width);
            super::bottom_app::draw(app, f, area, height, kind, |app, f, area| {
                draw_thinking(app, f, area, model_index)
            });
        }
    }
}

fn model_footer(app: &App) -> Vec<Hint> {
    let search = &app.acp_model_picker.search;
    search_model::hints(search.focused, !search.query.is_empty(), MODEL_HINTS)
}

fn draw_models(app: &mut App, f: &mut Frame, area: Rect, indices: &[usize], footer: &[Hint]) {
    let chrome = MODEL_CHROME + hint_line::extra(footer, area.width);
    if area.height < chrome {
        return;
    }
    popup_box::frame(f, area, on_bg::border());
    let title = format!("Select {} Model", app.acp_model_picker.provider_label);
    let title_end = popup_box::title(f, area, &title);
    let (bx, by, w, h) = (area.x, area.y, area.width, area.height);
    if app.acp_model_picker.loading {
        let room = (bx + w).saturating_sub(title_end + 2) as usize;
        let label = format!("  · {CHECKING_LABEL}");
        f.buffer_mut()
            .set_stringn(title_end, by + 1, label, room, on_bg::muted());
    }

    search_field::draw_under_title(
        app,
        f,
        area,
        |app| &mut app.acp_model_picker.search,
        "Search models",
        MouseTarget::AcpModelPicker,
    );

    let visible = h.saturating_sub(chrome) as usize;
    let top = by + 4;
    let list_area = Rect::new(bx + 1, top, w.saturating_sub(2), visible as u16);
    crate::mouse::register_region(app, list_area, MouseTarget::AcpModelPicker);

    if indices.is_empty() {
        let note = if app.acp_model_picker.loading {
            "Loading models…"
        } else if let Some(error) = &app.acp_model_picker.error {
            error.as_str()
        } else {
            "No matching models"
        };
        let room = w.saturating_sub(GUTTER) as usize;
        f.buffer_mut()
            .set_stringn(bx + 5, top, note, room, on_bg::muted());
        hint_line::draw_footer(f, area, footer);
        return;
    }

    let total = indices.len();
    let gutter = if total > visible {
        SCROLLBAR_GUTTER
    } else {
        GUTTER
    };
    let options = Rect::new(bx + 3, top, w.saturating_sub(gutter), visible as u16);
    let offset = app.acp_model_picker.list.layout_rows(total, options);
    let active = acp_model_picker::active_model_value(&app.acp_model_picker);
    let selected = app.acp_model_picker.list.selected();
    for (row_idx, pos) in (offset..total).take(visible).enumerate() {
        let model_idx = indices[pos];
        let model = &app.acp_model_picker.models[model_idx];
        let row = Rect::new(options.x, top + row_idx as u16, options.width, 1);
        let current = active.is_some_and(|v| v == model.value);
        let (_, name_style, dim_style) = list_cursor::marked_row(f, row, pos == selected, current);
        let name_x = row.x + 2;
        let room = row.width.saturating_sub(2) as usize;
        f.buffer_mut()
            .set_stringn(name_x, row.y, &model.name, room, name_style);
        let used = model.name.width() + 2;
        if used < room {
            let value = format!("  {}", model.value);
            f.buffer_mut().set_stringn(
                name_x + model.name.width() as u16,
                row.y,
                value,
                room - model.name.width(),
                dim_style,
            );
        }
    }
    scrollbar::column(
        app,
        f,
        MouseTarget::AcpModelPicker,
        bx + w - 4,
        options,
        total,
        offset,
    );
    hint_line::draw_footer(f, area, footer);
}

fn draw_thinking(app: &mut App, f: &mut Frame, area: Rect, model_index: usize) {
    if area.height < THINKING_CHROME {
        return;
    }
    let Some(rows) = app
        .acp_model_picker
        .models
        .get(model_index)
        .map(|m| m.thought_levels.len())
    else {
        return;
    };
    let (bx, by, w, h) = (area.x, area.y, area.width, area.height);
    let top = by + 2;
    let visible =
        (rows as u16).min(h.saturating_sub(THINKING_CHROME + hint_line::extra(THINKING_HINTS, w)));
    let options = Rect::new(bx + 3, top, w.saturating_sub(6), visible);
    let list_area = Rect::new(bx + 1, top, w.saturating_sub(2), visible);
    crate::mouse::register_region(app, list_area, MouseTarget::AcpModelPicker);
    let Some(model) = app.acp_model_picker.models.get(model_index) else {
        return;
    };
    popup_box::frame(f, area, on_bg::border());
    let title = format!(
        "Select {} Thinking Level",
        app.acp_model_picker.provider_label
    );
    let title_end = popup_box::title(f, area, &title);
    let room = (bx + w).saturating_sub(title_end + 2) as usize;
    let subtitle = format!("  · {}", model.name);
    f.buffer_mut()
        .set_stringn(title_end, by + 1, subtitle, room, on_bg::muted());

    let active_level =
        if app.acp_model_picker.current_model.as_deref() == Some(model.value.as_str()) {
            app.acp_model_picker
                .current_thought_level
                .as_deref()
                .or(model.default_thought_level.as_deref())
        } else {
            model.default_thought_level.as_deref()
        };
    let (selected, offset) = match &mut app.acp_model_picker.step {
        AcpModelStep::Thinking { list, .. } => {
            let off = list.layout_rows(rows, options);
            (list.selected(), off)
        }
        AcpModelStep::Models => (0, 0),
    };
    for (row_idx, level_idx) in (offset..rows).take(visible as usize).enumerate() {
        let level = &model.thought_levels[level_idx];
        let row = Rect::new(options.x, top + row_idx as u16, options.width, 1);
        let current = active_level.is_some_and(|v| v == level.value);
        let (_, name_style, _) = list_cursor::marked_row(f, row, level_idx == selected, current);
        let label = if level.name.trim().is_empty() {
            capitalize(&level.value)
        } else {
            level.name.clone()
        };
        f.buffer_mut().set_stringn(
            row.x + 2,
            row.y,
            label,
            row.width.saturating_sub(2) as usize,
            name_style,
        );
    }
    hint_line::draw_footer(f, area, THINKING_HINTS);
}
