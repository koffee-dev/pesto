//! Layer groups: structure, compositing (isolated), commands, undo, save, crash journal.

use glam::{IVec2, UVec2, Vec2};
use pesto_engine::doc::{file, Document, EditTarget, LayerId, LayerKind};
use pesto_engine::geom::IRect;
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, LayerCommand, LayerInfo, SurfaceTarget};
use pesto_engine::test_support::gpu;
use std::path::Path;

const SIZE: u32 = 64;

fn fill_rect(doc: &mut Document, id: LayerId, x0: u32, x1: u32, c: [u8; 4]) {
    let data: Vec<u8> = (0..SIZE * SIZE).flat_map(|i| if (x0..x1).contains(&(i % SIZE)) { c } else { [0; 4] }).collect();
    doc.layer_mut(id).unwrap().pixels.as_mut().unwrap().write_rgba8(gpu(), IRect { min: IVec2::ZERO, max: IVec2::splat(SIZE as i32) }, &data);
}

fn px(doc: &Document, x: u32, y: u32) -> [u8; 3] {
    let p = file::flatten(doc, gpu());
    let i = ((y * SIZE + x) * 4) as usize;
    [p[i], p[i + 1], p[i + 2]]
}

/// Three layers: A (red, x 0..40), B (blue, x 20..64), C (empty); A and B grouped.
fn grouped() -> (Document, LayerId, LayerId, LayerId, LayerId) {
    let mut doc = Document::new(UVec2::splat(SIZE), 72.0);
    let a = doc.active;
    fill_rect(&mut doc, a, 0, 40, [255, 0, 0, 255]);
    let b = doc.add_layer(a).unwrap();
    fill_rect(&mut doc, b, 20, 64, [0, 0, 255, 255]);
    let c = doc.add_layer(b).unwrap();
    let g = doc.group(&[a, b]).unwrap();
    (doc, a, b, c, g)
}

#[test]
fn group_structure_keeps_children_contiguous_below_the_group() {
    let (doc, a, b, c, g) = grouped();
    let order: Vec<LayerId> = doc.layers.iter().map(|l| l.id).collect();
    assert_eq!(order, vec![a, b, g, c]);
    assert_eq!(doc.layer(g).unwrap().kind, LayerKind::Group);
    assert_eq!(doc.layer(a).unwrap().parent, Some(g));
    assert_eq!(doc.layer(b).unwrap().parent, Some(g));
    assert_eq!(doc.layer(c).unwrap().parent, None);
    assert_eq!(doc.descendants(g), vec![a, b]);
}

#[test]
fn group_opacity_and_blend_apply_to_children_together() {
    let (mut doc, _, _, _, g) = grouped();
    let mut p = doc.layer(g).unwrap().props.clone();
    p.opacity = 0.5;
    doc.set_props(g, p).unwrap();
    // Overlap (x 30): blue over red inside the group = blue, then 50% over paper.
    let o = px(&doc, 30, 10);
    assert!((o[0] as i32 - 128).abs() <= 2 && (o[1] as i32 - 128).abs() <= 2 && o[2] >= 253, "isolated group, not double-blended: {o:?}");
}

#[test]
fn hidden_group_hides_children() {
    let (mut doc, _, _, _, g) = grouped();
    let mut p = doc.layer(g).unwrap().props.clone();
    p.visible = false;
    doc.set_props(g, p).unwrap();
    assert_eq!(px(&doc, 10, 10), [255, 255, 255]);
    assert_eq!(px(&doc, 50, 10), [255, 255, 255]);
}

#[test]
fn ungroup_keeps_pixels_and_order() {
    let (mut doc, a, b, c, g) = grouped();
    let before = file::flatten(&doc, gpu());
    doc.ungroup(g).unwrap();
    let order: Vec<LayerId> = doc.layers.iter().map(|l| l.id).collect();
    assert_eq!(order, vec![a, b, c]);
    assert!(doc.layers.iter().all(|l| l.parent.is_none()));
    assert_eq!(file::flatten(&doc, gpu()), before);
}

