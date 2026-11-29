//! Raw input samples as delivered by the platform layer.

use glam::Vec2;
use serde::{Deserialize, Serialize};

/// One pointer sample in canvas pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct InputSample {
    pub pos: Vec2,
    /// 0..1 after the platform's own normalisation (not yet curve-mapped).
    pub pressure: f32,
    /// Radians from vertical, 0..π/2.
    pub tilt: f32,
    /// Radians, direction the pen leans.
    pub orientation: f32,
    pub time_ns: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolKind {
    Stylus,
    StylusEraser,
    Finger,
    Mouse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrokePhase {
    Down,
    Move,
    Up,
    Cancel,
}
