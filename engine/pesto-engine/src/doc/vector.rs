//! Vector layers: strokes stored as centre-line curves, not pixels.
//!
//! A [`VectorStroke`] keeps the smoothed pointer knots (canvas px, pressure), the brush that drew
//! it, its colour/size/opacity and a copy of the brush's [`VectorStyle`]. Rendering sweeps the
//! brush's nib along a centripetal Catmull-Rom spline through the knots and emits evenly spaced
//! dabs; the dab pipeline rasterises them into the layer's tile cache (the same cache the
//! compositor reads), so a stroke can be re-rendered at any resolution from the stored data.
//!
//! Vector strokes are edited as geometry: the vector eraser removes whole strokes it touches and
//! any later change re-renders the layer from its stroke list.

use crate::brush::{DabParams, VectorStyle};
use crate::stroke::spline;
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// One knot of a vector stroke's centre line.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorPoint {
    pub x: f32,
    pub y: f32,
    /// Pressure after the global pressure curve, 0..1.
    pub pressure: f32,
}

impl VectorPoint {
    pub fn pos(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }
}

/// A finished vector stroke. `style` is copied from the brush when the stroke is drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VectorStroke {
    pub id: u64,
    /// Preset id the stroke was drawn with (for the brush name and future edits).
    #[serde(default)]
    pub brush: String,
    /// Straight sRGB-encoded colour.
    pub color: [f32; 4],
    /// Brush diameter in canvas px.
    pub size_px: f32,
    /// Brush opacity 0..1 (colour alpha is already folded into this).
    #[serde(default = "one")]
    pub opacity: f32,
    /// Centre line, in canvas px.
    pub points: Vec<VectorPoint>,
    #[serde(default)]
    pub style: VectorStyle,
}

fn one() -> f32 {
    1.0
}

impl VectorStroke {
    /// Full nib width in canvas px at `pressure`, before taper.
    pub fn width_at(&self, pressure: f32) -> f32 {
        width_at(&self.style, self.size_px, pressure)
    }
}

