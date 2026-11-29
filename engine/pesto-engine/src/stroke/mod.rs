//! Turns raw pointer samples into evenly spaced dab positions.
//!
//! Pipeline: first-sample pressure fix -> pressure curve -> time-based smoothing ->
//! centripetal Catmull-Rom -> arc-length dab placement. On pen-up the smoothed path is
//! walked to the real last sample so the tail is never lost and never jumps.

pub mod dabber;
pub mod smoothing;
pub mod spline;
pub mod vector;

use crate::input::InputSample;
use crate::pressure::PressureLut;
use dabber::Dabber;
use glam::Vec2;
use smoothing::{FPoint, Smoother};
use std::sync::Arc;

/// Filtered points closer than this to the previous one are dropped (keeps spline knots well-defined).
const MIN_POINT_GAP_PX: f32 = 0.05;
/// Spacing of the straight catch-up points appended on pen-up.
const CATCH_UP_STEP_PX: f32 = 2.0;
/// Number of initial samples held back for the first-sample pressure fix.
const HELD_SAMPLES: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeSettings {
    /// 0..100 (Fresco's Smoothing slider).
    pub smoothing: f32,
    /// Dab spacing as a fraction of the current diameter.
    pub spacing_frac: f32,
    /// Diameter used for spacing unless a diameter function is set.
    pub base_diameter: f32,
    /// Mouse and finger input: use this curve-mapped pressure instead of the sample's.
    pub fixed_pressure: Option<f32>,
}

/// One dab position with the pen state interpolated at that point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DabPoint {
    pub pos: Vec2,
    pub pressure: f32,
    pub tilt: f32,
    pub orientation: f32,
    /// px/s
    pub velocity: f32,
    /// Radians, direction of travel.
    pub direction: f32,
    /// Arc length from the stroke start, px.
    pub distance: f32,
    pub index: u32,
}

pub type DiameterFn = Arc<dyn Fn(&DabPoint) -> f32 + Send + Sync>;

#[derive(Clone)]
pub struct StrokeBuilder {
    settings: StrokeSettings,
    lut: Arc<PressureLut>,
    diameter: DiameterFn,
    held: Vec<InputSample>,
    holding: bool,
    smoother: Smoother,
    last_raw: Option<FPoint>,
    pts: Vec<FPoint>,
    next_seg: usize,
    dabber: Dabber,
}

impl StrokeBuilder {
    pub fn new(settings: StrokeSettings, lut: &PressureLut) -> Self {
        let base = settings.base_diameter;
        Self {
            settings,
            lut: Arc::new(lut.clone()),
            diameter: Arc::new(move |_| base),
            held: Vec::with_capacity(HELD_SAMPLES + 1),
            holding: true,
            smoother: Smoother::new(settings.smoothing),
            last_raw: None,
            pts: Vec::new(),
            next_seg: 0,
            dabber: Dabber::default(),
        }
    }

    /// Sets the dynamic diameter used to space dabs (brush size dynamics).
    pub fn set_diameter_fn(&mut self, f: DiameterFn) {
        self.diameter = f;
    }

    /// Feeds one real sample; returns dabs that are now final.
    pub fn push(&mut self, s: InputSample) -> Vec<DabPoint> {
        let mut out = Vec::new();
        if self.holding {
            self.held.push(s);
            if self.held.len() > HELD_SAMPLES {
                self.release_held(self.held[HELD_SAMPLES].pressure, &mut out);
            }
        } else {
            self.process(s, &mut out);
        }
        out
    }

    /// Dabs for predicted samples plus the not-yet-final tail. Does not change the builder.
    pub fn predict(&self, predicted: &[InputSample]) -> Vec<DabPoint> {
        let mut c = self.clone();
        let mut out = Vec::new();
        for s in predicted {
            out.extend(c.push(*s));
        }
        if c.holding {
            let p = c.held.iter().map(|h| h.pressure).fold(0.0, f32::max);
            c.release_held(p, &mut out);
        }
        c.emit_open(&mut out);
        out
    }

