//! Evaluates a brush preset's dynamics at each dab (Photoshop semantics).
//!
//! A control yields a factor `c` in 0..1 and the value becomes `base * lerp(minimum, 1, c)`;
//! jitter then multiplies by `1 - amount * r` with `r` uniform in 0..1 from a per-stroke seeded RNG,
//! so replaying a recording is deterministic.

use super::model::*;
use crate::stroke::DabPoint;
use glam::Vec2;
use rand_core::{RngCore, SeedableRng};
use rand_pcg::Pcg32;
use smallvec::SmallVec;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Speed at which the Velocity control reaches 1, px/s.
pub const VELOCITY_FULL_PX_S: f32 = 3000.0;

/// Per-stroke values from the UI (size/flow/opacity sliders and colour chip).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeParams {
    pub size_px: f32,
    pub flow: f32,
    pub opacity: f32,
    /// sRGB-encoded, straight alpha.
    pub color: [f32; 4],
}

/// Everything the GPU needs to draw one dab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DabParams {
    pub pos: Vec2,
    pub diameter: f32,
    /// Radians.
    pub angle: f32,
    pub roundness: f32,
    pub flow: f32,
    /// Multiplies the stroke opacity (Transfer opacity jitter).
    pub opacity_scale: f32,
    /// sRGB-encoded, straight alpha.
    pub color: [f32; 4],
    pub texture_depth: f32,
}

pub struct DynamicsEval {
    preset: BrushPreset,
    stroke: StrokeParams,
    rng: Pcg32,
    initial_direction: Option<f32>,
    stroke_color: Option<[f32; 4]>,
}

