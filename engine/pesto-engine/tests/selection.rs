//! Selections: shapes with add/subtract, painting clipped to the selection, invert/deselect with
//! undo, and the action bar (clear, fill, copy, cut, mask).

use glam::{UVec2, Vec2};
use pesto_engine::doc::selection::SelectionMode;
use pesto_engine::doc::LayerId;
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, LayerCommand, LayerInfo, SelectionCommand, SurfaceTarget, TransformCommand};
use std::path::Path;

const SIZE: u32 = 256;
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

fn start(dir: &Path) -> Engine {
    let e = Engine::start(EngineConfig { cache_dir: dir.join("cache"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e.send(Command::NewDocument { size: UVec2::splat(SIZE), dpi: 72.0, path: dir.join("doc.pesto") });
    e.send(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 20.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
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

/// Horizontal line across the whole canvas at `y`.
fn line(e: &Engine, y: f32) {
    let s = |x: f32, t: i64| InputSample { pos: Vec2::new(x, y), pressure: 1.0, tilt: 0.0, orientation: 0.0, time_ns: t * 4_000_000 };
    let cmd = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(cmd(StrokePhase::Down, vec![s(5.0, 0)]));
    e.send(cmd(StrokePhase::Move, (1..25).map(|i| s(5.0 + i as f32 * 10.0, i)).collect()));
    e.send(cmd(StrokePhase::Up, vec![s(251.0, 25)]));
}

fn rect(x0: f32, y0: f32, x1: f32, y1: f32, mode: SelectionMode) -> Command {
    Command::Selection(SelectionCommand::Polygon { points: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], mode })
}

fn image(e: &Engine, dir: &Path, name: &str) -> Vec<u8> {
    let path = dir.join(format!("{name}.png"));
    e.send(Command::ExportPng(path.clone()));
    e.sync();
    image::open(&path).unwrap().to_rgba8().into_raw()
}

fn px(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * SIZE + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn ink(img: &[u8], x: u32, y: u32) -> bool {
    let p = px(img, x, y);
    (p[0] as u32 + p[1] as u32 + p[2] as u32) < 600
}

#[test]
fn painting_stays_inside_the_selection() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(rect(80.0, 0.0, 160.0, 256.0, SelectionMode::Replace));
    let sel = events(&e).into_iter().find_map(|ev| match ev {
        Event::Selection { active, bounds, outline } => Some((active, bounds, outline.len())),
        _ => None,
    });
    let (active, bounds, loops) = sel.expect("Selection event");
    assert!(active && loops >= 1);
    assert!((bounds[0] - 80.0).abs() < 3.0 && (bounds[2] - 160.0).abs() < 3.0, "{bounds:?}");
    line(&e, 100.0);
    let img = image(&e, dir.path(), "clipped");
    assert!(ink(&img, 120, 100), "inside the selection");
    assert!(!ink(&img, 40, 100) && !ink(&img, 200, 100), "outside stays clean");
}

#[test]
fn subtract_carves_and_invert_flips() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(rect(40.0, 0.0, 216.0, 256.0, SelectionMode::Replace));
    e.send(rect(100.0, 0.0, 156.0, 256.0, SelectionMode::Subtract));
    line(&e, 60.0);
    let img = image(&e, dir.path(), "carved");
    assert!(ink(&img, 60, 60) && ink(&img, 190, 60) && !ink(&img, 128, 60) && !ink(&img, 20, 60));
    e.send(Command::Selection(SelectionCommand::Invert));
    line(&e, 160.0);
    let img = image(&e, dir.path(), "inverted");
    assert!(ink(&img, 128, 160) && ink(&img, 20, 160) && !ink(&img, 60, 160));
}

#[test]
fn deselect_frees_painting_and_undo_brings_the_selection_back() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(rect(80.0, 0.0, 160.0, 256.0, SelectionMode::Replace));
    e.send(Command::Selection(SelectionCommand::Deselect));
    assert!(events(&e).iter().any(|ev| matches!(ev, Event::Selection { active: false, .. })));
    line(&e, 60.0);
    assert!(ink(&image(&e, dir.path(), "free"), 40, 60));
    e.send(Command::Undo); // the line
    e.send(Command::Undo); // the deselect
    line(&e, 160.0);
    let img = image(&e, dir.path(), "reselected");
    assert!(ink(&img, 120, 160) && !ink(&img, 40, 160));
}

#[test]
fn clear_and_fill_edit_only_the_selection() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 60.0);
    e.send(rect(80.0, 0.0, 160.0, 256.0, SelectionMode::Replace));
    e.send(Command::Selection(SelectionCommand::Clear));
    let img = image(&e, dir.path(), "cleared");
    assert!(!ink(&img, 120, 60) && ink(&img, 40, 60));
    e.send(Command::Selection(SelectionCommand::Fill));
    let img = image(&e, dir.path(), "filled");
    assert!(ink(&img, 120, 200) && !ink(&img, 40, 200), "fill covers the selection only");
    e.send(Command::Undo);
    e.send(Command::Undo);
    assert!(ink(&image(&e, dir.path(), "undo-both"), 120, 60));
}

