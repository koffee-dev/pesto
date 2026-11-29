use glam::{UVec2, Vec2};
use pesto_engine::doc::PaintBlock;
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, LayerCommand, SurfaceTarget};
use std::path::Path;

const SIZE: u32 = 256;

fn start(dir: &Path) -> Engine {
    let e = Engine::start(EngineConfig { cache_dir: dir.join("cache"), journal_limit_bytes: 64 << 20, ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e.send(Command::NewDocument { size: UVec2::splat(SIZE), dpi: 72.0, path: dir.join("doc.pesto") });
    e.send(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 12.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    e.send(Command::SetColor([0.0, 0.0, 0.0, 1.0]));
    e
}

fn s(x: f32, y: f32, t_ms: i64) -> InputSample {
    InputSample { pos: Vec2::new(x, y), pressure: 0.8, tilt: 0.0, orientation: 0.0, time_ns: t_ms * 1_000_000 }
}

fn stroke_cmd(phase: StrokePhase, samples: Vec<InputSample>) -> Command {
    Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] }
}

/// Draws a horizontal line at `y` from x=20 to x=236.
fn draw_line(e: &Engine, y: f32, up: bool) {
    e.send(stroke_cmd(StrokePhase::Down, vec![s(20.0, y, 0)]));
    let moves: Vec<_> = (1..=24).map(|i| s(20.0 + i as f32 * 9.0, y, i * 4)).collect();
    e.send(stroke_cmd(StrokePhase::Move, moves));
    if up {
        e.send(stroke_cmd(StrokePhase::Up, vec![s(236.0, y, 100)]));
    }
}

fn frame(e: &Engine) -> Vec<u32> {
    e.send(Command::RequestFrame { vsync_ns: 200_000_000 });
    e.sync();
    let mut buf = vec![0u32; (SIZE * SIZE) as usize];
    assert!(e.read_offscreen(&mut buf), "no frame");
    buf
}

/// Darkest red channel along a row of the offscreen frame (ARGB), inside the fitted canvas
/// (the fitted view leaves an 8% margin of surround colour).
fn darkest_on_row(buf: &[u32], y: u32) -> u32 {
    (24..SIZE - 24).map(|x| (buf[(y * SIZE + x) as usize] >> 16) & 0xFF).min().unwrap()
}

fn events(e: &Engine) -> Vec<Event> {
    e.sync();
    e.poll_events()
}

#[test]
fn engine_draws_stroke_offscreen() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let blank = frame(&e);
    // Fitted view: canvas centre is at the viewport centre.
    assert_eq!(darkest_on_row(&blank, SIZE / 2), 255, "paper should be white");
    draw_line(&e, SIZE as f32 / 2.0, true);
    let painted = frame(&e);
    assert!(darkest_on_row(&painted, SIZE / 2) < 40, "stroke not visible");
}

#[test]
fn live_stroke_is_visible_before_pen_up() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    draw_line(&e, SIZE as f32 / 2.0, false);
    assert!(darkest_on_row(&frame(&e), SIZE / 2) < 40);
}

#[test]
fn hidden_layer_stroke_emits_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let evs = events(&e);
    let (layers, _) = evs.iter().rev().find_map(|ev| match ev {
        Event::LayersChanged { layers, active, .. } => Some((layers.clone(), *active)),
        _ => None,
    }).unwrap();
    let mut props = layers[0].props.clone();
    props.visible = false;
    e.send(Command::Layer(LayerCommand::SetProps { id: layers[0].id, props }));
    draw_line(&e, 100.0, true);
    assert!(events(&e).contains(&Event::StrokeRejected { reason: PaintBlock::Hidden }));
}

#[test]
fn undo_event_state() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    draw_line(&e, 100.0, true);
    assert!(events(&e).contains(&Event::UndoState { can_undo: true, can_redo: false }));
    e.send(Command::Undo);
    assert!(events(&e).contains(&Event::UndoState { can_undo: false, can_redo: true }));
    assert_eq!(darkest_on_row(&frame(&e), 128), 255, "undo should remove the stroke");
}

#[test]
fn background_mid_stroke_commits_partial_stroke() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    draw_line(&e, SIZE as f32 / 2.0, false);
    e.send(Command::Background);
    let evs = events(&e);
    assert!(evs.iter().any(|ev| matches!(ev, Event::Saved { .. })), "{evs:?}");
    assert!(evs.contains(&Event::UndoState { can_undo: true, can_redo: false }));
    // Moves after the commit belong to no stroke and must not paint or panic.
    e.send(stroke_cmd(StrokePhase::Move, vec![s(30.0, 30.0, 300)]));
    e.send(stroke_cmd(StrokePhase::Up, vec![s(31.0, 30.0, 304)]));
    assert!(darkest_on_row(&frame(&e), SIZE / 2) < 40, "partial stroke lost");
    drop(e);
    let e2 = Engine::start(EngineConfig { cache_dir: dir.path().join("cache2"), ..Default::default() });
    e2.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e2.send(Command::Open(dir.path().join("doc.pesto")));
    assert!(darkest_on_row(&frame(&e2), SIZE / 2) < 40, "partial stroke not saved");
}

