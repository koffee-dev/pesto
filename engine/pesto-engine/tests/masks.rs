//! Layer masks: create, paint (hide/reveal), enable, apply, delete, save.

use glam::{UVec2, Vec2};
use pesto_engine::doc::{EditTarget, LayerId};
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, LayerCommand, LayerInfo, SurfaceTarget};
use std::path::Path;

fn start(dir: &Path) -> Engine {
    let e = Engine::start(EngineConfig { cache_dir: dir.join("cache"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(256) });
    e.send(Command::NewDocument { size: UVec2::splat(256), dpi: 72.0, path: dir.join("doc.pesto") });
    e.send(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 24.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    e.send(Command::SetColor([1.0, 0.0, 0.0, 1.0]));
    e
}

fn s(x: f32, y: f32, t: i64) -> InputSample {
    InputSample { pos: Vec2::new(x, y), pressure: 1.0, tilt: 0.0, orientation: 0.0, time_ns: t * 1_000_000 }
}

fn line(e: &Engine, y: f32) {
    let st = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(st(StrokePhase::Down, vec![s(10.0, y, 0)]));
    e.send(st(StrokePhase::Move, (1..=24).map(|i| s(10.0 + i as f32 * 10.0, y, i * 4)).collect()));
    e.send(st(StrokePhase::Up, vec![s(250.0, y, 100)]));
}

fn events(e: &Engine) -> Vec<Event> {
    e.sync();
    e.poll_events()
}

fn layers(e: &Engine) -> (Vec<LayerInfo>, LayerId) {
    events(e).into_iter().rev().find_map(|ev| match ev {
        Event::LayersChanged { layers, active, .. } => Some((layers, active)),
        _ => None,
    }).expect("LayersChanged")
}

fn pick(e: &Engine, x: f32, y: f32) -> [f32; 4] {
    e.send(Command::PickColor { x, y, all_layers: true });
    events(e).into_iter().rev().find_map(|ev| if let Event::ColorPicked(c) = ev { Some(c) } else { None }).unwrap()
}

fn is_red(c: [f32; 4]) -> bool {
    c[0] > 0.95 && c[1] < 0.05 && c[2] < 0.05
}

fn is_paper(c: [f32; 4]) -> bool {
    c[0] > 0.95 && c[1] > 0.95 && c[2] > 0.95
}

#[test]
fn create_empty_mask_changes_nothing_until_painted() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 128.0);
    let (_, id) = layers(&e);
    e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: false }));
    let (ls, _) = layers(&e);
    assert!(ls[0].has_mask);
    assert!(is_red(pick(&e, 128.0, 128.0)));
}

#[test]
fn painting_on_mask_hides_and_erasing_reveals() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 128.0);
    let (_, id) = layers(&e);
    e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: false }));
    e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Mask)));
    line(&e, 128.0);
    assert!(is_paper(pick(&e, 128.0, 128.0)), "mask hides");
    e.send(Command::SetEraser(true));
    line(&e, 128.0);
    assert!(is_red(pick(&e, 128.0, 128.0)), "erasing the mask reveals");
    // Mask strokes never touched the pixels.
    e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Pixels)));
    e.send(Command::PickColor { x: 128.0, y: 128.0, all_layers: false });
    let c = events(&e).into_iter().rev().find_map(|ev| if let Event::ColorPicked(c) = ev { Some(c) } else { None }).unwrap();
    assert!(is_red(c) && c[3] > 0.99);
}

#[test]
fn mask_from_contents_then_apply_keeps_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 128.0);
    let (_, id) = layers(&e);
    e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: true }));
    assert!(is_red(pick(&e, 128.0, 128.0)));
    assert!(is_paper(pick(&e, 128.0, 40.0)));
    e.send(Command::Layer(LayerCommand::ApplyMask { id }));
    let (ls, _) = layers(&e);
    assert!(!ls[0].has_mask);
    assert!(is_red(pick(&e, 128.0, 128.0)));
}

#[test]
fn applying_a_painted_mask_erases_the_hidden_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 128.0);
    let (_, id) = layers(&e);
    e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: false }));
    e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Mask)));
    line(&e, 128.0);
    e.send(Command::Layer(LayerCommand::ApplyMask { id }));
    e.send(Command::Layer(LayerCommand::SetProps { id, props: layers(&e).0[0].props.clone() }));
    assert!(is_paper(pick(&e, 128.0, 128.0)));
    e.send(Command::Undo);
    e.send(Command::Undo);
    assert!(layers(&e).0[0].has_mask, "undo restores the mask");
}

#[test]
fn disabled_mask_shows_layer_fully() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 128.0);
    let (_, id) = layers(&e);
    e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: false }));
    e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Mask)));
    line(&e, 128.0);
    let mut props = layers(&e).0[0].props.clone();
    props.mask_enabled = false;
    e.send(Command::Layer(LayerCommand::SetProps { id, props }));
    assert!(is_red(pick(&e, 128.0, 128.0)));
}

#[test]
fn delete_mask_restores_view_and_undo_brings_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 128.0);
    let (_, id) = layers(&e);
    e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: false }));
    e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Mask)));
    line(&e, 128.0);
    e.send(Command::Layer(LayerCommand::DeleteMask { id }));
    assert!(!layers(&e).0[0].has_mask);
    assert!(is_red(pick(&e, 128.0, 128.0)));
    e.send(Command::Undo);
    assert!(layers(&e).0[0].has_mask);
    assert!(is_paper(pick(&e, 128.0, 128.0)));
}

#[test]
fn masks_save_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 128.0);
    let (_, id) = layers(&e);
    e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: false }));
    e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Mask)));
    line(&e, 128.0);
    e.send(Command::Save);
    e.send(Command::Open(dir.path().join("doc.pesto")));
    assert!(layers(&e).0[0].has_mask);
    assert!(is_paper(pick(&e, 128.0, 128.0)));
}

#[test]
fn mask_edits_survive_a_crash() {
    let dir = tempfile::tempdir().unwrap();
    {
        let e = start(dir.path());
        line(&e, 128.0);
        e.send(Command::Save);
        let (_, id) = layers(&e);
        e.send(Command::Layer(LayerCommand::CreateMask { id, from_contents: false }));
        e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Mask)));
        line(&e, 128.0);
        e.sync();
        drop(e);
    }
    let e = Engine::start(EngineConfig { cache_dir: dir.path().join("cache2"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(256) });
    e.send(Command::Open(dir.path().join("doc.pesto")));
    assert!(layers(&e).0[0].has_mask);
    assert!(is_paper(pick(&e, 128.0, 128.0)));
}
