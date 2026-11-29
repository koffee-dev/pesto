//! Time-based exponential smoothing of pointer samples (Fresco's 0..100 Smoothing slider).

use glam::Vec2;

/// Position time constant at Smoothing = 100, in seconds.
pub const MAX_TAU_S: f32 = 0.12;
/// Fixed time constant for pressure, independent of the slider.
pub const PRESSURE_TAU_S: f32 = 0.008;
/// Time constant for the velocity estimate.
pub const VELOCITY_TAU_S: f32 = 0.03;
/// Samples with equal timestamps still advance the filter by this much.
const MIN_DT_S: f32 = 0.0005;

/// A smoothed point on the stroke path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FPoint {
    pub pos: Vec2,
    pub pressure: f32,
    pub tilt: f32,
    pub orientation: f32,
    pub time_s: f64,
    /// px/s
    pub velocity: f32,
}

#[derive(Clone, Debug)]
pub struct Smoother {
    pos_tau: f32,
    last: Option<FPoint>,
}

fn alpha(dt: f32, tau: f32) -> f32 {
    if tau <= 0.0 {
        1.0
    } else {
        1.0 - (-dt / tau).exp()
    }
}

impl Smoother {
    pub fn new(smoothing: f32) -> Self {
        let s = (smoothing / 100.0).clamp(0.0, 1.0);
        Self { pos_tau: s * s * MAX_TAU_S, last: None }
    }

    /// Feeds one raw sample (pressure already curve-mapped) and returns the filtered point.
    pub fn step(&mut self, raw: FPoint) -> FPoint {
        let out = match self.last {
            None => FPoint { velocity: 0.0, ..raw },
            Some(prev) => {
                let dt = ((raw.time_s - prev.time_s) as f32).max(MIN_DT_S);
                let pos = prev.pos + (raw.pos - prev.pos) * alpha(dt, self.pos_tau);
                let pressure = prev.pressure + (raw.pressure - prev.pressure) * alpha(dt, PRESSURE_TAU_S);
                let inst_v = (pos - prev.pos).length() / dt;
                let velocity = prev.velocity + (inst_v - prev.velocity) * alpha(dt, VELOCITY_TAU_S);
                FPoint { pos, pressure, tilt: raw.tilt, orientation: raw.orientation, time_s: raw.time_s, velocity }
            }
        };
        self.last = Some(out);
        out
    }

    pub fn last(&self) -> Option<FPoint> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(x: f32, t: f64) -> FPoint {
        FPoint { pos: Vec2::new(x, 2.0 * x), pressure: 0.5, tilt: 0.0, orientation: 0.0, time_s: t, velocity: 0.0 }
    }

    #[test]
    fn zero_smoothing_passes_positions_through() {
        let mut s = Smoother::new(0.0);
        for (i, x) in [0.0f32, 3.0, 3.5, 40.0, 41.0].iter().enumerate() {
            let out = s.step(fp(*x, i as f64 * 0.004));
            assert_eq!(out.pos, Vec2::new(*x, 2.0 * x));
        }
    }

    #[test]
    fn higher_smoothing_lags_more() {
        let mut lo = Smoother::new(20.0);
        let mut hi = Smoother::new(90.0);
        lo.step(fp(0.0, 0.0));
        hi.step(fp(0.0, 0.0));
        let a = lo.step(fp(100.0, 0.004)).pos.x;
        let b = hi.step(fp(100.0, 0.004)).pos.x;
        assert!(a > b && b > 0.0);
    }
}