fn scalar_factor(control: Control, d: &DabPoint) -> f32 {
    match control {
        Control::Off | Control::PenRotation | Control::InitialDirection | Control::Direction => 1.0,
        Control::Fade { steps } => 1.0 - (d.index as f32 / steps.max(1) as f32).min(1.0),
        Control::PenPressure => d.pressure,
        Control::PenTilt => 1.0 - (d.tilt / FRAC_PI_2).clamp(0.0, 1.0),
        Control::Velocity => (d.velocity / VELOCITY_FULL_PX_S).clamp(0.0, 1.0),
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn rgb_to_hsv([r, g, b]: [f32; 3]) -> [f32; 3] {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    [h, if max == 0.0 { 0.0 } else { d / max }, max]
}

fn hsv_to_rgb([h, s, v]: [f32; 3]) -> [f32; 3] {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let c = v * s;
    let x = c * (1.0 - (h6 % 2.0 - 1.0).abs());
    let (r, g, b) = match h6 as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m]
}

impl DynamicsEval {
    pub fn new(preset: &BrushPreset, stroke: &StrokeParams, seed: u64) -> Self {
        Self { preset: preset.clone(), stroke: *stroke, rng: Pcg32::seed_from_u64(seed), initial_direction: None, stroke_color: None }
    }

    fn rand(&mut self) -> f32 {
        (self.rng.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    fn controlled(&self, j: &Jitter, d: &DabPoint) -> f32 {
        lerp(j.minimum, 1.0, scalar_factor(j.control, d))
    }

    fn jittered(&mut self, j: &Jitter, d: &DabPoint) -> f32 {
        let c = self.controlled(j, d);
        let r = if j.amount > 0.0 { self.rand() } else { 0.0 };
        c * (1.0 - j.amount * r)
    }

    /// Diameter without random jitter; used for dab spacing.
    pub fn diameter_at(&self, d: &DabPoint) -> f32 {
        let range = self.preset.size_pressure_range.map_or(1.0, |(lo, hi)| lerp(lo, hi, d.pressure));
        self.stroke.size_px * range * self.controlled(&self.preset.size_jitter, d)
    }

    fn angle(&mut self, d: &DabPoint) -> f32 {
        let j = self.preset.angle_jitter;
        let base = self.preset.angle_deg.to_radians();
        let controlled = match j.control {
            Control::Off => 0.0,
            Control::Direction => d.direction,
            Control::InitialDirection => *self.initial_direction.get_or_insert(d.direction),
            Control::PenTilt | Control::PenRotation => d.orientation,
            other => scalar_factor(other, d) * TAU,
        };
        let r = if j.amount > 0.0 { (self.rand() * 2.0 - 1.0) * j.amount * PI } else { 0.0 };
        base + controlled + r
    }

    fn color(&mut self) -> [f32; 4] {
        let Some(cd) = self.preset.color_dynamics else { return self.stroke.color };
        if !cd.per_tip {
            if let Some(c) = self.stroke_color {
                return c;
            }
        }
        let [r, g, b, a] = self.stroke.color;
        let [mut h, mut s, mut v] = rgb_to_hsv([r, g, b]);
        s = (s * (1.0 + cd.purity / 100.0)).clamp(0.0, 1.0);
        if cd.hue > 0.0 {
            h += (self.rand() * 2.0 - 1.0) * cd.hue * 0.5;
        }
        if cd.saturation > 0.0 {
            s = (s * (1.0 - cd.saturation * self.rand())).clamp(0.0, 1.0);
        }
        if cd.brightness > 0.0 {
            v = (v * (1.0 - cd.brightness * self.rand())).clamp(0.0, 1.0);
        }
        let [r, g, b] = hsv_to_rgb([h, s, v]);
        let c = [r, g, b, a];
        if !cd.per_tip {
            self.stroke_color = Some(c);
        }
        c
    }

    /// Dab parameters for one dab position; scattering can yield several dabs.
    pub fn eval(&mut self, d: &DabPoint) -> SmallVec<[DabParams; 4]> {
        let range = self.preset.size_pressure_range.map_or(1.0, |(lo, hi)| lerp(lo, hi, d.pressure));
        let size_j = self.preset.size_jitter;
        let diameter = self.stroke.size_px * range * self.jittered(&size_j, d);
        let angle = self.angle(d);
        let round_j = self.preset.roundness_jitter;
        let roundness = (self.preset.roundness * self.jittered(&round_j, d)).clamp(0.01, 1.0);
        let flow_range = self.preset.flow_pressure_range.map_or(1.0, |(lo, hi)| lerp(lo, hi, d.pressure));
        let transfer = self.preset.transfer;
        let flow = (self.stroke.flow * flow_range * self.jittered(&transfer.flow_jitter, d)).clamp(0.0, 1.0);
        let opacity_scale = self.jittered(&transfer.opacity_jitter, d).clamp(0.0, 1.0);
        let texture_depth = match self.preset.texture.clone() {
            Some(t) => t.depth * self.jittered(&t.depth_jitter, d),
            None => 0.0,
        };
        let color = self.color();
        let base = DabParams { pos: d.pos, diameter, angle, roundness, flow, opacity_scale, color, texture_depth };

        let mut out = SmallVec::new();
        match self.preset.scatter.clone() {
            None => out.push(base),
            Some(sc) => {
                let count_f = sc.count.max(1) as f32 * self.jittered(&sc.count_jitter, d);
                let count = (count_f.round() as u32).max(1);
                let normal = Vec2::from_angle(d.direction + FRAC_PI_2);
                let tangent = Vec2::from_angle(d.direction);
                for _ in 0..count {
                    let mut offset = normal * (self.rand() * 2.0 - 1.0) * sc.amount * diameter;
                    if sc.both_axes {
                        offset += tangent * (self.rand() * 2.0 - 1.0) * sc.amount * diameter;
                    }
                    out.push(DabParams { pos: d.pos + offset, ..base });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stroke::DabPoint;
    use glam::Vec2;

    fn dab(pressure: f32, index: u32) -> DabPoint {
        DabPoint { pos: Vec2::new(10.0, 10.0), pressure, tilt: 0.0, orientation: 0.0, velocity: 0.0, direction: 0.0, distance: 0.0, index }
    }

    fn stroke() -> StrokeParams {
        StrokeParams { size_px: 100.0, flow: 1.0, opacity: 1.0, color: [1.0, 0.0, 0.0, 1.0] }
    }

    fn eval_one(p: &BrushPreset, d: DabPoint) -> DabParams {
        DynamicsEval::new(p, &stroke(), 7).eval(&d)[0]
    }

    #[test]
    fn pressure_control_scales_size_to_minimum() {
        let p = BrushPreset { size_jitter: Jitter { amount: 0.0, control: Control::PenPressure, minimum: 0.2 }, ..Default::default() };
        assert!((eval_one(&p, dab(0.0, 0)).diameter - 20.0).abs() < 1e-3);
        assert!((eval_one(&p, dab(1.0, 0)).diameter - 100.0).abs() < 1e-3);
    }

    #[test]
    fn size_pressure_range_maps_linearly() {
        let p = BrushPreset { size_pressure_range: Some((0.1, 1.0)), ..Default::default() };
        assert!((eval_one(&p, dab(0.5, 0)).diameter - 55.0).abs() < 1e-3);
    }

    #[test]
    fn fade_reaches_minimum_after_steps() {
        let p = BrushPreset { size_jitter: Jitter { amount: 0.0, control: Control::Fade { steps: 10 }, minimum: 0.0 }, ..Default::default() };
        let mut e = DynamicsEval::new(&p, &stroke(), 1);
        assert!((e.eval(&dab(1.0, 0))[0].diameter - 100.0).abs() < 1e-3);
        assert!(e.eval(&dab(1.0, 10))[0].diameter.abs() < 1e-3);
    }

    #[test]
    fn tilt_control_drives_angle() {
        let p = BrushPreset { angle_jitter: Jitter { amount: 0.0, control: Control::PenTilt, minimum: 0.0 }, ..Default::default() };
        let mut d = dab(1.0, 0);
        d.tilt = 0.8;
        d.orientation = 1.2;
        assert!((eval_one(&p, d).angle - 1.2).abs() < 1e-4);
    }

    #[test]
    fn direction_control_rotates_with_stroke() {
        let p = BrushPreset { angle_deg: 10.0, angle_jitter: Jitter { amount: 0.0, control: Control::Direction, minimum: 0.0 }, ..Default::default() };
        let mut d = dab(1.0, 0);
        d.direction = 0.5;
        assert!((eval_one(&p, d).angle - (0.5 + 10f32.to_radians())).abs() < 1e-4);
    }

    #[test]
    fn jitter_is_deterministic_for_seed() {
        let p = BrushPreset { size_jitter: Jitter { amount: 0.8, control: Control::Off, minimum: 0.0 }, ..Default::default() };
        let run = |seed| {
            let mut e = DynamicsEval::new(&p, &stroke(), seed);
            (0..20).map(|i| e.eval(&dab(1.0, i))[0].diameter).collect::<Vec<_>>()
        };
        assert_eq!(run(3), run(3));
        assert_ne!(run(3), run(4));
    }

    #[test]
    fn scatter_count_yields_n_dabs() {
        let p = BrushPreset {
            scatter: Some(Scatter { amount: 1.0, both_axes: true, count: 3, count_jitter: Jitter::default() }),
            ..Default::default()
        };
        assert_eq!(DynamicsEval::new(&p, &stroke(), 1).eval(&dab(1.0, 0)).len(), 3);
    }

    #[test]
    fn zero_jitter_produces_no_variation() {
        let p = BrushPreset::default();
        let mut e = DynamicsEval::new(&p, &stroke(), 9);
        let first = e.eval(&dab(0.7, 0))[0];
        for i in 1..30 {
            let d = e.eval(&dab(0.7, i))[0];
            assert_eq!((d.diameter, d.angle, d.roundness, d.flow, d.color), (first.diameter, first.angle, first.roundness, first.flow, first.color));
        }
    }

    #[test]
    fn flow_pressure_range_scales_flow() {
        let p = BrushPreset { flow_pressure_range: Some((0.0, 1.0)), ..Default::default() };
        assert!((eval_one(&p, dab(0.25, 0)).flow - 0.25).abs() < 1e-4);
    }

    #[test]
    fn diameter_at_matches_unjittered_eval() {
        let p = BrushPreset { size_pressure_range: Some((0.2, 1.0)), ..Default::default() };
        let e = DynamicsEval::new(&p, &stroke(), 1);
        assert!((e.diameter_at(&dab(0.5, 0)) - 60.0).abs() < 1e-3);
    }
}
