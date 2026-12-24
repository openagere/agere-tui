//! Shared 100 ms pulse used by in-progress transcript indicators.

use ratatui::style::{Color, Modifier, Style};

use super::theme;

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
