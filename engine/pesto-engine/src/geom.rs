//! View transform between screen pixels and canvas pixels.

use glam::{Mat3, Vec2};
use serde::{Deserialize, Serialize};

pub const MIN_ZOOM: f32 = 0.01;
pub const MAX_ZOOM: f32 = 64.0;
/// Fraction of the viewport a fitted canvas fills.
const FIT_MARGIN: f32 = 0.92;

/// Maps canvas pixels to screen pixels: `screen = pan + R(rotation) * zoom * F(flip_x) * canvas`.
/// `pan` is where the canvas origin lands on screen.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewTransform {
    pub pan: Vec2,
    pub zoom: f32,
    pub rotation: f32,
    pub flip_x: bool,
}

impl Default for ViewTransform {
    fn default() -> Self {
        Self { pan: Vec2::ZERO, zoom: 1.0, rotation: 0.0, flip_x: false }
    }
}

impl ViewTransform {
    fn linear(&self, v: Vec2) -> Vec2 {
        let f = if self.flip_x { Vec2::new(-v.x, v.y) } else { v };
        Vec2::from_angle(self.rotation).rotate(f * self.zoom)
    }

    fn linear_inv(&self, v: Vec2) -> Vec2 {
        let r = Vec2::from_angle(-self.rotation).rotate(v) / self.zoom;
        if self.flip_x { Vec2::new(-r.x, r.y) } else { r }
    }

    pub fn canvas_to_screen(&self, p: Vec2) -> Vec2 {
        self.pan + self.linear(p)
    }

    pub fn screen_to_canvas(&self, p: Vec2) -> Vec2 {
        self.linear_inv(p - self.pan)
    }

    /// Canvas-to-screen as a 3x3 affine matrix (for shaders).
    pub fn matrix(&self) -> Mat3 {
        let flip = Mat3::from_scale(Vec2::new(if self.flip_x { -1.0 } else { 1.0 }, 1.0));
        Mat3::from_translation(self.pan)
            * Mat3::from_angle(self.rotation)
            * Mat3::from_scale(Vec2::splat(self.zoom))
            * flip
    }

    /// Multiplies zoom by `factor` (clamped to 1%..6400%) keeping `screen_pt` over the same canvas point.
    pub fn zoom_about(&mut self, screen_pt: Vec2, factor: f32) {
        let anchor = self.screen_to_canvas(screen_pt);
        self.zoom = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        self.pan = screen_pt - self.linear(anchor);
    }

    /// Rotates by `delta` radians keeping `screen_pt` over the same canvas point.
    pub fn rotate_about(&mut self, screen_pt: Vec2, delta: f32) {
        let anchor = self.screen_to_canvas(screen_pt);
        self.rotation += delta;
        self.pan = screen_pt - self.linear(anchor);
    }

    /// Unrotated, unflipped view showing the whole canvas centred in the viewport.
    pub fn fit(canvas: Vec2, viewport: Vec2) -> Self {
        let zoom = ((viewport.x / canvas.x).min(viewport.y / canvas.y) * FIT_MARGIN).clamp(MIN_ZOOM, MAX_ZOOM);
        Self { pan: viewport * 0.5 - canvas * 0.5 * zoom, zoom, rotation: 0.0, flip_x: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn approx(a: Vec2, b: Vec2, tol: f32) -> bool {
        (a - b).length() <= tol
    }

    #[test]
    fn view_roundtrip_is_identity() {
        for &zoom in &[0.3f32, 2.0, 17.0] {
            for &flip in &[false, true] {
                let v = ViewTransform { pan: Vec2::new(120.0, -40.0), zoom, rotation: 0.7, flip_x: flip };
                for p in [Vec2::ZERO, Vec2::new(13.5, 900.25), Vec2::new(-300.0, 42.0)] {
                    assert!(approx(v.canvas_to_screen(v.screen_to_canvas(p)), p, 1e-3), "zoom {zoom} flip {flip} p {p}");
                }
            }
        }
    }

    #[test]
    fn zoom_about_keeps_anchor_fixed() {
        let mut v = ViewTransform { pan: Vec2::new(50.0, 60.0), zoom: 1.5, rotation: 0.4, flip_x: true };
        let anchor = Vec2::new(400.0, 300.0);
        let before = v.screen_to_canvas(anchor);
        v.zoom_about(anchor, 2.5);
        assert!(approx(v.canvas_to_screen(before), anchor, 1e-3));
    }

    #[test]
    fn rotate_about_keeps_anchor_fixed() {
        let mut v = ViewTransform::default();
        let anchor = Vec2::new(250.0, 125.0);
        let before = v.screen_to_canvas(anchor);
        v.rotate_about(anchor, PI / 3.0);
        assert!(approx(v.canvas_to_screen(before), anchor, 1e-3));
    }

    #[test]
    fn zoom_clamps_to_1_and_6400_percent() {
        let mut v = ViewTransform::default();
        v.zoom_about(Vec2::ZERO, 1e6);
        assert_eq!(v.zoom, 64.0);
        v.zoom_about(Vec2::ZERO, 1e-9);
        assert_eq!(v.zoom, 0.01);
    }

    #[test]
    fn fit_centres_canvas_inside_viewport() {
        let canvas = Vec2::new(2000.0, 1000.0);
        let viewport = Vec2::new(1000.0, 1000.0);
        let v = ViewTransform::fit(canvas, viewport);
        let centre = v.canvas_to_screen(canvas * 0.5);
        assert!(approx(centre, viewport * 0.5, 1e-3));
        let left = v.canvas_to_screen(Vec2::new(0.0, 500.0));
        assert!(left.x >= 0.0 && left.x < 60.0, "margin {}", left.x);
    }

    #[test]
    fn matrix_matches_canvas_to_screen() {
        let v = ViewTransform { pan: Vec2::new(5.0, 7.0), zoom: 3.0, rotation: 1.1, flip_x: true };
        let p = Vec2::new(10.0, -4.0);
        assert!(approx(v.matrix().transform_point2(p), v.canvas_to_screen(p), 1e-3));
    }
}

/// Integer pixel rectangle, `min` inclusive, `max` exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IRect {
    pub min: glam::IVec2,
    pub max: glam::IVec2,
}

impl IRect {
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { min: glam::IVec2::new(x0, y0), max: glam::IVec2::new(x1, y1) }
    }

    pub fn is_empty(&self) -> bool {
        self.max.x <= self.min.x || self.max.y <= self.min.y
    }

    pub fn width(&self) -> i32 {
        (self.max.x - self.min.x).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.max.y - self.min.y).max(0)
    }

    pub fn intersect(&self, o: &IRect) -> IRect {
        IRect { min: self.min.max(o.min), max: self.max.min(o.max) }
    }
}
