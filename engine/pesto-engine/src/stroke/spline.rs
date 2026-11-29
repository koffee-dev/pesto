//! Centripetal Catmull-Rom interpolation (alpha = 0.5): no cusps or self-loops on fast strokes.

use glam::Vec2;

/// Maximum length of the straight pieces a segment is cut into for arc-length walking.
pub const PIECE_PX: f32 = 1.0;

fn knot(a: Vec2, b: Vec2) -> f32 {
    (b - a).length().sqrt().max(1e-4)
}

/// Point on the centripetal Catmull-Rom segment p1..p2 at parameter u in 0..1 (Barry-Goldman).
pub fn eval(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2, u: f32) -> Vec2 {
    let t0 = 0.0;
    let t1 = t0 + knot(p0, p1);
    let t2 = t1 + knot(p1, p2);
    let t3 = t2 + knot(p2, p3);
    let t = t1 + (t2 - t1) * u;
    let lerp = |a: Vec2, b: Vec2, ta: f32, tb: f32| a * ((tb - t) / (tb - ta)) + b * ((t - ta) / (tb - ta));
    let a1 = lerp(p0, p1, t0, t1);
    let a2 = lerp(p1, p2, t1, t2);
    let a3 = lerp(p2, p3, t2, t3);
    let b1 = lerp(a1, a2, t0, t2);
    let b2 = lerp(a2, a3, t1, t3);
    lerp(b1, b2, t1, t2)
}

/// Samples segment p1..p2 into (u, point) pairs, including both ends, with pieces of at most PIECE_PX.
pub fn subdivide(p0: Vec2, p1: Vec2, p2: Vec2, p3: Vec2) -> Vec<(f32, Vec2)> {
    let chord = (p2 - p1).length();
    // Curves are longer than their chord; 1.5x covers the bends a 4-point segment can make.
    let n = ((chord * 1.5 / PIECE_PX).ceil() as usize).max(1);
    (0..=n)
        .map(|i| {
            let u = i as f32 / n as f32;
            let p = if i == 0 { p1 } else if i == n { p2 } else { eval(p0, p1, p2, p3, u) };
            (u, p)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_passes_through_its_end_points() {
        let (p0, p1, p2, p3) = (Vec2::new(0.0, 0.0), Vec2::new(10.0, 5.0), Vec2::new(20.0, -3.0), Vec2::new(30.0, 8.0));
        assert!((eval(p0, p1, p2, p3, 0.0) - p1).length() < 1e-4);
        assert!((eval(p0, p1, p2, p3, 1.0) - p2).length() < 1e-4);
    }

    #[test]
    fn collinear_points_stay_on_the_line() {
        let s = subdivide(Vec2::new(0.0, 1.0), Vec2::new(3.0, 1.0), Vec2::new(17.0, 1.0), Vec2::new(18.0, 1.0));
        assert!(s.iter().all(|(_, p)| (p.y - 1.0).abs() < 1e-4));
    }
}