#[test]
fn move_into_and_out_of_group() {
    let (mut doc, a, b, c, g) = grouped();
    doc.move_into(c, Some(g), 0).unwrap();
    let order: Vec<LayerId> = doc.layers.iter().map(|l| l.id).collect();
    assert_eq!(order, vec![c, a, b, g]);
    assert_eq!(doc.layer(c).unwrap().parent, Some(g));
    doc.move_into(a, None, 1).unwrap();
    let order: Vec<LayerId> = doc.layers.iter().map(|l| l.id).collect();
    assert_eq!(order, vec![c, b, g, a], "a moved out to the top level above the group");
    assert_eq!(doc.layer(a).unwrap().parent, None);
}

#[test]
fn groups_nest_at_most_four_deep() {
    let (mut doc, a, _, _, g) = grouped();
    let g2 = doc.group(&[a]).unwrap();
    let g3 = doc.group(&[g2]).unwrap();
    let g4 = doc.group(&[g3]).unwrap();
    assert!(doc.group(&[g4]).is_err(), "fifth level refused");
    let _ = g;
}

// ---- runtime: commands, undo, save, journal ----

fn start(dir: &Path) -> Engine {
    let e = Engine::start(EngineConfig { cache_dir: dir.join("cache"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(128) });
    e.send(Command::NewDocument { size: UVec2::splat(128), dpi: 72.0, path: dir.join("doc.pesto") });
    e.send(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 16.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    e.send(Command::SetColor([1.0, 0.0, 0.0, 1.0]));
    e
}

fn line(e: &Engine, y: f32) {
    let s = |x: f32, t: i64| InputSample { pos: Vec2::new(x, y), pressure: 1.0, tilt: 0.0, orientation: 0.0, time_ns: t * 1_000_000 };
    let st = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(st(StrokePhase::Down, vec![s(5.0, 0)]));
    e.send(st(StrokePhase::Move, (1..=12).map(|i| s(5.0 + i as f32 * 10.0, i * 4)).collect()));
    e.send(st(StrokePhase::Up, vec![s(125.0, 60)]));
}

fn layers(e: &Engine) -> (Vec<LayerInfo>, LayerId) {
    e.sync();
    e.poll_events().into_iter().rev().find_map(|ev| match ev {
        Event::LayersChanged { layers, active, .. } => Some((layers, active)),
        _ => None,
    }).expect("LayersChanged")
}

fn pick(e: &Engine, y: f32) -> [f32; 4] {
    e.send(Command::PickColor { x: 64.0, y, all_layers: true });
    e.sync();
    e.poll_events().into_iter().rev().find_map(|ev| if let Event::ColorPicked(c) = ev { Some(c) } else { None }).unwrap()
}

/// Two painted layers (red at y 40, blue at y 80) grouped; returns (bottom, top, group).
fn runtime_group(e: &Engine) -> (LayerId, LayerId, LayerId) {
    line(e, 40.0);
    let (_, bottom) = layers(e);
    e.send(Command::Layer(LayerCommand::Add));
    e.send(Command::SetColor([0.0, 0.0, 1.0, 1.0]));
    line(e, 80.0);
    let (_, top) = layers(e);
    e.send(Command::Layer(LayerCommand::Group { ids: vec![bottom, top] }));
    let (ls, _) = layers(e);
    let g = ls.iter().find(|l| l.kind == LayerKind::Group).expect("group layer").id;
    (bottom, top, g)
}

#[test]
fn group_command_undo_and_redo() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let (bottom, top, g) = runtime_group(&e);
    e.send(Command::Layer(LayerCommand::SetActive { id: g }));
    let (ls, _) = layers(&e);
    assert_eq!(ls.len(), 3);
    assert_eq!(ls.iter().find(|l| l.id == bottom).unwrap().parent, Some(g));
    e.send(Command::Undo);
    let (ls, _) = layers(&e);
    assert_eq!(ls.len(), 2);
    assert!(ls.iter().all(|l| l.parent.is_none()));
    e.send(Command::Redo);
    let (ls, _) = layers(&e);
    assert_eq!(ls.iter().find(|l| l.id == top).unwrap().parent, Some(g));
}

#[test]
fn delete_group_deletes_children_and_undo_restores() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::Layer(LayerCommand::Add)); // keep one layer outside the group
    let (outside_ls, outside) = layers(&e);
    let _ = outside_ls;
    e.send(Command::Layer(LayerCommand::SetActive { id: outside }));
    let (_, _, g) = runtime_group(&e);
    e.send(Command::Layer(LayerCommand::Delete { id: g }));
    let (ls, _) = layers(&e);
    assert_eq!(ls.len(), 1, "group and its two children deleted");
    e.send(Command::Undo);
    let (ls, _) = layers(&e);
    assert_eq!(ls.len(), 4);
    let c = pick(&e, 40.0);
    assert!(c[0] > 0.95 && c[1] < 0.05, "children's pixels back: {c:?}");
}

