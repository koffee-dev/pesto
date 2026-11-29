//! Global stylus pressure curve (Fresco: App settings → Input → stylus pressure).

use glam::Vec2;
use serde::{Deserialize, Serialize};

pub const LUT_SIZE: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PressurePreset {
    Light,
    Medium,
    Firm,
}

/// Control points in 0..1 x 0..1, interpolated with a monotone cubic (Fritsch-Carlson).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PressureCurve {
    pub points: Vec<Vec2>,
}

/// Baked curve: `map(p)` is a table lookup with linear interpolation.
#[derive(Clone, Debug, PartialEq)]
pub struct PressureLut(pub [f32; LUT_SIZE]);

impl PressureCurve {
    pub fn preset(p: PressurePreset) -> Self {
        let pts: &[(f32, f32)] = match p {
            PressurePreset::Light => &[(0.0, 0.0), (0.35, 0.55), (1.0, 1.0)],
            PressurePreset::Medium => &[(0.0, 0.0), (1.0, 1.0)],
            PressurePreset::Firm => &[(0.0, 0.0), (0.6, 0.4), (1.0, 1.0)],
        };
        Self { points: pts.iter().map(|&(x, y)| Vec2::new(x, y)).collect() }
    }

    /// Sorted, clamped knots spanning x = 0..1 with non-decreasing y.
    fn knots(&self) -> Vec<Vec2> {
        let mut k: Vec<Vec2> = self.points.iter().map(|p| p.clamp(Vec2::ZERO, Vec2::ONE)).collect();
        k.sort_by(|a, b| a.x.total_cmp(&b.x));
        k.dedup_by(|a, b| (a.x - b.x).abs() < 1e-6);
        if k.first().map_or(true, |p| p.x > 0.0) {
            k.insert(0, Vec2::ZERO);
        }
        if k.last().map_or(true, |p| p.x < 1.0) {
            k.push(Vec2::ONE);
        }
        for i in 1..k.len() {
            k[i].y = k[i].y.max(k[i - 1].y);
        }
        k
    }

    pub fn bake(&self) -> PressureLut {
        let k = self.knots();
        let n = k.len();
        let d: Vec<f32> = (0..n - 1).map(|i| (k[i + 1].y - k[i].y) / (k[i + 1].x - k[i].x)).collect();
        // Fritsch-Carlson tangents.
        let mut m = vec![0.0f32; n];
        m[0] = d[0];
        m[n - 1] = d[n - 2];
        for i in 1..n - 1 {
            m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) * 0.5 };
        }
        for i in 0..n - 1 {
            if d[i] == 0.0 {
                m[i] = 0.0;
                m[i + 1] = 0.0;
                continue;
            }
            let a = m[i] / d[i];
            let b = m[i + 1] / d[i];
            let s = a * a + b * b;
            if s > 9.0 {
                let t = 3.0 / s.sqrt();
                m[i] = t * a * d[i];
                m[i + 1] = t * b * d[i];
            }
        }
        let mut lut = [0.0f32; LUT_SIZE];
        let mut seg = 0;
        for (j, out) in lut.iter_mut().enumerate() {
            let x = j as f32 / (LUT_SIZE - 1) as f32;
            while seg < n - 2 && x > k[seg + 1].x {
                seg += 1;
            }
            let h = k[seg + 1].x - k[seg].x;
            let t = ((x - k[seg].x) / h).clamp(0.0, 1.0);
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * k[seg].y
                + (t3 - 2.0 * t2 + t) * h * m[seg]
                + (-2.0 * t3 + 3.0 * t2) * k[seg + 1].y
                + (t3 - t2) * h * m[seg + 1];
            *out = y.clamp(0.0, 1.0);
        }
        PressureLut(lut)
    }
}

impl PressureLut {
    pub fn map(&self, p: f32) -> f32 {
        let f = p.clamp(0.0, 1.0) * (LUT_SIZE - 1) as f32;
        let i = (f as usize).min(LUT_SIZE - 2);
        let t = f - i as f32;
        self.0[i] + (self.0[i + 1] - self.0[i]) * t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lut(p: PressurePreset) -> PressureLut {
        PressureCurve::preset(p).bake()
    }

    #[test]
    fn medium_curve_is_identity() {
        let l = lut(PressurePreset::Medium);
        for i in 0..=20 {
            let x = i as f32 * 0.05;
            assert!((l.map(x) - x).abs() < 1e-3, "x {x} -> {}", l.map(x));
        }
    }

    #[test]
    fn curve_is_monotone_for_all_presets() {
        for p in [PressurePreset::Light, PressurePreset::Medium, PressurePreset::Firm] {
            let l = lut(p);
            for w in l.0.windows(2) {
                assert!(w[1] >= w[0], "{p:?} not monotone");
            }
        }
    }

    #[test]
    fn light_curve_is_above_identity_at_midpoint() {
        assert!(lut(PressurePreset::Light).map(0.5) > 0.5);
    }

    #[test]
    fn firm_curve_below_identity_at_midpoint() {
        assert!(lut(PressurePreset::Firm).map(0.5) < 0.5);
    }

    #[test]
    fn map_clamps_out_of_range_input() {
        let l = lut(PressurePreset::Light);
        assert_eq!(l.map(-1.0), l.map(0.0));
        assert_eq!(l.map(2.0), l.map(1.0));
    }

    #[test]
    fn custom_points_are_sorted_and_monotone() {
        let c = PressureCurve { points: vec![Vec2::new(0.8, 0.9), Vec2::new(0.2, 0.6)] };
        let l = c.bake();
        for w in l.0.windows(2) {
            assert!(w[1] >= w[0]);
        }
        assert!((l.map(0.2) - 0.6).abs() < 0.01);
    }
}
