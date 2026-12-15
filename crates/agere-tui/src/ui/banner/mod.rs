//! Welcome banner: the animated braille puppy beside an info block.

pub mod puppy;

#[cfg(test)]
mod tests;

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::markdown::LinkedLines;
use super::theme;
use crate::selection::Fold;
use crate::utils::startup_cache::StartupConfig;
use puppy::Puppy;

/// Columns before the info block: the puppy's 11 cells plus a margin, so the text never moves.
const PUPPY_COLS: usize = 14;
/// The first banner-block row of the puppy, under the gap row above it.
const PUPPY_FIRST_ROW: u16 = 1;
/// The puppy's screen rows: its 12 dot rows pack four-per-glyph into braille rows.
const PUPPY_ROW_COUNT: u16 = 3;

/// The welcome banner: an animated puppy beside a static info block.
#[derive(Default)]
pub struct Banner {
    puppy: Puppy,
    /// Plan label appended to the model line, from `account/read`.
    plan_title: Option<String>,
}

impl Banner {
    /// Advance the puppy animation, returning whether its visible dots changed.
    pub fn tick(&mut self) -> bool {
        self.puppy.tick()
    }

    /// Replay the puppy's animation round, e.g. after a click on it.
    pub fn restart(&mut self) {
        self.puppy.restart();
    }

    /// Apply the post-ready account read.
    pub fn set_account(&mut self, plan_title: Option<String>) {
        self.plan_title = plan_title;
    }

    /// The current puppy frame as braille rows, for screens that reuse it.
    pub fn puppy_frame(&self) -> String {
        self.puppy.render()
    }

    /// The full banner: the info block beside the puppy, or under it when `width` is too narrow. `model` replaces the session's.
    pub fn view(&self, config: &StartupConfig, model: Option<&str>, width: u16) -> LinkedLines {
        // `#banner-container` `padding: 1 1 0 0`: one blank row above the puppy.
        let mut lines = LinkedLines::default();
        lines.push_gap();

        let meta = Style::default().fg(theme::foreground());
        let brand = Style::default()
            .fg(theme::ORANGE)
            .add_modifier(Modifier::BOLD);
        let cmd = Style::default().fg(theme::secondary());

        let model = [
            Some(model.unwrap_or(&config.active_model)),
            self.plan_title.as_deref(),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
        let info = [
            Line::from(vec![
                Span::styled("Agere", brand),
                Span::styled(format!(" v{}", config.server_version), meta),
            ]),
            Line::from(Span::styled(model, meta)),
            Line::from(vec![
                Span::styled("Type ", meta),
                Span::styled("/help", cmd),
                Span::styled(" for more information", meta),
            ]),
        ];
        let grid = self.puppy.render();
        let puppy = grid
            .lines()
            .map(|row| Line::from(Span::styled(format!("{row:<PUPPY_COLS$}"), meta)));
        if info
            .iter()
            .any(|line| PUPPY_COLS + line.width() > usize::from(width))
        {
            lines.extend(puppy);
            lines.push_gap();
            lines.extend(info);
        } else {
            // The puppy is indentation, so a copy keeps only the info text.
            for (mut line, info) in puppy.zip(info) {
                line.spans.extend(info.spans);
                lines.push_folded(line, Some(Fold::indented(PUPPY_COLS as u16)));
            }
        }
        lines
    }
}

/// The puppy's click area within a painted banner block: `PUPPY_COLS` wide, its rows
/// under the block's leading gap, clipped to the painted like the block itself.
pub(crate) fn puppy_click_area(painted: Rect, scrolled: u16) -> Option<Rect> {
    let first = scrolled.max(PUPPY_FIRST_ROW);
    let last = scrolled
        .saturating_add(painted.height)
        .min(PUPPY_FIRST_ROW + PUPPY_ROW_COUNT);
    // A fully clipped puppy (scrolled past, or an empty block) has no click area.
    let height = last.checked_sub(first).filter(|height| *height > 0)?;
    let y = painted.y + first - scrolled;
    let width = (PUPPY_COLS as u16).min(painted.width);
    Some(Rect::new(painted.x, y, width, height))
}