#[test]
fn crash_without_save_recovers_from_journal() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::Save);
    draw_line(&e, SIZE as f32 / 2.0, true);
    e.sync();
    // Simulated crash: the engine goes away without saving.
    drop(e);
    let e2 = Engine::start(EngineConfig { cache_dir: dir.path().join("cache2"), ..Default::default() });
    e2.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e2.send(Command::Open(dir.path().join("doc.pesto")));
    assert!(events(&e2).contains(&Event::Recovered { entries: 1 }));
    assert!(darkest_on_row(&frame(&e2), SIZE / 2) < 40);
}

#[test]
fn journal_compacts_over_threshold() {
    let dir = tempfile::tempdir().unwrap();
    let e = Engine::start(EngineConfig { cache_dir: dir.path().join("cache"), journal_limit_bytes: 1, ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e.send(Command::NewDocument { size: UVec2::splat(SIZE), dpi: 72.0, path: dir.path().join("doc.pesto") });
    draw_line(&e, 60.0, true);
    draw_line(&e, 160.0, true);
    e.sync();
    let saves = e.poll_events().iter().filter(|ev| matches!(ev, Event::Saved { .. })).count();
    assert!(saves >= 2, "journal never compacted ({saves} saves)");
    assert!(std::fs::metadata(dir.path().join("doc.journal")).map_or(0, |m| m.len()) == 0);
}

#[test]
fn brushes_are_listed_on_request() {
    let dir = tempfile::tempdir().unwrap();
    let brushes = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets/brushes");
    let e = Engine::start(EngineConfig { cache_dir: dir.path().join("cache"), brushes_dir: Some(brushes), ..Default::default() });
    e.send(Command::RequestBrushes);
    let list = events(&e).into_iter().find_map(|ev| match ev {
        Event::Brushes(b) => Some(b),
        _ => None,
    }).expect("no Brushes event");
    assert!(list.iter().any(|b| b.id == "pesto.sketch.pencil" && b.category == "Sketching"));
    assert!(list.len() >= 13);
}

#[test]
fn brush_presets_can_be_edited_live_and_saved() {
    let dir = tempfile::tempdir().unwrap();
    let brushes = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets/brushes");
    let e = Engine::start(EngineConfig { cache_dir: dir.path().join("cache"), brushes_dir: Some(brushes), ..Default::default() });
    e.send(Command::RequestBrushPreset("pesto.sketch.pencil".into()));
    let mut preset = events(&e).into_iter().find_map(|ev| match ev {
        Event::BrushPreset(p) => Some(p),
        _ => None,
    }).expect("no BrushPreset event");
    assert_eq!(preset.id, "pesto.sketch.pencil");
    preset.spacing = 0.33;
    e.send(Command::UpsertBrush(preset.clone()));
    e.send(Command::RequestBrushPreset("pesto.sketch.pencil".into()));
    let again = events(&e).into_iter().find_map(|ev| match ev {
        Event::BrushPreset(p) => Some(p),
        _ => None,
    }).unwrap();
    assert_eq!(again.spacing, 0.33);

    let out = dir.path().join("user-brushes");
    std::fs::create_dir_all(&out).unwrap();
    preset.id = "user.my_pencil".into();
    e.send(Command::UpsertBrush(preset.clone()));
    e.send(Command::SaveBrush { id: preset.id.clone(), dir: out.clone() });
    e.sync();
    let lib = pesto_engine::brush::library::Library::load_dir(&out);
    let saved = lib.presets.iter().find(|p| p.id == "user.my_pencil").expect("saved brush not loadable");
    assert_eq!(saved.spacing, 0.33);
    assert!(lib.tips.iter().any(|(n, _)| n == "tips/pencil.png"), "tip image not saved with the brush");
}

fn picked(e: &Engine) -> [f32; 4] {
    events(e).into_iter().rev().find_map(|ev| if let Event::ColorPicked(c) = ev { Some(c) } else { None }).expect("no ColorPicked event")
}

#[test]
fn pick_color_returns_composite_pixel() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetColor([1.0, 0.0, 0.0, 1.0]));
    draw_line(&e, 128.0, true);
    e.send(Command::PickColor { x: 128.0, y: 128.0, all_layers: true });
    let c = picked(&e);
    assert!(c[0] > 0.97 && c[1] < 0.03 && c[2] < 0.03 && c[3] > 0.99, "picked {c:?}");
    // Active layer only, away from the stroke: transparent.
    e.send(Command::PickColor { x: 128.0, y: 40.0, all_layers: false });
    assert_eq!(picked(&e)[3], 0.0);
}

