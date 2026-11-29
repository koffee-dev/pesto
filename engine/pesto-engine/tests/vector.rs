//! Vector layers: strokes stored as curves, rasterised through the dab pipeline, edited with the
//! vector eraser, and persisted as data (not only as their raster cache).

use glam::{UVec2, Vec2};
use pesto_engine::doc::{LayerKind};
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, LayerCommand, LayerInfo, SurfaceTarget};
use std::path::Path;

const VECTOR_ROUND: &str = "pesto.vector.round";
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

fn start(dir: &Path) -> Engine {
    let e = Engine::start(EngineConfig { cache_dir: dir.join("cache"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(128) });
    e.send(Command::NewDocument { size: UVec2::splat(128), dpi: 72.0, path: dir.join("doc.pesto") });
    e.send(Command::SetBrush { preset_id: VECTOR_ROUND.into(), size_px: 14.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    e
}

fn events(e: &Engine) -> Vec<Event> {
    e.sync();
    e.poll_events()
}

fn layers(e: &Engine) -> (Vec<LayerInfo>, u64) {
    e.send(Command::RequestLayers);
    let (layers, active) = events(e)
        .into_iter()
        .rev()
        .find_map(|ev| match ev {
            Event::LayersChanged { layers, active, .. } => Some((layers, active.0)),
            _ => None,
        })
        .expect("LayersChanged");
    (layers, active)
}

fn stroke(e: &Engine, from: (f32, f32), to: (f32, f32), steps: usize) {
    let at = |i: usize| {
        let t = i as f32 / (steps - 1) as f32;
        InputSample {
            pos: Vec2::new(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t),
            pressure: 0.85,
            tilt: 0.0,
            orientation: 0.0,
            time_ns: i as i64 * 4_000_000,
        }
    };
    let make = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(make(StrokePhase::Down, vec![at(0)]));
    e.send(make(StrokePhase::Move, (1..steps - 1).map(at).collect()));
    e.send(make(StrokePhase::Up, vec![at(steps - 1)]));
}

fn image(e: &Engine, dir: &Path, name: &str) -> Vec<u8> {
    let path = dir.join(format!("{name}.png"));
    e.send(Command::ExportPng(path.clone()));
    e.sync();
    image::open(&path).unwrap().to_rgba8().into_raw()
}

fn pixel(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * 128 + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn is_ink(p: [u8; 4]) -> bool {
    (p[0] as u32) + (p[1] as u32) + (p[2] as u32) < 600
}

#[test]
fn vector_brush_creates_a_vector_layer_and_paints() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetColor(RED));
    stroke(&e, (20.0, 64.0), (108.0, 64.0), 12);
    let (ls, active) = layers(&e);
    assert_eq!(ls.len(), 2, "a vector layer was added above the pixel layer");
    let active_layer = ls.iter().find(|l| l.id.0 == active).unwrap();
    assert_eq!(active_layer.kind, LayerKind::Vector);
    let img = image(&e, dir.path(), "line");
    assert!(is_ink(pixel(&img, 64, 64)), "the vector stroke rasterised: {:?}", pixel(&img, 64, 64));
    assert!(!is_ink(pixel(&img, 64, 20)), "nothing outside the stroke");
}

#[test]
fn a_pixel_brush_on_a_vector_layer_draws_on_a_new_pixel_layer() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetColor(RED));
    stroke(&e, (20.0, 40.0), (100.0, 40.0), 10);
    let (ls, _) = layers(&e);
    let vector = ls.iter().find(|l| l.kind == LayerKind::Vector).unwrap().id;
    e.send(Command::Layer(LayerCommand::SetActive { id: vector }));
    e.send(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 10.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    stroke(&e, (20.0, 90.0), (100.0, 90.0), 10);
    let (ls, active) = layers(&e);
    assert_eq!(ls.len(), 3);
    assert_eq!(ls.iter().find(|l| l.id.0 == active).unwrap().kind, LayerKind::Pixel);
    let img = image(&e, dir.path(), "two");
    assert!(is_ink(pixel(&img, 60, 40)) && is_ink(pixel(&img, 60, 90)));
}

#[test]
fn undo_and_redo_restore_the_strokes_raster() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetColor(RED));
    stroke(&e, (20.0, 64.0), (108.0, 64.0), 12);
    assert!(is_ink(pixel(&image(&e, dir.path(), "before"), 64, 64)));
    e.send(Command::Undo);
    assert!(!is_ink(pixel(&image(&e, dir.path(), "undone"), 64, 64)), "undo removed the stroke");
    e.send(Command::Redo);
    assert!(is_ink(pixel(&image(&e, dir.path(), "redone"), 64, 64)), "redo brought it back");
}