    /// Pen-up: walks to the real last sample and returns the remaining dabs.
    pub fn finish(&mut self) -> Vec<DabPoint> {
        let mut out = Vec::new();
        if self.holding {
            let p = self.held.iter().map(|h| h.pressure).fold(0.0, f32::max);
            self.release_held(p, &mut out);
        }
        if let (Some(last), Some(raw)) = (self.pts.last().copied(), self.last_raw) {
            let gap = (raw.pos - last.pos).length();
            if gap > MIN_POINT_GAP_PX {
                let n = (gap / CATCH_UP_STEP_PX).ceil() as usize;
                for k in 1..=n {
                    let t = k as f32 / n as f32;
                    self.pts.push(FPoint {
                        pos: last.pos.lerp(raw.pos, t),
                        pressure: last.pressure + (raw.pressure - last.pressure) * t,
                        tilt: raw.tilt,
                        orientation: raw.orientation,
                        time_s: last.time_s + (raw.time_s - last.time_s) * t as f64,
                        velocity: last.velocity,
                    });
                }
            }
        }
        self.emit_open(&mut out);
        out
    }

    /// First-sample fix: EMR pens often report near-zero pressure on the first samples.
    fn release_held(&mut self, reference: f32, out: &mut Vec<DabPoint>) {
        self.holding = false;
        let held = std::mem::take(&mut self.held);
        for (i, mut s) in held.into_iter().enumerate() {
            if i < HELD_SAMPLES {
                s.pressure = s.pressure.max(reference);
            }
            self.process(s, out);
        }
    }

    fn process(&mut self, s: InputSample, out: &mut Vec<DabPoint>) {
        let pressure = self.settings.fixed_pressure.unwrap_or_else(|| self.lut.map(s.pressure));
        let raw = FPoint {
            pos: s.pos,
            pressure,
            tilt: s.tilt,
            orientation: s.orientation,
            time_s: s.time_ns as f64 * 1e-9,
            velocity: 0.0,
        };
        self.last_raw = Some(raw);
        let f = self.smoother.step(raw);
        if let Some(prev) = self.pts.last() {
            if (f.pos - prev.pos).length() < MIN_POINT_GAP_PX {
                return;
            }
        }
        self.pts.push(f);
        while self.next_seg + 2 < self.pts.len() {
            self.emit_segment(self.next_seg, out);
            self.next_seg += 1;
        }
    }

    /// Emits every segment not yet emitted, using a phantom end point for the last one.
    fn emit_open(&mut self, out: &mut Vec<DabPoint>) {
        while self.next_seg + 1 < self.pts.len() {
            self.emit_segment(self.next_seg, out);
            self.next_seg += 1;
        }
        if self.dabber.dab_count() == 0 {
            if let Some(&p) = self.pts.first() {
                let diameter = self.diameter.clone();
                let spacing = self.settings.spacing_frac;
                self.dabber.walk(&p, &p, out, &|d| spacing * diameter(d));
            }
        }
    }

    fn emit_segment(&mut self, i: usize, out: &mut Vec<DabPoint>) {
        let (a, b) = (self.pts[i], self.pts[i + 1]);
        let p0 = if i > 0 { self.pts[i - 1].pos } else { 2.0 * a.pos - b.pos };
        let p3 = if i + 2 < self.pts.len() { self.pts[i + 2].pos } else { 2.0 * b.pos - a.pos };
        let pieces = spline::subdivide(p0, a.pos, b.pos, p3);
        let at = |u: f32, pos: Vec2| FPoint {
            pos,
            pressure: a.pressure + (b.pressure - a.pressure) * u,
            tilt: a.tilt + (b.tilt - a.tilt) * u,
            orientation: a.orientation + (b.orientation - a.orientation) * u,
            time_s: a.time_s + (b.time_s - a.time_s) * u as f64,
            velocity: a.velocity + (b.velocity - a.velocity) * u,
        };
        let diameter = self.diameter.clone();
        let spacing = self.settings.spacing_frac;
        let step = move |d: &DabPoint| spacing * diameter(d);
        for w in pieces.windows(2) {
            let (from, to) = (at(w[0].0, w[0].1), at(w[1].0, w[1].1));
            self.dabber.walk(&from, &to, out, &step);
        }
    }
}
