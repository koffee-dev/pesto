//! Brush presets, mirroring the Photoshop brush model that Fresco's pixel brushes use.

use serde::{Deserialize, Serialize};

/// What drives a dynamic. Scalar controls yield a factor in 0..1; angle controls add an angle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Control {
    #[default]
    Off,
    Fade { steps: u32 },
    PenPressure,
    PenTilt,
    PenRotation,
    Velocity,
    InitialDirection,
    Direction,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Jitter {
    /// Random variation, 0..1.
    pub amount: f32,
    pub control: Control,
    /// Value the control fades down to, 0..1.
    pub minimum: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum TipShape {
    /// Computed round tip; hardness 0..1 is the size of the hard core.
    Round { hardness: f32 },
    /// Grayscale image inside the .pbrush archive.
    Bitmap { image: String },
}

impl Default for TipShape {
    fn default() -> Self {
        TipShape::Round { hardness: 1.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scatter {
    /// Offset range as a multiple of the diameter.
    pub amount: f32,
    pub both_axes: bool,
    pub count: u32,
    pub count_jitter: Jitter,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextureMode {
    #[default]
    Multiply,
    Subtract,
    Height,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Texture {
    /// Grayscale tileable image inside the .pbrush archive.
    pub grain: String,
    pub scale: f32,
    /// -1..1
    pub brightness: f32,
    /// -1..1
    pub contrast: f32,
    /// 0..1
    pub depth: f32,
    pub depth_jitter: Jitter,
    pub mode: TextureMode,
    pub each_tip: bool,
}

impl Default for Texture {
    fn default() -> Self {
        Self {
            grain: String::new(),
            scale: 1.0,
            brightness: 0.0,
            contrast: 0.0,
            depth: 1.0,
            depth_jitter: Jitter::default(),
            mode: TextureMode::Multiply,
            each_tip: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transfer {
    pub opacity_jitter: Jitter,
    pub flow_jitter: Jitter,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColorDynamics {
    /// 0..1 of the full hue circle.
    pub hue: f32,
    pub saturation: f32,
    pub brightness: f32,
    /// -100..100
    pub purity: f32,
    pub per_tip: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DabBlend {
    #[default]
    Normal,
    Multiply,
    Erase,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StrokeDefaults {
    pub size_px: f32,
    /// 0..1
    pub flow: f32,
    /// 0..1
    pub opacity: f32,
    /// 0..100
    pub smoothing: f32,
}

impl Default for StrokeDefaults {
    fn default() -> Self {
        Self { size_px: 12.0, flow: 1.0, opacity: 1.0, smoothing: 30.0 }
    }
}

/// How a vector brush's swept nib is shaped. Strokes store their style, so editing a preset only
/// changes later strokes (as in Fresco).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VectorStyle {
    /// 0..1; 1 = round nib, lower = flatter.
    pub roundness: f32,
    /// Nib angle in degrees (fixed in canvas space, like a chisel pen).
    pub angle_deg: f32,
    /// Fraction of the stroke's length the beginning tapers over, 0..1.
    pub begin_taper: f32,
    /// Fraction of the stroke's length the end tapers over, 0..1.
    pub end_taper: f32,
    /// 0..1; how much stylus pressure changes the width (1 = full range).
    pub pressure: f32,
    /// Width at zero pressure, as a fraction of the brush size.
    pub min_width: f32,
}

impl Default for VectorStyle {
    fn default() -> Self {
        Self { roundness: 1.0, angle_deg: 0.0, begin_taper: 0.0, end_taper: 0.0, pressure: 1.0, min_width: 0.08 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrushPreset {
    pub id: String,
    pub name: String,
    pub category: String,
    pub tip: TipShape,
    /// 0..1
    pub roundness: f32,
    pub angle_deg: f32,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Fraction of the diameter between dabs.
    pub spacing: f32,
    pub size_jitter: Jitter,
    pub angle_jitter: Jitter,
    pub roundness_jitter: Jitter,
    pub scatter: Option<Scatter>,
    pub texture: Option<Texture>,
    pub transfer: Transfer,
    pub color_dynamics: Option<ColorDynamics>,
    pub dab_blend: DabBlend,
    pub defaults: StrokeDefaults,
    /// Fresco shortcut: pressure 0..1 maps linearly to this fraction of the size.
    pub size_pressure_range: Option<(f32, f32)>,
    /// Fresco shortcut: pressure 0..1 maps linearly to this fraction of the flow.
    pub flow_pressure_range: Option<(f32, f32)>,
    /// Set for vector brushes: the nib shape and taper used to sweep the centre line.
    pub vector: Option<VectorStyle>,
}

impl Default for BrushPreset {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            category: String::new(),
            tip: TipShape::default(),
            roundness: 1.0,
            angle_deg: 0.0,
            flip_x: false,
            flip_y: false,
            spacing: 0.1,
            size_jitter: Jitter::default(),
            angle_jitter: Jitter::default(),
            roundness_jitter: Jitter::default(),
            scatter: None,
            texture: None,
            transfer: Transfer::default(),
            color_dynamics: None,
            dab_blend: DabBlend::Normal,
            defaults: StrokeDefaults::default(),
            size_pressure_range: None,
            flow_pressure_range: None,
            vector: None,
        }
    }
}
