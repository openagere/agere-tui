//! Shared 100 ms pulse used by in-progress transcript indicators.

use ratatui::style::Style;

use super::theme;

pub const TICK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

/// Nerd Fonts fa-square has rounded corners and occupies one terminal cell.
pub const GLYPH: &str = "\u{f0c8}";

pub fn style(frame: usize) -> Style {
    let bright = frame % 10 < 6;
    if theme::is_ansi() || !theme::color_system::truecolor() {
        return if bright {
            theme::text(theme::foreground())
        } else {
            theme::muted_style()
        };
    }
    // Keep the solid marker softer than the command text.
    let contrast = if bright { 0.75 } else { 0.32 };
    theme::text(theme::blend(
        theme::background(),
        theme::foreground(),
        contrast,
    ))
}
