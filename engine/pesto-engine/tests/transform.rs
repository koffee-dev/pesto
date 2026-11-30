//! Move & transform: the active layer's pixels (and mask) or a vector layer's strokes, through an
//! affine transform with a live preview, one undo step, cancel, and crash recovery.

use glam::{UVec2, Vec2};
use pesto_engine::doc::LayerKind;
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, LayerCommand, LayerInfo, SurfaceTarget, TransformCommand};
use std::path::Path;

const SIZE: u32 = 256;
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

fn start(dir: &Path, brush: &str) -> Engine {
    let e = Engine::start(EngineConfig { cache_dir: dir.join("cache"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e.send(Command::NewDocument { size: UVec2::splat(SIZE), dpi: 72.0, path: dir.join("doc.pesto") });
    e.send(Command::SetBrush { preset_id: brush.into(), size_px: 12.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    e.send(Command::SetColor(RED));
    e
}

fn events(e: &Engine) -> Vec<Event> {
    e.sync();
    e.poll_events()
}

fn layers(e: &Engine) -> (Vec<LayerInfo>, u64) {
    e.send(Command::RequestLayers);
    events(e)
        .into_iter()
        .rev()
        .find_map(|ev| match ev {
            Event::LayersChanged { layers, active, .. } => Some((layers, active.0)),
            _ => None,
        })
        .expect("LayersChanged")
}

/// A horizontal line at `y` from x=40 to x=100.
fn line(e: &Engine, y: f32) {
    let s = |x: f32, t: i64| InputSample { pos: Vec2::new(x, y), pressure: 0.9, tilt: 0.0, orientation: 0.0, time_ns: t * 4_000_000 };
    let cmd = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(cmd(StrokePhase::Down, vec![s(40.0, 0)]));
    e.send(cmd(StrokePhase::Move, (1..12).map(|i| s(40.0 + i as f32 * 5.0, i)).collect()));
    e.send(cmd(StrokePhase::Up, vec![s(100.0, 12)]));
}

fn begin(e: &Engine) -> Option<[f32; 4]> {
    e.send(Command::Transform(TransformCommand::Begin));
    events(e).into_iter().rev().find_map(|ev| match ev {
        Event::Transform { active, bounds } => Some(active.then_some(bounds)),
        _ => None,
    })?
}

fn update(e: &Engine, m: [f32; 6]) {
    e.send(Command::Transform(TransformCommand::Update { matrix: m }));
}

fn translate(dx: f32, dy: f32) -> [f32; 6] {
    [1.0, 0.0, dx, 0.0, 1.0, dy]
}

fn image(e: &Engine, dir: &Path, name: &str) -> Vec<u8> {
    let path = dir.join(format!("{name}.png"));
    e.send(Command::ExportPng(path.clone()));
    e.sync();
    image::open(&path).unwrap().to_rgba8().into_raw()
}

fn ink(img: &[u8], x: u32, y: u32) -> bool {
    let i = ((y * SIZE + x) * 4) as usize;
    (img[i] as u32 + img[i + 1] as u32 + img[i + 2] as u32) < 600
}

#[test]
fn begin_reports_tight_content_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path(), "pesto.builtin.round");
    line(&e, 60.0);
    let b = begin(&e).expect("transform starts");
    assert!((b[0] - 34.0).abs() < 4.0 && (b[2] - 106.0).abs() < 4.0, "x bounds {b:?}");
    assert!((b[1] - 54.0).abs() < 4.0 && (b[3] - 66.0).abs() < 4.0, "y bounds {b:?}");
}

#[test]
fn moving_previews_live_and_commits_as_one_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path(), "pesto.builtin.round");
    line(&e, 60.0);
    begin(&e).expect("starts");
    update(&e, translate(0.0, 100.0));
    // The live preview already shows the moved line (before commit).
    let img = image(&e, dir.path(), "live");
    assert!(ink(&img, 70, 160) && !ink(&img, 70, 60), "preview shows the line moved");
    e.send(Command::Transform(TransformCommand::Commit));
    let img = image(&e, dir.path(), "moved");
    assert!(ink(&img, 70, 160) && !ink(&img, 70, 60));
    e.send(Command::Undo);
    let img = image(&e, dir.path(), "undone");
    assert!(ink(&img, 70, 60) && !ink(&img, 70, 160), "undo puts it back");
    e.send(Command::Redo);
    let img = image(&e, dir.path(), "redone");
    assert!(ink(&img, 70, 160) && !ink(&img, 70, 60));
}

#[test]
fn cancel_restores_the_layer() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path(), "pesto.builtin.round");
    line(&e, 60.0);
    begin(&e).expect("starts");
    update(&e, translate(50.0, 120.0));
    e.send(Command::Transform(TransformCommand::Cancel));
    let img = image(&e, dir.path(), "cancelled");
    assert!(ink(&img, 70, 60) && !ink(&img, 120, 180));
}

