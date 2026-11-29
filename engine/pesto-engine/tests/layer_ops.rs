//! Multi-layer operations, the layer clipboard, paper colour, and one-step undo of every
//! structural edit.

use glam::{UVec2, Vec2};
use pesto_engine::doc::{BlendMode, EditTarget, LayerId};
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, LayerCommand, LayerInfo, SurfaceTarget};
use std::path::Path;

fn start(dir: &Path) -> Engine {
    let e = Engine::start(EngineConfig { cache_dir: dir.join("cache"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(128) });
    e.send(Command::NewDocument { size: UVec2::splat(128), dpi: 72.0, path: dir.join("doc.pesto") });
    e.send(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 16.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    e
}

fn line(e: &Engine, y: f32, color: [f32; 4]) {
    e.send(Command::SetColor(color));
    let s = |x: f32, t: i64| InputSample { pos: Vec2::new(x, y), pressure: 1.0, tilt: 0.0, orientation: 0.0, time_ns: t * 1_000_000 };
    let st = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(st(StrokePhase::Down, vec![s(5.0, 0)]));
    e.send(st(StrokePhase::Move, (1..=12).map(|i| s(5.0 + i as f32 * 10.0, i * 4)).collect()));
    e.send(st(StrokePhase::Up, vec![s(125.0, 60)]));
}

fn events(e: &Engine) -> Vec<Event> {
    e.sync();
    e.poll_events()
}

fn layers(e: &Engine) -> (Vec<LayerInfo>, LayerId) {
    e.send(Command::RequestLayers);
    events(e).into_iter().rev().find_map(|ev| match ev {
        Event::LayersChanged { layers, active, .. } => Some((layers, active)),
        _ => None,
    }).expect("LayersChanged")
}

fn image(e: &Engine, dir: &Path, name: &str) -> Vec<u8> {
    let path = dir.join(format!("{name}.png"));
    e.send(Command::ExportPng(path.clone()));
    e.sync();
    image::open(&path).unwrap().to_rgba8().into_raw()
}

fn pick(e: &Engine, y: f32) -> [f32; 4] {
    e.send(Command::PickColor { x: 64.0, y, all_layers: true });
    events(e).into_iter().rev().find_map(|ev| if let Event::ColorPicked(c) = ev { Some(c) } else { None }).unwrap()
}

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

/// Three layers: red line y 30, blue line y 64 (Multiply), green line y 100; returns ids bottom-up.
fn three(e: &Engine) -> [LayerId; 3] {
    line(e, 30.0, RED);
    let (_, a) = layers(e);
    e.send(Command::Layer(LayerCommand::Add));
    line(e, 64.0, BLUE);
    let (ls, b) = layers(e);
    let mut p = ls.iter().find(|l| l.id == b).unwrap().props.clone();
    p.blend = BlendMode::Multiply;
    e.send(Command::Layer(LayerCommand::SetProps { id: b, props: p }));
    e.send(Command::Layer(LayerCommand::Add));
    line(e, 100.0, GREEN);
    let (_, c) = layers(e);
    [a, b, c]
}

#[test]
fn merge_many_honours_blend_modes() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let ids = three(&e);
    let before = image(&e, dir.path(), "before");
    e.send(Command::Layer(LayerCommand::MergeMany { ids: ids.to_vec() }));
    let (ls, active) = layers(&e);
    assert_eq!(ls.len(), 1);
    assert_eq!(active, ids[0]);
    assert_eq!(ls[0].props.blend, BlendMode::Normal);
    let after = image(&e, dir.path(), "after");
    let worst = before.iter().zip(&after).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(worst <= 2, "merged result looks the same (max diff {worst})");
}

#[test]
fn delete_many_keeps_one_layer() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let ids = three(&e);
    e.send(Command::Layer(LayerCommand::DeleteMany { ids: vec![ids[1], ids[2]] }));
    assert_eq!(layers(&e).0.len(), 1);
    e.send(Command::Layer(LayerCommand::DeleteMany { ids: vec![ids[0]] }));
    assert_eq!(layers(&e).0.len(), 1, "the last layer stays");
    e.send(Command::Undo);
    assert_eq!(layers(&e).0.len(), 3, "one undo brings both back");
}

#[test]
fn set_visible_many() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let ids = three(&e);
    e.send(Command::Layer(LayerCommand::SetVisibleMany { ids: vec![ids[0], ids[2]], visible: false }));
    let (ls, _) = layers(&e);
    assert_eq!(ls.iter().map(|l| l.props.visible).collect::<Vec<_>>(), vec![false, true, false]);
}