#[test]
fn vector_eraser_removes_whole_strokes() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetColor(RED));
    stroke(&e, (20.0, 40.0), (108.0, 40.0), 12);
    stroke(&e, (20.0, 88.0), (108.0, 88.0), 12);
    assert!(is_ink(pixel(&image(&e, dir.path(), "two"), 64, 40)));
    e.send(Command::SetEraser(true));
    // Cross the top stroke only.
    stroke(&e, (64.0, 20.0), (64.0, 60.0), 8);
    let img = image(&e, dir.path(), "erased");
    assert!(!is_ink(pixel(&img, 64, 40)), "the crossed stroke is gone");
    assert!(is_ink(pixel(&img, 64, 88)), "the other stroke stays");
}

#[test]
fn convert_to_pixel_keeps_the_ink_and_drops_the_curves() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetColor(RED));
    stroke(&e, (20.0, 64.0), (108.0, 64.0), 12);
    let (ls, active) = layers(&e);
    assert_eq!(ls.iter().find(|l| l.id.0 == active).unwrap().kind, LayerKind::Vector);
    e.send(Command::Layer(LayerCommand::ConvertToPixel { id: ls.iter().find(|l| l.id.0 == active).unwrap().id }));
    let (ls, active2) = layers(&e);
    assert_eq!(ls.iter().find(|l| l.id.0 == active2).unwrap().kind, LayerKind::Pixel);
    assert!(is_ink(pixel(&image(&e, dir.path(), "baked"), 64, 64)));
    // A pixel eraser now edits pixels rather than geometry.
    let before = image(&e, dir.path(), "b1");
    e.send(Command::SetEraser(true));
    stroke(&e, (64.0, 40.0), (64.0, 90.0), 8);
    let after = image(&e, dir.path(), "b2");
    assert!(is_ink(pixel(&before, 64, 64)) && !is_ink(pixel(&after, 64, 64)), "pixel eraser cuts a hole");
    // Undo restores the editable vector layer (and its strokes).
    e.send(Command::Undo);
    e.send(Command::Undo);
    let (ls, active3) = layers(&e);
    assert_eq!(ls.iter().find(|l| l.id.0 == active3).unwrap().kind, LayerKind::Vector);
    e.send(Command::SetEraser(true));
    stroke(&e, (64.0, 40.0), (64.0, 90.0), 8);
    assert!(!is_ink(pixel(&image(&e, dir.path(), "undo-convert-erased"), 64, 64)), "the vector eraser works again");
}

#[test]
fn strokes_survive_save_and_reopen_as_editable_vectors() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.pesto");
    let e = start(dir.path());
    e.send(Command::SetColor(RED));
    stroke(&e, (20.0, 64.0), (108.0, 64.0), 12);
    e.send(Command::Save);
    e.sync();
    drop(e);
    // No journal: the file alone must carry the strokes.
    let _ = std::fs::remove_file(dir.path().join("doc.journal"));

    let e2 = Engine::start(EngineConfig { cache_dir: dir.path().join("cache2"), ..Default::default() });
    e2.attach(SurfaceTarget::Offscreen { size: UVec2::splat(128) });
    e2.send(Command::Open(path));
    e2.sync();
    let (ls, active) = layers(&e2);
    assert_eq!(ls.iter().find(|l| l.id.0 == active).unwrap().kind, LayerKind::Vector);
    assert!(is_ink(pixel(&image(&e2, dir.path(), "reopened"), 64, 64)));
    // Editable: the vector eraser still removes the restored stroke.
    e2.send(Command::SetEraser(true));
    stroke(&e2, (64.0, 40.0), (64.0, 90.0), 8);
    assert!(!is_ink(pixel(&image(&e2, dir.path(), "reopened-erased"), 64, 64)));
}
