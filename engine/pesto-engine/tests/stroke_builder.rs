use glam::Vec2;
use pesto_engine::input::InputSample;
use pesto_engine::pressure::{PressureCurve, PressurePreset};
use pesto_engine::stroke::{DabPoint, StrokeBuilder, StrokeSettings};

fn sample(x: f32, y: f32, p: f32, t_ms: f64) -> InputSample {
    InputSample { pos: Vec2::new(x, y), pressure: p, tilt: 0.0, orientation: 0.0, time_ns: (t_ms * 1e6) as i64 }
}

fn builder(smoothing: f32, diameter: f32, spacing: f32) -> StrokeBuilder {
    let settings = StrokeSettings { smoothing, spacing_frac: spacing, base_diameter: diameter, fixed_pressure: None };
    StrokeBuilder::new(settings, &PressureCurve::preset(PressurePreset::Medium).bake())
}

fn run(b: &mut StrokeBuilder, samples: &[InputSample]) -> Vec<DabPoint> {
    let mut out = Vec::new();
    for s in samples {
        out.extend(b.push(*s));
    }
    out.extend(b.finish());
    out
}

fn line_samples() -> Vec<InputSample> {
    // 0..100 px along x with uneven gaps and times.
    let xs = [0.0, 1.0, 7.5, 8.0, 21.0, 22.5, 40.0, 41.0, 63.3, 77.0, 78.0, 99.0, 100.0];
    xs.iter().enumerate().map(|(i, &x)| sample(x, 50.0, 0.8, i as f64 * 4.0)).collect()
}

#[test]
fn single_tap_produces_exactly_one_dab() {
    let mut b = builder(50.0, 10.0, 0.25);
    let dabs = run(&mut b, &[sample(30.0, 40.0, 0.5, 0.0), sample(30.0, 40.0, 0.5, 30.0)]);
    assert_eq!(dabs.len(), 1);
    assert!((dabs[0].pos - Vec2::new(30.0, 40.0)).length() < 1e-3);
}

#[test]
fn straight_line_spacing_is_exact() {
    let mut b = builder(0.0, 10.0, 0.25);
    let dabs = run(&mut b, &line_samples());
    assert!(dabs.len() >= 40, "only {} dabs", dabs.len());
    for w in dabs.windows(2) {
        let d = (w[1].pos - w[0].pos).length();
        assert!((d - 2.5).abs() <= 0.01, "gap {d}");
    }
}

#[test]
fn spacing_never_below_half_pixel() {
    let mut b = builder(0.0, 0.5, 0.01);
    let dabs = run(&mut b, &line_samples());
    for w in dabs.windows(2) {
        assert!((w[1].pos - w[0].pos).length() >= 0.5 - 1e-4);
    }
}

#[test]
fn smoothing_tail_reaches_last_sample() {
    let mut b = builder(100.0, 4.0, 0.1);
    let dabs = run(&mut b, &line_samples());
    let last = dabs.last().unwrap().pos;
    assert!((last - Vec2::new(100.0, 50.0)).length() <= 0.5, "tail ended at {last}");
}

#[test]
fn smoothing_tail_does_not_jump() {
    // spacing 0.1 x diameter 8 = 0.8 px (above the 0.5 px floor).
    let mut b = builder(100.0, 8.0, 0.1);
    let dabs = run(&mut b, &line_samples());
    for w in dabs.windows(2) {
        assert!((w[1].pos - w[0].pos).length() <= 0.8 + 0.01);
    }
}

#[test]
fn fast_circle_stays_round() {
    let n = 14;
    let samples: Vec<_> = (0..n)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 12.0;
            sample(300.0 + 200.0 * a.cos(), 300.0 + 200.0 * a.sin(), 0.7, i as f64 * 4.0)
        })
        .collect();
    let mut b = builder(0.0, 8.0, 0.1);
    let dabs = run(&mut b, &samples);
    // Skip the first and last segment, which use phantom end points.
    let inner: Vec<_> = dabs.iter().filter(|d| {
        let a = (d.pos.y - 300.0).atan2(d.pos.x - 300.0).rem_euclid(std::f32::consts::TAU);
        a > std::f32::consts::TAU / 12.0 && a < std::f32::consts::TAU * 11.0 / 12.0
    }).collect();
    assert!(inner.len() > 100);
    for d in inner {
        let r = (d.pos - Vec2::splat(300.0)).length();
        assert!((r - 200.0).abs() <= 4.0, "radius {r}");
    }
}

#[test]
fn first_sample_low_pressure_is_lifted() {
    let mut b = builder(0.0, 10.0, 0.25);
    let s = [sample(0.0, 0.0, 0.0, 0.0), sample(3.0, 0.0, 0.02, 4.0), sample(6.0, 0.0, 0.4, 8.0), sample(9.0, 0.0, 0.42, 12.0)];
    let dabs = run(&mut b, &s);
    assert!(dabs[0].pressure >= 0.38, "first dab pressure {}", dabs[0].pressure);
}

#[test]
fn mouse_uses_fixed_pressure() {
    let settings = StrokeSettings { smoothing: 0.0, spacing_frac: 0.25, base_diameter: 10.0, fixed_pressure: Some(1.0) };
    let mut b = StrokeBuilder::new(settings, &PressureCurve::preset(PressurePreset::Medium).bake());
    let dabs = run(&mut b, &line_samples().iter().map(|s| InputSample { pressure: 0.0, ..*s }).collect::<Vec<_>>());
    assert!(dabs.iter().all(|d| d.pressure == 1.0));
}

#[test]
fn predict_does_not_change_committed_output() {
    let samples = line_samples();
    let mut a = builder(30.0, 6.0, 0.2);
    let plain = run(&mut a, &samples);

    let mut b = builder(30.0, 6.0, 0.2);
    let mut with_predict = Vec::new();
    for s in &samples {
        with_predict.extend(b.push(*s));
        let predicted = [InputSample { pos: s.pos + Vec2::new(5.0, 3.0), time_ns: s.time_ns + 8_000_000, ..*s }];
        let _ = b.predict(&predicted);
    }
    with_predict.extend(b.finish());
    assert_eq!(plain, with_predict);
}

#[test]
fn predict_extends_beyond_committed_dabs() {
    let samples = line_samples();
    let mut b = builder(0.0, 6.0, 0.2);
    let mut committed = Vec::new();
    for s in &samples[..8] {
        committed.extend(b.push(*s));
    }
    let predicted = b.predict(&[sample(60.0, 50.0, 0.8, 40.0)]);
    let max_committed = committed.iter().map(|d| d.pos.x).fold(f32::MIN, f32::max);
    assert!(predicted.iter().any(|d| d.pos.x > max_committed + 5.0));
}

#[test]
fn deterministic() {
    let mut a = builder(40.0, 6.0, 0.2);
    let mut b = builder(40.0, 6.0, 0.2);
    assert_eq!(run(&mut a, &line_samples()), run(&mut b, &line_samples()));
}
