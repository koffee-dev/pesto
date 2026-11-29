use glam::{UVec2, Vec2};
use pesto_engine::brush::{DabBlend, DabParams};
use pesto_engine::doc::undo::{capture_tiles, UndoRecord, UndoStack};
use pesto_engine::doc::{Document, LayerProps};
use pesto_engine::geom::IRect;
use pesto_engine::stroke_render::{StrokeRenderer, TipAtlas, TipRef};
use pesto_engine::test_support::gpu;

const W: u32 = 600;

fn paint_stroke(d: &mut Document, undo: &mut UndoStack, sr: &mut StrokeRenderer, y: f32) {
    let g = gpu();
    let id = d.active;
    sr.begin(g, d.size, DabBlend::Normal, 1.0, false);
    let dabs: Vec<_> = (0..50)
        .map(|i| DabParams { pos: Vec2::new(20.0 + i as f32 * 10.0, y), diameter: 30.0, angle: 0.0, roundness: 1.0, flow: 1.0, opacity_scale: 1.0, color: [0.2, 0.4, 0.9, 1.0], texture_depth: 0.0 })
        .collect();
    sr.add_dabs(g, &dabs, TipRef::Round { hardness: 1.0 }, None);
    let grid = d.layer_mut(id).unwrap().pixels.as_mut().unwrap();
    let before = capture_tiles(g, grid, sr.touched_tiles());
    sr.merge_into(g, grid);
    undo.push(UndoRecord::Pixels { layer: id, tiles: before });
}

fn read_all(d: &Document) -> Vec<u8> {
    d.layer(d.active).unwrap().pixels.as_ref().unwrap().read_rgba8(gpu(), IRect::new(0, 0, W as i32, W as i32))
}

fn setup() -> (Document, UndoStack, StrokeRenderer) {
    let g = gpu();
    (Document::new(UVec2::splat(W), 72.0), UndoStack::new(512 << 20, None), StrokeRenderer::new(g, TipAtlas::empty(g)))
}

#[test]
fn stroke_undo_restores_exact_pixels() {
    let (mut d, mut u, mut sr) = setup();
    paint_stroke(&mut d, &mut u, &mut sr, 100.0);
    let before = read_all(&d);
    paint_stroke(&mut d, &mut u, &mut sr, 120.0);
    let after = read_all(&d);
    assert_ne!(before, after);
    u.undo(&mut d, gpu()).unwrap();
    assert_eq!(read_all(&d), before);
    u.redo(&mut d, gpu()).unwrap();
    assert_eq!(read_all(&d), after);
}

#[test]
fn undo_restores_previously_empty_tiles_as_empty() {
    let (mut d, mut u, mut sr) = setup();
    paint_stroke(&mut d, &mut u, &mut sr, 300.0);
    assert!(d.layer(d.active).unwrap().pixels.as_ref().unwrap().tile_count() > 0);
    u.undo(&mut d, gpu()).unwrap();
    assert_eq!(d.layer(d.active).unwrap().pixels.as_ref().unwrap().tile_count(), 0);
}

#[test]
fn layer_ops_undo_redo() {
    let g = gpu();
    let (mut d, mut u, _) = setup();
    let first = d.active;
    let second = d.add_layer(first).unwrap();
    u.push(UndoRecord::AddLayer { id: second, index: 1, layer: None });
    let mut p = d.layer(second).unwrap().props.clone();
    p.opacity = 0.25;
    let old = d.set_props(second, p).unwrap();
    u.push(UndoRecord::Props { id: second, props: old });
    d.move_layer(second, 0).unwrap();
    u.push(UndoRecord::MoveLayer { id: second, from: 1, to: 0 });
    let (idx, layer) = d.delete_layer(first).unwrap();
    u.push(UndoRecord::DeleteLayer { index: idx, layer: Some(layer) });
    assert_eq!(d.ids(), vec![second]);

    u.undo(&mut d, g).unwrap();
    assert_eq!(d.ids(), vec![second, first]);
    u.undo(&mut d, g).unwrap();
    assert_eq!(d.ids(), vec![first, second]);
    u.undo(&mut d, g).unwrap();
    assert_eq!(d.layer(second).unwrap().props.opacity, 1.0);
    u.undo(&mut d, g).unwrap();
    assert_eq!(d.ids(), vec![first]);
    assert!(!u.can_undo());
    for _ in 0..4 {
        u.redo(&mut d, g).unwrap();
    }
    assert_eq!(d.ids(), vec![second]);
    assert_eq!(d.layer(second).unwrap().props.opacity, 0.25);
}

#[test]
fn redo_cleared_by_new_action() {
    let (mut d, mut u, mut sr) = setup();
    paint_stroke(&mut d, &mut u, &mut sr, 100.0);
    u.undo(&mut d, gpu()).unwrap();
    assert!(u.can_redo());
    let p: LayerProps = d.layer(d.active).unwrap().props.clone();
    u.push(UndoRecord::Props { id: d.active, props: p });
    assert!(!u.can_redo());
}

#[test]
fn spills_to_disk_over_budget_and_still_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let (mut d, _, mut sr) = setup();
    let mut u = UndoStack::new(1 << 20, Some(dir.path().to_path_buf()));
    let mut snapshots = vec![read_all(&d)];
    for i in 0..6 {
        paint_stroke(&mut d, &mut u, &mut sr, 60.0 + i as f32 * 80.0);
        snapshots.push(read_all(&d));
    }
    assert!(u.memory_bytes() <= 1 << 20);
    assert!(std::fs::read_dir(dir.path()).unwrap().count() > 0, "nothing spilled");
    for i in (0..6).rev() {
        u.undo(&mut d, gpu()).unwrap();
        assert_eq!(read_all(&d), snapshots[i], "undo step {i}");
    }
}

#[test]
fn keeps_at_least_100_records() {
    let (mut d, _, _) = setup();
    let mut u = UndoStack::new(0, None);
    let id = d.active;
    for i in 0..150 {
        let mut p = d.layer(id).unwrap().props.clone();
        p.opacity = i as f32 / 150.0;
        let old = d.set_props(id, p).unwrap();
        u.push(UndoRecord::Props { id, props: old });
    }
    let mut n = 0;
    while u.undo(&mut d, gpu()).is_some() {
        n += 1;
    }
    assert!(n >= 100, "only {n} undo steps");
}
