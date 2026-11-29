use glam::Vec2;
use pesto_engine::brush::library::Library;
use pesto_engine::runtime::Command;
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::record::{replay_to_rgba, Recording};
use std::path::PathBuf;

fn brushes_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets/brushes")
}

const EXPECTED: [&str; 13] = [
    "pesto.basic.hard_round",
    "pesto.basic.soft_round",
    "pesto.basic.hard_round_size_flow",
    "pesto.basic.airbrush",
    "pesto.sketch.pencil",
    "pesto.sketch.tilt_pencil",
    "pesto.ink.pen",
    "pesto.ink.brush_pen",
    "pesto.marker.flat",
    "pesto.dry.charcoal",
    "pesto.dry.chalk",
    "pesto.eraser.hard",
    "pesto.eraser.soft",
];

#[test]
fn library_loads_every_starter_brush() {
    let lib = Library::load_dir(&brushes_dir());
    for id in EXPECTED {
        assert!(lib.presets.iter().any(|p| p.id == id), "missing {id}");
    }
}

#[test]
fn referenced_tips_and_grains_are_present() {
    let lib = Library::load_dir(&brushes_dir());
    for p in &lib.presets {
        if let pesto_engine::brush::TipShape::Bitmap { image } = &p.tip {
            assert!(lib.tips.iter().any(|(n, _)| n == image), "{}: tip {image} missing", p.id);
        }
        if let Some(t) = &p.texture {
            assert!(lib.grains.iter().any(|(n, _)| n == &t.grain), "{}: grain {} missing", p.id, t.grain);
        }
    }
}

#[test]
fn all_builtin_brushes_parse_and_render() {
    for id in EXPECTED {
        let mut r = Recording::new(glam::UVec2::new(200, 100));
        r.push(Command::SetBrush { preset_id: id.into(), size_px: 16.0, flow: 1.0, opacity: 1.0, smoothing: 20.0 });
        r.push(Command::SetColor([0.1, 0.1, 0.1, 1.0]));
        if id.starts_with("pesto.eraser") {
            // Erasers need something to erase: paint first with the default brush.
            r.push(Command::SetBrush { preset_id: "pesto.basic.hard_round".into(), size_px: 40.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
            stroke(&mut r);
            r.push(Command::SetBrush { preset_id: id.into(), size_px: 16.0, flow: 1.0, opacity: 1.0, smoothing: 20.0 });
            r.push(Command::SetEraser(true));
        }
        stroke(&mut r);
        let px = replay_to_rgba(&r, Some(&brushes_dir())).unwrap();
        let painted = px.chunks_exact(4).filter(|p| p[0] < 200).count();
        assert!(painted > 50, "{id} painted only {painted} px");
    }
}

fn stroke(r: &mut Recording) {
    let samples: Vec<InputSample> = (0..30)
        .map(|i| InputSample { pos: Vec2::new(20.0 + i as f32 * 5.5, 50.0), pressure: 0.7, tilt: 0.5, orientation: 0.3, time_ns: i * 5_000_000 })
        .collect();
    r.push(Command::Stroke { phase: StrokePhase::Down, tool: ToolKind::Stylus, samples: samples[..1].to_vec(), predicted: vec![] });
    r.push(Command::Stroke { phase: StrokePhase::Move, tool: ToolKind::Stylus, samples: samples[1..29].to_vec(), predicted: vec![] });
    r.push(Command::Stroke { phase: StrokePhase::Up, tool: ToolKind::Stylus, samples: samples[29..].to_vec(), predicted: vec![] });
}

#[test]
fn tips_and_grains_are_generated_not_copied() {
    // Every image inside the shipped brushes must be listed in the generator's manifest.
    let manifest: Vec<String> = serde_json::from_str(&std::fs::read_to_string(brushes_dir().join("generated-manifest.json")).unwrap()).unwrap();
    let lib = Library::load_dir(&brushes_dir());
    for (name, _) in lib.tips.iter().chain(lib.grains.iter()) {
        assert!(manifest.contains(name), "{name} not produced by make-brushes");
    }
}

/// Writes a sample sheet of every starter brush (pressure ramp 0 -> 1 -> 0) for eyeballing:
/// `cargo test -p pesto-engine --test brush_library brush_sheet -- --ignored`
#[test]
#[ignore]
fn brush_sheet() {
    let (w, row) = (700u32, 56u32);
    let mut r = Recording::new(glam::UVec2::new(w, row * EXPECTED.len() as u32));
    for (k, id) in EXPECTED.iter().enumerate() {
        let erasing = id.starts_with("pesto.eraser");
        let y = row as f32 * (k as f32 + 0.5);
        if erasing {
            r.push(Command::SetEraser(false));
            r.push(Command::SetBrush { preset_id: "pesto.basic.hard_round".into(), size_px: 44.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
            r.push(Command::SetColor([0.25, 0.35, 0.6, 1.0]));
            line(&mut r, y, |_| 1.0);
        }
        let lib = Library::load_dir(&brushes_dir());
        let d = lib.get(id).defaults;
        r.push(Command::SetBrush { preset_id: id.to_string(), size_px: d.size_px.min(40.0), flow: d.flow, opacity: d.opacity, smoothing: d.smoothing });
        r.push(Command::SetColor([0.1, 0.1, 0.12, 1.0]));
        r.push(Command::SetEraser(erasing));
        // Left half: pressure ramp. Right half: full pressure (mouse-like).
        line(&mut r, y, |t| if t < 0.5 { (t * 2.0 * std::f32::consts::FRAC_PI_2).sin() } else { 1.0 });
    }
    let px = replay_to_rgba(&r, Some(&brushes_dir())).unwrap();
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/brush-sheet.png");
    image::RgbaImage::from_raw(w, row * EXPECTED.len() as u32, px).unwrap().save(&out).unwrap();
    println!("wrote {}", out.display());
}

fn line(r: &mut Recording, y: f32, pressure: impl Fn(f32) -> f32) {
    let samples: Vec<InputSample> = (0..80)
        .map(|i| {
            let t = i as f32 / 79.0;
            InputSample { pos: Vec2::new(30.0 + t * 640.0, y + (t * 12.0).sin() * 8.0), pressure: pressure(t), tilt: 0.6, orientation: 0.8, time_ns: i * 6_000_000 }
        })
        .collect();
    r.push(Command::Stroke { phase: StrokePhase::Down, tool: ToolKind::Stylus, samples: samples[..1].to_vec(), predicted: vec![] });
    r.push(Command::Stroke { phase: StrokePhase::Move, tool: ToolKind::Stylus, samples: samples[1..79].to_vec(), predicted: vec![] });
    r.push(Command::Stroke { phase: StrokePhase::Up, tool: ToolKind::Stylus, samples: samples[79..].to_vec(), predicted: vec![] });
}
