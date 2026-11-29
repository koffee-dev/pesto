//! Pesto drawing engine.

pub mod brush;
pub mod geom;
pub mod input;
pub mod pressure;
pub mod stroke;

/// Engine version, reported to the UI.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
