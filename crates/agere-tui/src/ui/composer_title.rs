//! The composer's top-border title: the search chip, right-aligned. The model and mode labels sit in the bottom bar.

use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use super::theme;
use crate::app::App;
use crate::rail;

/// The search chip's label: its glyph, then its word.
const CHIP: &str = "⌕ search";

/// The title at `width` cells, right-aligned on the top border, and the chip's cells within it.
pub struct Title {
    pub line: Line<'static>,
    /// The chip's offset and width from the title's left edge; zero wide when hidden.
    pub search: (u16, u16),
}

/// ` ⌕ search ─`: the chip shows while search is available and the border has room for it.
/// Without the chip the title is empty, so the top border runs unbroken to its corner.
pub fn title(app: &App, width: u16) -> Title {
    let border = theme::border_style();
    // The border keeps a corner of its own on each side of the title, and the chip two spaces.
    let shown = rail::search_shown(app) && width as usize >= CHIP.width() + 4;
    if !shown {
        return Title {
            line: Line::default(),
            search: (0, 0),
        };
    }
    let spans = vec![
        Span::raw(" "),
        Span::styled(CHIP, theme::muted_style()),
        Span::raw(" "),
        Span::styled("─", border),
    ];
    Title {
        line: Line::from(spans),
        search: (1, CHIP.width() as u16),
    }
}

/// The bottom-border hint shown while Ctrl+S holds a stashed draft and can restore it.
pub fn stash_hint(app: &App) -> Line<'static> {
    if app.chat_input.stash.is_none() || !crate::composer_stash::key_reaches_stash(app) {
        return Line::default();
    }
    let hint = (
        crate::hints::key::CTRL_S,
        crate::hints::action::RESTORE_STASH,
    );
    let mut spans = vec![Span::raw(" ")];
    spans.extend(super::hint_line::spans(&[hint]));
    spans.push(Span::raw(" "));
    spans.push(Span::styled("─", theme::border_style()));
    Line::from(spans).right_aligned()
}

/// The bottom border's one hint line: the stash's restore key, else navigation mode's keys.
pub fn bottom_hint(app: &App) -> Line<'static> {
    let stash = stash_hint(app);
    match stash.spans.is_empty() {
        true => nav_hints(app),
        false => stash,
    }
}

/// Keys on a box's bottom border, right-aligned, ending on the border's last cell.
pub(crate) fn border_hint(hints: &[crate::hints::Hint]) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    spans.extend(super::hint_line::spans(hints));
    spans.push(Span::raw(" "));
    spans.push(Span::styled("─", theme::border_style()));
    Line::from(spans).right_aligned()
}

/// The bottom-border keys while navigation mode is on the chips or the bottom bar.
fn nav_hints(app: &App) -> Line<'static> {
    let Some(hints) = crate::rail::nav::hints(app) else {
        return Line::default();
    };
    let mut spans = vec![Span::raw(" ")];
    spans.extend(super::hint_line::spans(&hints));
    spans.push(Span::raw(" "));
    spans.push(Span::styled("─", theme::border_style()));
    Line::from(spans).right_aligned()
}

/// Publish where the title painted the search chip in the composer at `area`, for clicks and hover.
pub fn place_search(app: &mut App, area: Rect, title: &Title) {
    let left = area.right().saturating_sub(title.line.width() as u16);
    let (offset, width) = title.search;
    app.view.search_area = match width {
        0 => Rect::default(),
        _ => Rect::new(left + offset, area.y, width, 1),
    };
}

/// Whether `at` is on the composer's search chip while a click there may open search.
pub fn search_at(app: &App, at: (u16, u16)) -> bool {
    app.focus() == crate::focus::Focus::Composer && app.view.search_area.contains(at.into())
}
