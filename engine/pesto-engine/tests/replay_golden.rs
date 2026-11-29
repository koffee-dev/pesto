use glam::{UVec2, Vec2};
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::record::{replay_to_rgba, Recording};
use pesto_engine::runtime::Command;
use pesto_engine::test_support::assert_golden;

/// A small scripted sketch: three strokes with varying pressure and one undo.
fn sketch() -> Recording {
    let mut r = Recording::new(UVec2::new(320, 200));
    r.push(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 10.0, flow: 0.7, opacity: 1.0, smoothing: 40.0 });
    for (k, color) in [[0.1, 0.1, 0.1, 1.0], [0.8, 0.2, 0.2, 1.0], [0.2, 0.4, 0.9, 1.0]].into_iter().enumerate() {
        r.push(Command::SetColor(color));
        let samples: Vec<InputSample> = (0..40)
            .map(|i| {
                let t = i as f32 / 39.0;
                InputSample {
                    pos: Vec2::new(20.0 + t * 280.0, 50.0 + k as f32 * 50.0 + (t * 9.0).sin() * 20.0),
                    pressure: (t * std::f32::consts::PI).sin(),
                    tilt: 0.0,
                    orientation: 0.0,
                    time_ns: (i as i64) * 6_000_000,
                }
            })
            .collect();
        r.push(Command::Stroke { phase: StrokePhase::Down, tool: ToolKind::Stylus, samples: samples[..1].to_vec(), predicted: vec![] });
        r.push(Command::Stroke { phase: StrokePhase::Move, tool: ToolKind::Stylus, samples: samples[1..39].to_vec(), predicted: vec![] });
        r.push(Command::Stroke { phase: StrokePhase::Up, tool: ToolKind::Stylus, samples: samples[39..].to_vec(), predicted: vec![] });
    }
    r.push(Command::Undo);
    r
}

#[test]
fn recording_roundtrips_through_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sketch.pinput");
    let r = sketch();
    r.save(&path).unwrap();
    assert_eq!(Recording::load(&path).unwrap(), r);
}

#[test]
fn recording_replay_is_bit_identical() {
    let r = sketch();
    assert_eq!(replay_to_rgba(&r, None).unwrap(), replay_to_rgba(&r, None).unwrap());
}

#[test]
fn replay_golden_sketch() {
    let r = sketch();
    let px = replay_to_rgba(&r, None).unwrap();
    assert_golden("sketch", 320, 200, &px, 2);
}

/// Some pens report pressure 0 on the lift-off event; that must not taper the stroke's end.
#[test]
fn zero_pressure_lift_event_does_not_taper_the_end() {
    let render = |up_pressure: f32| {
        let mut r = Recording::new(UVec2::new(200, 80));
        r.push(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 16.0, flow: 1.0, opacity: 1.0, smoothing: 30.0 });
        let s = |i: i64, p: f32| InputSample { pos: Vec2::new(20.0 + i as f32 * 8.0, 40.0), pressure: p, tilt: 0.0, orientation: 0.0, time_ns: i * 8_000_000 };
        r.push(Command::Stroke { phase: StrokePhase::Down, tool: ToolKind::Stylus, samples: vec![s(0, 0.8)], predicted: vec![] });
        r.push(Command::Stroke { phase: StrokePhase::Move, tool: ToolKind::Stylus, samples: (1..20).map(|i| s(i, 0.8)).collect(), predicted: vec![] });
        r.push(Command::Stroke { phase: StrokePhase::Up, tool: ToolKind::Stylus, samples: vec![s(20, up_pressure)], predicted: vec![] });
        replay_to_rgba(&r, None).unwrap()
    };
    assert_eq!(render(0.0), render(0.8));
}