#[test]
fn pick_color_outside_canvas_returns_paper() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::PickColor { x: -10.0, y: -10.0, all_layers: true });
    assert_eq!(picked(&e), [1.0, 1.0, 1.0, 1.0]);
    e.send(Command::PickColor { x: 60.0, y: 60.0, all_layers: true });
    assert_eq!(picked(&e), [1.0, 1.0, 1.0, 1.0]);
}

fn layers(e: &Engine) -> (Vec<pesto_engine::runtime::LayerInfo>, pesto_engine::doc::LayerId) {
    events(e).into_iter().rev().find_map(|ev| match ev {
        Event::LayersChanged { layers, active, .. } => Some((layers, active)),
        _ => None,
    }).expect("no LayersChanged")
}

fn pick_active(e: &Engine, x: f32, y: f32) -> [f32; 4] {
    e.send(Command::PickColor { x, y, all_layers: false });
    picked(e)
}

#[test]
fn duplicate_layer_copies_pixels_and_props_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetColor([1.0, 0.0, 0.0, 1.0]));
    draw_line(&e, 128.0, true);
    let (before, active) = layers(&e);
    let mut props = before[0].props.clone();
    props.opacity = 0.6;
    e.send(Command::Layer(LayerCommand::SetProps { id: active, props }));
    e.send(Command::Layer(LayerCommand::Duplicate { id: active }));
    let (after, new_active) = layers(&e);
    assert_eq!(after.len(), 2);
    assert_ne!(new_active, active, "the copy becomes active");
    let copy = after.iter().find(|l| l.id == new_active).unwrap();
    assert_eq!(copy.props.name, format!("{} copy", before[0].props.name));
    assert_eq!(copy.props.opacity, 0.6);
    assert_eq!(after.last().unwrap().id, new_active, "copy sits above the original (layers are bottom to top)");
    let c = pick_active(&e, 128.0, 128.0);
    assert!(c[0] > 0.97 && c[3] > 0.99, "copy has the pixels: {c:?}");
    e.send(Command::Undo);
    assert_eq!(layers(&e).0.len(), 1);
}

#[test]
fn merge_down_combines_with_opacity_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::SetColor([1.0, 0.0, 0.0, 1.0]));
    draw_line(&e, 100.0, true);
    let (_, lower) = layers(&e);
    e.send(Command::Layer(LayerCommand::Add));
    let (ls, upper) = layers(&e);
    let mut props = ls.iter().find(|l| l.id == upper).unwrap().props.clone();
    props.opacity = 0.5;
    e.send(Command::Layer(LayerCommand::SetProps { id: upper, props }));
    e.send(Command::SetColor([0.0, 0.0, 1.0, 1.0]));
    draw_line(&e, 150.0, true);
    e.send(Command::Layer(LayerCommand::MergeDown { id: upper }));
    let (merged, active) = layers(&e);
    assert_eq!(merged.len(), 1);
    assert_eq!(active, lower);
    let blue = pick_active(&e, 128.0, 150.0);
    assert!(blue[2] > 0.97 && (blue[3] - 0.5).abs() < 0.03, "upper merged at its opacity: {blue:?}");
    let red = pick_active(&e, 128.0, 100.0);
    assert!(red[0] > 0.97 && red[3] > 0.99, "lower kept: {red:?}");
    e.send(Command::Undo);
    let (restored, _) = layers(&e);
    assert_eq!(restored.len(), 2);
    e.send(Command::Layer(LayerCommand::SetActive { id: lower }));
    assert_eq!(pick_active(&e, 128.0, 150.0)[3], 0.0, "lower layer's pixels restored");
}

#[test]
fn merge_down_on_bottom_layer_does_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let (_, only) = layers(&e);
    e.send(Command::Layer(LayerCommand::MergeDown { id: only }));
    let evs = events(&e);
    assert!(evs.iter().all(|ev| !matches!(ev, Event::LayersChanged { .. } | Event::UndoState { .. })), "no change: {evs:?}");
}

