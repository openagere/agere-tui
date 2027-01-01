//! Conversions between `agere-tui-core::geom` and `ratatui::layout`.

use agere_tui_core::geom::{Point, Rect};
use ratatui::layout::{Position, Rect as RatatuiRect};

pub fn to_ratatui_rect(rect: Rect) -> RatatuiRect {
    RatatuiRect::new(rect.x, rect.y, rect.w, rect.h)
}

pub fn from_ratatui_rect(rect: RatatuiRect) -> Rect {
    Rect::new(rect.x, rect.y, rect.width, rect.height)
}

pub fn to_ratatui_pos(point: Point) -> Position {
    Position::new(point.x, point.y)
}

pub fn from_ratatui_pos(pos: Position) -> Point {
    Point { x: pos.x, y: pos.y }
}
