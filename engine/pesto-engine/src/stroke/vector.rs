//! Turns pointer samples into a vector stroke's centre line.
//!
//! Mirrors the start of the dab pipeline (first-sample pressure fix, pressure curve, smoothing) but
//! stops at the smoothed knots: vector rendering happens later, from the stored curve, so the
//! resolution of the raster never has to be chosen here.

use super::smoothing::{FPoint, Smoother};
use crate::doc::vector::VectorPoint;
use crate::input::InputSample;
use crate::pressure::PressureLut;

/// Knots closer than this to the previous one are dropped (keeps the spline well-defined).
const MIN_POINT_GAP_PX: f32 = 0.05;
/// Samples held back for the first-sample pressure fix.
const HELD_SAMPLES: usize = 2;

pub struct VectorBuilder {
    smoother: Smoother,
    held: Vec<InputSample>,
    holding: bool,
    points: Vec<VectorPoint>,
    last_raw: Option<FPoint>,
}

impl VectorBuilder {
    pub fn new(smoothing: f32) -> Self {
        Self { smoother: Smoother::new(smoothing), held: Vec::with_capacity(HELD_SAMPLES + 1), holding: true, points: Vec::new(), last_raw: None }
    }

    fn add(&mut self, f: FPoint) {
        if let Some(last) = self.points.last() {
            if (f.pos - last.pos()).length() < MIN_POINT_GAP_PX {
                return;
            }
        }
        self.points.push(VectorPoint { x: f.pos.x, y: f.pos.y, pressure: f.pressure.clamp(0.0, 1.0) });
    }

    /// Feeds one real sample. `fixed` overrides pressure for mouse/finger input.
    pub fn push(&mut self, s: InputSample, lut: &PressureLut, fixed: Option<f32>) {
        if self.holding {
            self.held.push(s);
            if self.held.len() > HELD_SAMPLES {
                self.release_held(s.pressure.max(self.held[HELD_SAMPLES].pressure), lut, fixed);
            }
            return;
        }
        self.process(s, lut, fixed);
    }

    fn release_held(&mut self, reference: f32, lut: &PressureLut, fixed: Option<f32>) {
        self.holding = false;
        let held = std::mem::take(&mut self.held);
        for (i, mut s) in held.into_iter().enumerate() {
            if i < HELD_SAMPLES {
                s.pressure = s.pressure.max(reference);
            }
            self.process(s, lut, fixed);
        }
    }

    fn process(&mut self, s: InputSample, lut: &PressureLut, fixed: Option<f32>) {
        let pressure = fixed.unwrap_or_else(|| lut.map(s.pressure));
        let raw = FPoint { pos: s.pos, pressure, tilt: s.tilt, orientation: s.orientation, time_s: s.time_ns as f64 * 1e-9, velocity: 0.0 };
        self.last_raw = Some(raw);
        let f = self.smoother.step(raw);
        self.add(f);
    }

    /// Pen-up: the smoothed knots plus a straight catch-up to the real last sample.
    pub fn finish(&mut self, lut: &PressureLut, fixed: Option<f32>) -> Vec<VectorPoint> {
        if self.holding {
            let p = self.held.iter().map(|h| h.pressure).fold(0.0, f32::max);
            self.release_held(p, lut, fixed);
        }
        if let (Some(last), Some(raw)) = (self.points.last().copied(), self.last_raw) {
            let gap = (raw.pos - last.pos()).length();
            if gap > MIN_POINT_GAP_PX {
                self.add(raw);
            }
        }
        std::mem::take(&mut self.points)
    }

    /// The knots collected so far (the live preview while a vector stroke is in progress).
    pub fn points(&self) -> &[VectorPoint] {
        &self.points
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pressure::{PressureCurve, PressurePreset};
    use glam::Vec2;

    fn sample(x: f32, pressure: f32, i: i64) -> InputSample {
        InputSample { pos: Vec2::new(x, 0.0), pressure, tilt: 0.0, orientation: 0.0, time_ns: i * 4_000_000 }
    }

    #[test]
    fn straight_line_keeps_its_knots() {
        let lut = PressureCurve::preset(PressurePreset::Medium).bake();
        let mut b = VectorBuilder::new(0.0);
        for i in 0..10 {
            b.push(sample(i as f32 * 10.0, 0.6, i), &lut, None);
        }
        let points = b.finish(&lut, None);
        assert!(points.len() >= 8, "{} points", points.len());
        assert!(points.iter().all(|p| (p.y).abs() < 0.01));
        assert!((points.last().unwrap().x - 90.0).abs() < 0.01);
    }

    #[test]
    fn first_samples_get_the_reference_pressure() {
        let lut = PressureCurve::preset(PressurePreset::Medium).bake();
        let mut b = VectorBuilder::new(0.0);
        for (i, pressure) in [0.0f32, 0.0, 0.8, 0.8].into_iter().enumerate() {
            b.push(sample(i as f32 * 5.0, pressure, i as i64), &lut, None);
        }
        let points = b.finish(&lut, None);
        assert!(points[0].pressure > 0.4, "first knot pressure {}", points[0].pressure);
    }

    #[test]
    fn a_single_tap_is_a_dot() {
        let lut = PressureCurve::preset(PressurePreset::Medium).bake();
        let mut b = VectorBuilder::new(50.0);
        b.push(sample(12.0, 0.5, 0), &lut, None);
        let points = b.finish(&lut, None);
        assert_eq!(points.len(), 1);
        assert!((points[0].x - 12.0).abs() < 0.01);
    }
}
