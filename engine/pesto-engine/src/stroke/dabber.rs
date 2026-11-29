//! Places dabs along the stroke path by arc length, carrying leftover distance across pieces.

use super::smoothing::FPoint;
use super::DabPoint;

/// Smallest distance between two dabs, in canvas px.
pub const MIN_STEP_PX: f32 = 0.5;

#[derive(Clone, Debug, Default)]
pub struct Dabber {
    /// Arc distance at which the next dab goes.
    next_at: f32,
    /// Arc distance walked so far.
    dist: f32,
    index: u32,
}

fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let d = (b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    a + d * t
}

impl Dabber {
    pub fn dab_count(&self) -> u32 {
        self.index
    }

    /// Walks the straight piece `from -> to`, appending every dab that falls on it.
    /// `step_for(dab)` returns the distance to the next dab (spacing x diameter), floored at MIN_STEP_PX.
    pub fn walk(&mut self, from: &FPoint, to: &FPoint, out: &mut Vec<DabPoint>, step_for: &dyn Fn(&DabPoint) -> f32) {
        let delta = to.pos - from.pos;
        let len = delta.length();
        let direction = if len > 0.0 { delta.y.atan2(delta.x) } else { out.last().map_or(0.0, |d| d.direction) };
        while self.next_at <= self.dist + len + 1e-5 {
            let t = if len > 0.0 { ((self.next_at - self.dist) / len).clamp(0.0, 1.0) } else { 0.0 };
            let dab = DabPoint {
                pos: from.pos + delta * t,
                pressure: from.pressure + (to.pressure - from.pressure) * t,
                tilt: from.tilt + (to.tilt - from.tilt) * t,
                orientation: lerp_angle(from.orientation, to.orientation, t),
                velocity: from.velocity + (to.velocity - from.velocity) * t,
                direction,
                distance: self.next_at,
                index: self.index,
            };
            out.push(dab);
            self.index += 1;
            self.next_at += step_for(&dab).max(MIN_STEP_PX);
            if len == 0.0 {
                break;
            }
        }
        self.dist += len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    fn fp(x: f32) -> FPoint {
        FPoint { pos: Vec2::new(x, 0.0), pressure: 1.0, tilt: 0.0, orientation: 0.0, time_s: 0.0, velocity: 0.0 }
    }

    #[test]
    fn leftover_distance_carries_across_pieces() {
        let mut d = Dabber::default();
        let mut out = Vec::new();
        let step = |_: &DabPoint| 3.0;
        d.walk(&fp(0.0), &fp(1.0), &mut out, &step);
        d.walk(&fp(1.0), &fp(2.5), &mut out, &step);
        d.walk(&fp(2.5), &fp(7.0), &mut out, &step);
        let xs: Vec<f32> = out.iter().map(|p| p.pos.x).collect();
        assert_eq!(xs, vec![0.0, 3.0, 6.0]);
    }
}
