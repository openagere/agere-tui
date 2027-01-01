//! UI-library-independent layout geometry and hit-testing map.

/// Terminal dimensions in cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
}

/// A 2D cell coordinate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub x: u16,
    pub y: u16,
}

/// A cell-grid rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

impl Rect {
    pub const fn new(x: u16, y: u16, w: u16, h: u16) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(self) -> u16 {
        self.x.saturating_add(self.w)
    }

    pub const fn bottom(self) -> u16 {
        self.y.saturating_add(self.h)
    }

    pub const fn contains(self, point: Point) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }
}

/// A named interactive area published by the renderer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitRegion {
    pub id: String,
    pub area: Rect,
}

/// Hit-test map produced after each render pass.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HitMap {
    regions: Vec<HitRegion>,
}

impl HitMap {
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    pub fn push(&mut self, id: impl Into<String>, area: Rect) {
        self.regions.push(HitRegion {
            id: id.into(),
            area,
        });
    }

    /// Return the topmost region matching `point`.
    pub fn hit(&self, point: Point) -> Option<&str> {
        self.regions
            .iter()
            .rev()
            .find(|region| region.area.contains(point))
            .map(|region| region.id.as_str())
    }
}