/// Nib width for `pressure`: the style's pressure range and minimum width applied to `size`.
pub fn width_at(style: &VectorStyle, size: f32, pressure: f32) -> f32 {
    let p = pressure.clamp(0.0, 1.0);
    let by_pressure = 1.0 - (1.0 - p) * style.pressure.clamp(0.0, 1.0);
    let min = style.min_width.clamp(0.0, 1.0);
    size * (min + (1.0 - min) * by_pressure)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Taper multiplier at arc distance `d` of a stroke `length` long.
pub fn taper_at(d: f32, length: f32, begin: f32, end: f32) -> f32 {
    let mut f = 1.0;
    let b = begin.clamp(0.0, 1.0) * length;
    if b > 0.01 && d < b {
        f *= 0.06 + 0.94 * smooth(d / b);
    }
    let e = end.clamp(0.0, 1.0) * length;
    let from_end = length - d;
    if e > 0.01 && from_end < e {
        f *= 0.06 + 0.94 * smooth(from_end / e);
    }
    f
}

/// The centre line densified to pieces of at most ~1 px, with pressure interpolated.
pub fn densify(points: &[VectorPoint]) -> Vec<(Vec2, f32)> {
    if points.is_empty() {
        return Vec::new();
    }
    if points.len() == 1 {
        return vec![(points[0].pos(), points[0].pressure)];
    }
    let mut out: Vec<(Vec2, f32)> = Vec::with_capacity(points.len() * 4);
    for i in 0..points.len() - 1 {
        let a = points[i];
        let b = points[i + 1];
        let (p0, p3) = (
            if i > 0 { points[i - 1].pos() } else { 2.0 * a.pos() - b.pos() },
            if i + 2 < points.len() { points[i + 2].pos() } else { 2.0 * b.pos() - a.pos() },
        );
        for (u, pos) in spline::subdivide(p0, a.pos(), b.pos(), p3) {
            if i > 0 && u == 0.0 {
                continue; // the shared end point was emitted by the previous segment
            }
            out.push((pos, a.pressure + (b.pressure - a.pressure) * u));
        }
    }
    out
}

/// Longest distance between emitted dabs as a fraction of the nib diameter.
const DAB_SPACING_FRAC: f32 = 0.08;
/// Floor for the distance between dabs, px (keeps tiny brushes from emitting millions of dabs).
const MIN_DAB_GAP_PX: f32 = 0.5;
/// Safety cap per stroke.
const MAX_DABS: usize = 60_000;

/// Dabs that rasterise `stroke`: a fixed-angle elliptical nib swept along the spline, tapered at
/// the ends. Colour alpha is 1 here; [`VectorStroke::opacity`] carries it (the renderer applies the
/// stroke opacity once at merge time, so overlapping dabs never darken).
pub fn dabs(stroke: &VectorStroke) -> Vec<DabParams> {
    dabs_inner(&stroke.points, &stroke.style, stroke.size_px, stroke.color, true)
}

/// Dabs for the live preview of a stroke still being drawn: no taper (the final stroke is rendered
/// with it on lift-off, so the ends do not jump while the path is still growing).
pub fn preview_dabs(points: &[VectorPoint], style: &VectorStyle, size: f32, color: [f32; 4]) -> Vec<DabParams> {
    dabs_inner(points, style, size, color, false)
}

fn dabs_inner(points: &[VectorPoint], style: &VectorStyle, size: f32, color: [f32; 4], tapered: bool) -> Vec<DabParams> {
    let dense = densify(points);
    if dense.is_empty() {
        return Vec::new();
    }
    let mut cum = vec![0.0f32; dense.len()];
    for i in 1..dense.len() {
        cum[i] = cum[i - 1] + (dense[i].0 - dense[i - 1].0).length();
    }
    let total = cum.last().copied().unwrap_or(0.0);
    let angle = style.angle_deg.to_radians();
    let roundness = style.roundness.clamp(0.02, 1.0);
    let mut out = Vec::with_capacity((total.max(1.0) / MIN_DAB_GAP_PX) as usize + 2);
    let push = |pos: Vec2, pressure: f32, d: f32, out: &mut Vec<DabParams>| {
        let mut diameter = width_at(style, size, pressure);
        if tapered {
            diameter *= taper_at(d, total, style.begin_taper, style.end_taper);
        }
        out.push(DabParams {
            pos,
            diameter: diameter.max(0.1),
            angle,
            roundness,
            flow: 1.0,
            opacity_scale: 1.0,
            color: [color[0], color[1], color[2], 1.0],
            texture_depth: 0.0,
        });
    };
    if dense.len() == 1 {
        push(dense[0].0, dense[0].1, 0.0, &mut out);
        return out;
    }
    // Walk the densified path once, emitting a dab exactly every `next` px. (The previous version
    // stepped in 0.25 px increments, which cost 4x the work on every re-render.)
    let mut next = 0.0f32;
    for i in 1..dense.len() {
        let (a, pa) = dense[i - 1];
        let (b, pb) = dense[i];
        let seg = (b - a).length();
        if seg <= f32::EPSILON {
            continue;
        }
        while next <= cum[i] {
            let t = ((next - cum[i - 1]) / seg).clamp(0.0, 1.0);
            let pressure = pa + (pb - pa) * t;
            push(a + (b - a) * t, pressure, next, &mut out);
            let diameter = width_at(style, size, pressure);
            next += (diameter * DAB_SPACING_FRAC).max(MIN_DAB_GAP_PX);
            if out.len() >= MAX_DABS {
                return out;
            }
        }
    }
    // The end of the stroke always gets a dab, so the taper finishes at the last knot.
    if let Some(&(pos, p)) = dense.last() {
        if out.last().is_none_or(|d| (d.pos - pos).length() > 0.5) {
            push(pos, p, total, &mut out);
        }
    }
    out
}

fn point_segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 <= f32::EPSILON {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// Whether an eraser path (`path`, canvas px) touches `stroke`: any path point within the nib's
/// half width plus `path_radius` of the centre line.
pub fn touched_by(stroke: &VectorStroke, path: &[VectorPoint], path_radius: f32) -> bool {
    if stroke.points.is_empty() || path.is_empty() {
        return false;
    }
    let (min, max) = bounds(stroke);
    for p in path {
        let pp = p.pos();
        if pp.x + path_radius < min.x || pp.y + path_radius < min.y || pp.x - path_radius > max.x || pp.y - path_radius > max.y {
            continue;
        }
        if stroke.points.len() == 1 {
            let half = stroke.width_at(stroke.points[0].pressure) * 0.5;
            if (pp - stroke.points[0].pos()).length() <= half + path_radius {
                return true;
            }
            continue;
        }
        for w in stroke.points.windows(2) {
            let half = stroke.width_at((w[0].pressure + w[1].pressure) * 0.5) * 0.5;
            if point_segment_distance(pp, w[0].pos(), w[1].pos()) <= half + path_radius {
                return true;
            }
        }
    }
    false
}

/// Axis-aligned bounds of a stroke, padded by its widest nib half.
pub fn bounds(stroke: &VectorStroke) -> (Vec2, Vec2) {
    let mut min = Vec2::splat(f32::MAX);
    let mut max = Vec2::splat(f32::MIN);
    for p in &stroke.points {
        min = min.min(p.pos());
        max = max.max(p.pos());
    }
    if stroke.points.is_empty() {
        return (min, max);
    }
    let pad = stroke.size_px * 0.5 + 2.0;
    (min - Vec2::splat(pad), max + Vec2::splat(pad))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(points: &[(f32, f32, f32)]) -> VectorStroke {
        VectorStroke {
            id: 1,
            brush: "pesto.vector.round".into(),
            color: [0.0, 0.0, 0.0, 1.0],
            size_px: 10.0,
            opacity: 1.0,
            points: points.iter().map(|&(x, y, pressure)| VectorPoint { x, y, pressure }).collect(),
            style: VectorStyle::default(),
        }
    }

    #[test]
    fn width_follows_pressure_with_a_floor() {
        let style = VectorStyle { pressure: 1.0, min_width: 0.1, ..Default::default() };
        assert!((width_at(&style, 100.0, 1.0) - 100.0).abs() < 0.01);
        assert!((width_at(&style, 100.0, 0.0) - 10.0).abs() < 0.01);
        let flat = VectorStyle { pressure: 0.0, ..Default::default() };
        assert!((width_at(&flat, 100.0, 0.2) - 100.0).abs() < 0.01);
    }

    #[test]
    fn taper_narrows_both_ends() {
        let len = 100.0;
        assert!((taper_at(50.0, len, 0.2, 0.2) - 1.0).abs() < 0.001);
        assert!(taper_at(0.0, len, 0.2, 0.2) < 0.1);
        assert!(taper_at(100.0, len, 0.2, 0.2) < 0.1);
        assert!(taper_at(10.0, len, 0.2, 0.0) < 1.0);
    }

    #[test]
    fn densify_passes_through_knots_and_adds_points() {
        let s = stroke(&[(0.0, 0.0, 1.0), (50.0, 0.0, 1.0), (100.0, 40.0, 0.5)]);
        let d = densify(&s.points);
        assert!(d.len() > s.points.len() * 10, "densified: {}", d.len());
        assert!((d.first().unwrap().0 - Vec2::ZERO).length() < 1e-3);
        assert!((d.last().unwrap().0 - Vec2::new(100.0, 40.0)).length() < 1e-3);
        assert!((d.last().unwrap().1 - 0.5).abs() < 1e-3);
    }

    #[test]
    fn dabs_cover_the_line_and_end_at_the_last_knot() {
        let s = stroke(&[(0.0, 0.0, 1.0), (200.0, 0.0, 1.0)]);
        let d = dabs(&s);
        assert!(d.len() > 20, "dabs: {}", d.len());
        assert!((d.first().unwrap().pos - Vec2::ZERO).length() < 0.6);
        assert!((d.last().unwrap().pos - Vec2::new(200.0, 0.0)).length() < 0.6);
        assert!(d.iter().all(|d| d.diameter > 1.0));
    }

    #[test]
    fn single_tap_is_one_dab() {
        let s = stroke(&[(5.0, 6.0, 0.5)]);
        let d = dabs(&s);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].pos, Vec2::new(5.0, 6.0));
    }

    #[test]
    fn eraser_touches_only_near_strokes() {
        let s = stroke(&[(0.0, 0.0, 1.0), (100.0, 0.0, 1.0)]);
        let near = [VectorPoint { x: 50.0, y: 3.0, pressure: 1.0 }];
        let far = [VectorPoint { x: 50.0, y: 40.0, pressure: 1.0 }];
        assert!(touched_by(&s, &near, 1.0));
        assert!(!touched_by(&s, &far, 1.0));
    }
}