#[test]
fn move_keeps_group_contiguous() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let (bottom, top, g) = runtime_group(&e);
    e.send(Command::Layer(LayerCommand::Add));
    let (_, extra) = layers(&e);
    // Move the group to the top of the stack.
    e.send(Command::Layer(LayerCommand::Move { id: g, to: 3 }));
    let (ls, _) = layers(&e);
    let order: Vec<LayerId> = ls.iter().map(|l| l.id).collect();
    assert_eq!(order, vec![extra, bottom, top, g]);
}

#[test]
fn groups_save_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let (bottom, _, g) = runtime_group(&e);
    e.send(Command::Save);
    e.send(Command::Open(dir.path().join("doc.pesto")));
    let (ls, _) = layers(&e);
    assert_eq!(ls.iter().find(|l| l.id == bottom).unwrap().parent, Some(g));
    assert_eq!(ls.iter().find(|l| l.id == g).unwrap().kind, LayerKind::Group);
}

#[test]
fn journal_replays_groups_and_masks() {
    let dir = tempfile::tempdir().unwrap();
    let expect;
    {
        let e = start(dir.path());
        line(&e, 40.0);
        e.send(Command::Save);
        let (_, bottom, g) = runtime_group(&e);
        e.send(Command::Layer(LayerCommand::CreateMask { id: bottom, from_contents: false }));
        e.send(Command::Layer(LayerCommand::SetActive { id: bottom }));
        e.send(Command::Layer(LayerCommand::SetEditTarget(EditTarget::Mask)));
        line(&e, 80.0); // hides the blue line
        expect = (layers(&e).0, g);
        drop(e);
    }
    let e = Engine::start(EngineConfig { cache_dir: dir.path().join("cache2"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(128) });
    e.send(Command::Open(dir.path().join("doc.pesto")));
    let (ls, _) = layers(&e);
    assert_eq!(ls, expect.0, "same structure after recovery");
    let c = pick(&e, 80.0);
    assert!(c[0] > 0.95 && c[1] > 0.95 && c[2] > 0.95, "mask strokes recovered: {c:?}");
}

#[test]
fn moving_a_top_level_layer_next_to_a_group_never_lands_inside_it() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let (bottom, top, g) = runtime_group(&e);
    e.send(Command::Layer(LayerCommand::Add));
    let (_, extra) = layers(&e);
    // Thumbnail drag of the top layer to the group's slot (list index of the group entry = 2).
    e.send(Command::Layer(LayerCommand::Move { id: extra, to: 2 }));
    let (ls, _) = layers(&e);
    let order: Vec<LayerId> = ls.iter().map(|l| l.id).collect();
    assert_eq!(order, vec![extra, bottom, top, g], "moved below the whole group, not into its contents");
    assert_eq!(ls.iter().find(|l| l.id == extra).unwrap().parent, None);
    e.send(Command::Undo);
    let order: Vec<LayerId> = layers(&e).0.iter().map(|l| l.id).collect();
    assert_eq!(order, vec![bottom, top, g, extra]);
}
