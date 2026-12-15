//! Ratatui rendering layer, neutral white-label theme, and declarative UI primitive widgets.

pub mod geom;
pub mod primitives;
pub mod renderer;
pub mod theme;

pub use renderer::Renderer;
pub use theme::Theme;
