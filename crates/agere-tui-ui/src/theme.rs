//! Neutral white-label color theme with server `Branding` token overrides.

use agere_protocol::Branding;
use ratatui::style::Color;

/// Vendor-neutral theme palette; all color literals stay isolated here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub fg: Color,
    pub muted: Color,
    pub accent: Color,
    pub warn: Color,
    pub error: Color,
    pub border: Color,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            fg: Color::Reset,
            muted: Color::DarkGray,
            accent: Color::Cyan,
            warn: Color::Yellow,
            error: Color::Red,
            border: Color::Gray,
        }
    }
}

impl Theme {
    /// Derive an active theme by applying optional server `Branding` accent tokens.
    pub fn from_branding(branding: &Branding) -> Self {
        let mut theme = Self::default();
        if let Some(accent) = branding.accent.as_deref().and_then(parse_hex_rgb) {
            theme.accent = accent;
        }
        theme
    }
}

fn parse_hex_rgb(raw: &str) -> Option<Color> {
    let hex = raw.strip_prefix('#').unwrap_or(raw);
    if hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::Rgb(r, g, b))
}
