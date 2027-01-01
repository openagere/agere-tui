//! Pure TUI application core: geometry, sharing state, declarative UI primitives, and reducer.
//!
//! Zero dependency on `ratatui`, `crossterm`, or network/terminal I/O.

pub mod geom;
pub mod primitives;
pub mod sharing;
pub mod store;

pub use primitives::{CatalogState, CommandRegistry, FormState, NoticeQueue, PanelStore};
pub use sharing::{SeqDecision, SharingState};
pub use store::{Action, Effect, Store, reduce};
