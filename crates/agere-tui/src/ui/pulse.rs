//! Shared 100 ms pulse used by in-progress transcript indicators.

use ratatui::style::Style;

use super::theme;

pub const TICK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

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