#[test]
fn copy_paste_and_cut_paste() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let ids = three(&e);
    e.send(Command::Layer(LayerCommand::SetActive { id: ids[2] }));
    e.send(Command::Layer(LayerCommand::Copy { id: ids[0] }));
    e.send(Command::Layer(LayerCommand::Paste));
    let (ls, active) = layers(&e);
    assert_eq!(ls.len(), 4);
    assert_eq!(ls.last().unwrap().id, active, "pasted above the active layer");
    e.send(Command::Layer(LayerCommand::SetVisibleMany { ids: vec![ids[0]], visible: false }));
    let c = pick(&e, 30.0);
    assert!(c[0] > 0.95 && c[1] < 0.05, "the pasted copy has the red line: {c:?}");
    e.send(Command::Layer(LayerCommand::Cut { id: ids[1] }));
    assert_eq!(layers(&e).0.len(), 3);
    e.send(Command::Layer(LayerCommand::Paste));
    assert_eq!(layers(&e).0.len(), 4);
}

#[test]
fn paste_with_empty_clipboard_does_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let _ = layers(&e);
    e.send(Command::Layer(LayerCommand::Paste));
    assert_eq!(layers(&e).0.len(), 1);
}

#[test]
fn background_colour_changes_composite_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetBackground([0.0, 0.0, 0.0, 1.0]));
    let evs = events(&e);
    assert!(evs.contains(&Event::DocumentInfo { background: [0.0, 0.0, 0.0, 1.0] }), "{evs:?}");
    let c = pick(&e, 64.0);
    assert!(c[0] < 0.05 && c[1] < 0.05 && c[2] < 0.05);
    e.send(Command::Undo);
    let c = pick(&e, 64.0);
    assert!(c[0] > 0.95 && c[1] > 0.95);
}

#[test]
fn structural_edits_undo_in_one_step() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let ids = three(&e);
    type Op = Box<dyn Fn(&Engine)>;
    let ops: Vec<(&str, Op)> = vec![
        ("create mask", Box::new(move |e: &Engine| e.send(Command::Layer(LayerCommand::CreateMask { id: ids[1], from_contents: true })))),
        ("create + apply mask", Box::new(move |e: &Engine| {
            e.send(Command::Layer(LayerCommand::CreateMask { id: ids[0], from_contents: false }));
            e.send(Command::Layer(LayerCommand::SetActive { id: ids[0] }));
            e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Mask)));
            line(e, 30.0, RED); // hide part of the red line
            e.send(Command::Layer(LayerCommand::ApplyMask { id: ids[0] }));
        })),
        ("delete mask", Box::new(move |e: &Engine| {
            e.send(Command::Layer(LayerCommand::CreateMask { id: ids[2], from_contents: false }));
            e.send(Command::Layer(LayerCommand::DeleteMask { id: ids[2] }));
        })),
        ("group", Box::new(move |e: &Engine| e.send(Command::Layer(LayerCommand::Group { ids: vec![ids[0], ids[1]] })))),
        ("merge many", Box::new(move |e: &Engine| e.send(Command::Layer(LayerCommand::MergeMany { ids: vec![ids[1], ids[2]] })))),
        ("paste", Box::new(move |e: &Engine| {
            e.send(Command::Layer(LayerCommand::Copy { id: ids[0] }));
            e.send(Command::Layer(LayerCommand::Paste));
        })),
        ("background", Box::new(|e: &Engine| e.send(Command::SetBackground([0.2, 0.3, 0.4, 1.0])))),
    ];
    for (name, op) in ops {
        let img0 = image(&e, dir.path(), "s0");
        let (ls0, _) = layers(&e);
        op(&e);
        let img1 = image(&e, dir.path(), "s1");
        let (ls1, _) = layers(&e);
        // Ops made of two commands (copy is not undoable; create+delete mask are two steps).
        let steps = match name {
            "delete mask" => 2,
            "create + apply mask" => 3,
            _ => 1,
        };
        for _ in 0..steps {
            e.send(Command::Undo);
        }
        assert!(image(&e, dir.path(), "u") == img0, "{name}: undo restores the picture");
        assert_eq!(layers(&e).0, ls0, "{name}: undo restores the layers");
        for _ in 0..steps {
            e.send(Command::Redo);
        }
        assert!(image(&e, dir.path(), "r") == img1, "{name}: redo restores the result");
        assert_eq!(layers(&e).0, ls1, "{name}: redo restores the result's layers");
        for _ in 0..steps {
            e.send(Command::Undo);
        }
    }
}
