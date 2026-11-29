//! Brush library: presets plus the tip and grain images they reference.

use super::model::{BrushPreset, TipShape};
use crate::stroke_render::GrayImage;

pub const BUILTIN_ROUND: &str = "pesto.builtin.round";

pub struct Library {
    pub presets: Vec<BrushPreset>,
    pub tips: Vec<(String, GrayImage)>,
    pub grains: Vec<(String, GrayImage)>,
}

/// The fallback brush, always available: a pressure-sized hard round.
pub fn builtin_round() -> BrushPreset {
    BrushPreset {
        id: BUILTIN_ROUND.into(),
        name: "Round".into(),
        category: "Basic".into(),
        tip: TipShape::Round { hardness: 0.9 },
        spacing: 0.08,
        size_pressure_range: Some((0.15, 1.0)),
        ..Default::default()
    }
}

impl Library {
    pub fn builtin() -> Self {
        Self { presets: vec![builtin_round()], tips: Vec::new(), grains: Vec::new() }
    }

    /// The preset with `id`, or the built-in round brush.
    pub fn get(&self, id: &str) -> BrushPreset {
        self.presets.iter().find(|p| p.id == id).cloned().unwrap_or_else(builtin_round)
    }
}