#[test]
fn hide_others_toggles() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::Layer(LayerCommand::Add));
    e.send(Command::Layer(LayerCommand::Add));
    let (_, active) = layers(&e);
    e.send(Command::Layer(LayerCommand::HideOthers { id: active }));
    let (ls, _) = layers(&e);
    assert!(ls.iter().all(|l| l.props.visible == (l.id == active)), "{ls:?}");
    e.send(Command::Layer(LayerCommand::HideOthers { id: active }));
    assert!(layers(&e).0.iter().all(|l| l.props.visible), "second time shows all again");
    e.send(Command::Undo);
    assert!(layers(&e).0.iter().all(|l| l.props.visible == (l.id == active)), "undo is one step");
}

#[test]
fn rename_document_moves_file_and_journal() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    draw_line(&e, 100.0, true);
    e.send(Command::Save);
    e.send(Command::RenameDocument("Sketch 2".into()));
    let opened = events(&e).into_iter().rev().find_map(|ev| match ev {
        Event::DocumentOpened { path, .. } => Some(path),
        _ => None,
    }).expect("DocumentOpened after rename");
    assert_eq!(opened, dir.path().join("Sketch 2.pesto"));
    assert!(opened.exists());
    assert!(!dir.path().join("doc.pesto").exists());
    assert!(!dir.path().join("doc.journal").exists());
    draw_line(&e, 140.0, true);
    e.send(Command::Undo);
    assert!(events(&e).contains(&Event::UndoState { can_undo: true, can_redo: true }), "undo history survives the rename");
}

#[test]
fn brush_preview_png_has_stroke_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    e.send(Command::RenderBrushPreview { id: "pesto.builtin.round".into(), width: 200, height: 60, size_px: 12.0, color: [0.0, 0.0, 0.0, 1.0] });
    let (id, png) = events(&e).into_iter().find_map(|ev| match ev {
        Event::BrushPreview { id, png } => Some((id, png)),
        _ => None,
    }).expect("no BrushPreview");
    assert_eq!(id, "pesto.builtin.round");
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (200, 60));
    assert_eq!(img.get_pixel(0, 0)[3], 0, "transparent background");
    let inked = img.pixels().filter(|p| p[3] > 128).count();
    assert!(inked > 200, "stroke pixels: {inked}");
    // The document is untouched.
    assert_eq!(darkest_on_row(&frame(&e), 30), 255);
}

#[test]
fn imported_brush_file_joins_the_library_and_renders() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../assets/brushes");
    let file = std::fs::read_dir(&assets).unwrap().filter_map(|f| f.ok().map(|f| f.path()))
        .find(|p| p.extension().is_some_and(|x| x == "pbrush")).expect("an asset brush");
    e.send(Command::ImportBrushes(file.clone()));
    let list = events(&e).into_iter().rev().find_map(|ev| if let Event::Brushes(b) = ev { Some(b) } else { None }).expect("Brushes after import");
    let id = file.file_stem().unwrap().to_string_lossy().to_string();
    assert!(list.iter().any(|b| b.id == id), "{id} not in {:?}", list.iter().map(|b| &b.id).collect::<Vec<_>>());
    e.send(Command::RenderBrushPreview { id: id.clone(), width: 160, height: 48, size_px: 10.0, color: [0.0, 0.0, 0.0, 1.0] });
    let png = events(&e).into_iter().find_map(|ev| if let Event::BrushPreview { png, .. } = ev { Some(png) } else { None }).unwrap();
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    assert!(img.pixels().any(|p| p[3] > 100));
}

fn pad_image(e: &Engine) -> image::RgbaImage {
    let png = events(e).into_iter().rev().find_map(|ev| if let Event::PadImage { png } = ev { Some(png) } else { None }).expect("no PadImage");
    image::load_from_memory(&png).unwrap().to_rgba8()
}

#[test]
fn try_brush_pad_accumulates_strokes_with_the_current_brush_and_clears() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    let line = |y: f32| (0..20).map(|i| s(10.0 + i as f32 * 10.0, y, i * 4)).collect::<Vec<_>>();
    e.send(Command::PadStroke { width: 240, height: 100, samples: line(30.0) });
    let one = pad_image(&e);
    assert_eq!(one.dimensions(), (240, 100));
    assert!(one.get_pixel(100, 30)[3] > 200, "stroke drawn");
    assert_eq!(one.get_pixel(100, 70)[3], 0);
    e.send(Command::PadStroke { width: 240, height: 100, samples: line(70.0) });
    let two = pad_image(&e);
    assert!(two.get_pixel(100, 30)[3] > 200 && two.get_pixel(100, 70)[3] > 200, "strokes accumulate");
    e.send(Command::PadClear);
    assert_eq!(pad_image(&e).pixels().filter(|p| p[3] > 0).count(), 0);
    // The document is untouched and no undo step was recorded.
    assert!(!events(&e).iter().any(|ev| matches!(ev, Event::UndoState { can_undo: true, .. })));
}