#[test]
fn flip_rotate_and_scale_map_the_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path(), "pesto.builtin.round");
    line(&e, 60.0);
    begin(&e).expect("starts");
    // Vertical flip about y = 128: the line at y=60 lands at y=196.
    update(&e, [1.0, 0.0, 0.0, 0.0, -1.0, 256.0]);
    let img = image(&e, dir.path(), "flipped");
    assert!(ink(&img, 70, 196) && !ink(&img, 70, 60));
    // Rotate 90° about (70, 60): the horizontal line becomes vertical through x = 70.
    update(&e, [0.0, -1.0, 130.0, 1.0, 0.0, -10.0]);
    let img = image(&e, dir.path(), "rotated");
    assert!(ink(&img, 70, 40) && ink(&img, 70, 80) && !ink(&img, 95, 60));
    // Scale 2x about (70, 60): ends reach x = 10 and x = 130.
    update(&e, [2.0, 0.0, -70.0, 0.0, 2.0, -60.0]);
    let img = image(&e, dir.path(), "scaled");
    assert!(ink(&img, 15, 60) && ink(&img, 125, 60));
    e.send(Command::Transform(TransformCommand::Commit));
    assert!(ink(&image(&e, dir.path(), "committed"), 125, 60));
}

#[test]
fn starting_another_edit_commits_the_transform() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path(), "pesto.builtin.round");
    line(&e, 60.0);
    begin(&e).expect("starts");
    update(&e, translate(0.0, 100.0));
    // Adding a layer applies the transform first.
    e.send(Command::Layer(LayerCommand::Add));
    let img = image(&e, dir.path(), "after-add");
    assert!(ink(&img, 70, 160) && !ink(&img, 70, 60));
    // Undo: the new layer, then the transform.
    e.send(Command::Undo);
    e.send(Command::Undo);
    assert!(ink(&image(&e, dir.path(), "undo2"), 70, 60));
}

#[test]
fn groups_and_empty_layers_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path(), "pesto.builtin.round");
    assert!(begin(&e).is_none(), "an empty layer has nothing to transform");
    line(&e, 60.0);
    let (_, active) = layers(&e);
    e.send(Command::Layer(LayerCommand::Group { ids: vec![pesto_engine::doc::LayerId(active)] }));
    assert!(begin(&e).is_none(), "a group is refused");
}

#[test]
fn the_mask_moves_with_the_layer() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path(), "pesto.builtin.round");
    line(&e, 60.0);
    let (_, active) = layers(&e);
    let id = pesto_engine::doc::LayerId(active);
    e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: false }));
    e.send(Command::Layer(LayerCommand::SetEditTarget(pesto_engine::doc::EditTarget::Mask)));
    // Hide the right half of the line on the mask.
    let s = |y: f32, t: i64| InputSample { pos: Vec2::new(90.0, y), pressure: 1.0, tilt: 0.0, orientation: 0.0, time_ns: t * 4_000_000 };
    let cmd = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 30.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    e.send(cmd(StrokePhase::Down, vec![s(40.0, 0)]));
    e.send(cmd(StrokePhase::Move, (1..10).map(|i| s(40.0 + i as f32 * 4.0, i)).collect()));
    e.send(cmd(StrokePhase::Up, vec![s(80.0, 10)]));
    let img = image(&e, dir.path(), "masked");
    assert!(ink(&img, 50, 60) && !ink(&img, 90, 60), "the mask hides the right part");
    begin(&e).expect("starts");
    update(&e, translate(0.0, 100.0));
    e.send(Command::Transform(TransformCommand::Commit));
    let img = image(&e, dir.path(), "masked-moved");
    assert!(ink(&img, 50, 160) && !ink(&img, 90, 160), "the mask moved with the pixels");
}

#[test]
fn vector_layers_transform_their_curves() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path(), "pesto.vector.round");
    line(&e, 60.0);
    let (ls, active) = layers(&e);
    assert_eq!(ls.iter().find(|l| l.id.0 == active).unwrap().kind, LayerKind::Vector);
    begin(&e).expect("starts");
    update(&e, translate(0.0, 100.0));
    e.send(Command::Transform(TransformCommand::Commit));
    assert!(ink(&image(&e, dir.path(), "vmoved"), 70, 160));
    // Still editable strokes: the vector eraser removes the moved stroke where it now is.
    e.send(Command::SetEraser(true));
    let s = |y: f32, t: i64| InputSample { pos: Vec2::new(70.0, y), pressure: 1.0, tilt: 0.0, orientation: 0.0, time_ns: t * 4_000_000 };
    let cmd = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(cmd(StrokePhase::Down, vec![s(140.0, 0)]));
    e.send(cmd(StrokePhase::Move, (1..8).map(|i| s(140.0 + i as f32 * 5.0, i)).collect()));
    e.send(cmd(StrokePhase::Up, vec![s(180.0, 8)]));
    let img = image(&e, dir.path(), "verased");
    assert!(!ink(&img, 50, 160), "the whole moved stroke is gone");
    // Undo the erase and the transform: the stroke is back where it was drawn.
    e.send(Command::Undo);
    e.send(Command::Undo);
    let img = image(&e, dir.path(), "vundone");
    assert!(ink(&img, 70, 60) && !ink(&img, 70, 160));
}

#[test]
fn a_committed_transform_survives_crash_recovery() {
    let dir = tempfile::tempdir().unwrap();
    {
        let e = start(dir.path(), "pesto.builtin.round");
        line(&e, 60.0);
        begin(&e).expect("starts");
        update(&e, translate(0.0, 100.0));
        e.send(Command::Transform(TransformCommand::Commit));
        e.sync();
        // Dropped without saving: only the journal has the edit.
    }
    let e = Engine::start(EngineConfig { cache_dir: dir.path().join("cache2"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e.send(Command::Open(dir.path().join("doc.pesto")));
    let img = image(&e, dir.path(), "recovered");
    assert!(ink(&img, 70, 160) && !ink(&img, 70, 60));
}