#[test]
fn copy_and_cut_lift_the_selection_to_a_new_layer() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 60.0);
    let (_, original) = layers(&e);
    e.send(rect(80.0, 0.0, 160.0, 256.0, SelectionMode::Replace));
    e.send(Command::Selection(SelectionCommand::Cut));
    let (ls, active) = layers(&e);
    assert_eq!(ls.len(), 2);
    assert_ne!(active, original, "the new layer is active");
    // Hide the new layer: the cut part is gone from the original.
    let mut props = ls.iter().find(|l| l.id.0 == active).unwrap().props.clone();
    props.visible = false;
    e.send(Command::Layer(LayerCommand::SetProps { id: LayerId(active), props }));
    let img = image(&e, dir.path(), "cut-hidden");
    assert!(!ink(&img, 120, 60) && ink(&img, 40, 60));
    // Hide the original instead: only the cut part shows.
    e.send(Command::Undo);
    let mut props = ls.iter().find(|l| l.id.0 == original).unwrap().props.clone();
    props.visible = false;
    e.send(Command::Layer(LayerCommand::SetProps { id: LayerId(original), props }));
    let img = image(&e, dir.path(), "cut-only");
    assert!(ink(&img, 120, 60) && !ink(&img, 40, 60));
}

#[test]
fn mask_from_selection_hides_the_outside() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 60.0);
    e.send(rect(80.0, 0.0, 160.0, 256.0, SelectionMode::Replace));
    e.send(Command::Selection(SelectionCommand::Mask));
    let (ls, active) = layers(&e);
    assert!(ls.iter().find(|l| l.id.0 == active).unwrap().has_mask);
    let img = image(&e, dir.path(), "masked");
    assert!(ink(&img, 120, 60) && !ink(&img, 40, 60));
    e.send(Command::Undo);
    assert!(ink(&image(&e, dir.path(), "unmasked"), 40, 60));
}

#[test]
fn the_magic_wand_selects_the_connected_area() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 60.0);
    line(&e, 160.0);
    // Tap the top line on the active layer, then clear: only that line goes.
    e.send(Command::Selection(SelectionCommand::Wand { x: 128.0, y: 60.0, tolerance: 0.3, all_layers: false, mode: SelectionMode::Replace }));
    e.send(Command::Selection(SelectionCommand::Clear));
    let img = image(&e, dir.path(), "wand-cleared");
    assert!(!ink(&img, 128, 60) && ink(&img, 128, 160));
    // Sampling all layers on the white paper selects the band of paper between the two lines.
    e.send(Command::Undo);
    e.send(Command::Selection(SelectionCommand::Wand { x: 10.0, y: 110.0, tolerance: 0.1, all_layers: true, mode: SelectionMode::Replace }));
    e.send(Command::Selection(SelectionCommand::Fill));
    let img = image(&e, dir.path(), "wand-paper");
    assert!(ink(&img, 128, 110) && !ink(&img, 128, 220), "the paper band between the lines is filled, not the one below");
}

#[test]
fn feather_softens_the_selection_edge() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(rect(64.0, 64.0, 192.0, 192.0, SelectionMode::Replace));
    e.send(Command::Selection(SelectionCommand::Feather { radius: 24.0 }));
    e.send(Command::Selection(SelectionCommand::Fill));
    let img = image(&e, dir.path(), "feathered");
    let at = |x: u32| px(&img, x, 128)[1]; // green channel: 255 on paper, 0 under full red
    assert!(at(128) < 10, "the middle is fully filled");
    assert!(at(30) > 245, "far outside is untouched");
    assert!(at(64) > 60 && at(64) < 200, "the edge is half filled: {}", at(64));
}

#[test]
fn transforming_a_selection_moves_only_the_selected_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    line(&e, 60.0);
    e.send(rect(96.0, 0.0, 160.0, 120.0, SelectionMode::Replace));
    e.send(Command::Transform(TransformCommand::Begin));
    let bounds = events(&e).into_iter().find_map(|ev| match ev {
        Event::Transform { active: true, bounds } => Some(bounds),
        _ => None,
    });
    let b = bounds.expect("transform starts");
    assert!((b[0] - 96.0).abs() < 2.0 && (b[2] - 160.0).abs() < 2.0, "bounds of the selected part: {b:?}");
    e.send(Command::Transform(TransformCommand::Update { matrix: [1.0, 0.0, 0.0, 0.0, 1.0, 100.0] }));
    let live = image(&e, dir.path(), "sel-live");
    assert!(ink(&live, 128, 160) && !ink(&live, 128, 60) && ink(&live, 40, 60) && ink(&live, 200, 60), "live: the cut piece moves, the rest stays");
    e.send(Command::Transform(TransformCommand::Commit));
    let sel = events(&e).into_iter().rev().find_map(|ev| match ev {
        Event::Selection { active: true, bounds, .. } => Some(bounds),
        _ => None,
    });
    let sb = sel.expect("selection moved");
    assert!((sb[1] - 100.0).abs() < 3.0, "the selection moved down with it: {sb:?}");
    let img = image(&e, dir.path(), "sel-moved");
    assert!(ink(&img, 128, 160) && !ink(&img, 128, 60) && ink(&img, 40, 60));
    // Painting is now clipped to the moved selection.
    line(&e, 200.0);
    let img = image(&e, dir.path(), "sel-paint");
    assert!(ink(&img, 128, 200) && !ink(&img, 40, 200), "the moved selection (x 96..160, y 100..220) clips the line");
    e.send(Command::Undo); // the line
    e.send(Command::Undo); // the transform
    let img = image(&e, dir.path(), "sel-undone");
    assert!(ink(&img, 128, 60) && !ink(&img, 128, 160));
}
