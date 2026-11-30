//! Basic Motion: frames as hidden groups, onion skin, playback and persistence.

use glam::{UVec2, Vec2};
use pesto_engine::doc::Playback;
use pesto_engine::input::{InputSample, StrokePhase, ToolKind};
use pesto_engine::runtime::{Command, Engine, EngineConfig, Event, LayerInfo, MotionCommand, MotionInfo, SurfaceTarget};
use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

const SIZE: u32 = 256;
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

fn start(dir: &Path) -> Engine {
    let e = Engine::start(EngineConfig { cache_dir: dir.join("cache"), ..Default::default() });
    e.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e.send(Command::NewDocument { size: UVec2::splat(SIZE), dpi: 72.0, path: dir.join("doc.pesto") });
    e.send(Command::SetBrush { preset_id: "pesto.builtin.round".into(), size_px: 14.0, flow: 1.0, opacity: 1.0, smoothing: 0.0 });
    e.send(Command::SetColor(RED));
    e
}

fn events(e: &Engine) -> Vec<Event> {
    e.sync();
    e.poll_events()
}

fn motion(e: &Engine) -> MotionInfo {
    e.send(Command::Motion(MotionCommand::RequestState));
    events(e)
        .into_iter()
        .rev()
        .find_map(|ev| match ev {
            Event::Motion(m) => Some(m),
            _ => None,
        })
        .expect("Motion event")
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

fn draw_line(e: &Engine, y: f32) {
    let s = |x: f32, t: i64| InputSample { pos: Vec2::new(x, y), pressure: 0.9, tilt: 0.0, orientation: 0.0, time_ns: t * 1_000_000 };
    let cmd = |phase, samples| Command::Stroke { phase, tool: ToolKind::Stylus, samples, predicted: vec![] };
    e.send(cmd(StrokePhase::Down, vec![s(30.0, 0)]));
    e.send(cmd(StrokePhase::Move, (1..=20).map(|i| s(30.0 + i as f32 * 9.0, i * 4)).collect()));
    e.send(cmd(StrokePhase::Up, vec![s(226.0, 80)]));
}

fn image(e: &Engine, dir: &Path, name: &str) -> Vec<u8> {
    let path = dir.join(format!("{name}.png"));
    e.send(Command::ExportPng(path.clone()));
    e.sync();
    image::open(&path).unwrap().to_rgba8().into_raw()
}

fn pixel(img: &[u8], x: u32, y: u32) -> [u8; 4] {
    let i = ((y * SIZE + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

fn is_ink(p: [u8; 4]) -> bool {
    (p[0] as u32) + (p[1] as u32) + (p[2] as u32) < 600
}

fn ink_rows(e: &Engine, dir: &Path, name: &str) -> Vec<u32> {
    let img = image(e, dir, name);
    (0..SIZE).filter(|y| (0..SIZE).any(|x| is_ink(pixel(&img, x, *y)))).collect()
}

fn enable(e: &Engine) {
    e.send(Command::Motion(MotionCommand::Enable));
    e.sync();
}

#[test]
fn enabling_motion_wraps_the_layers_in_frame_one() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    draw_line(&e, 128.0);
    let (before, _) = layers(&e);
    assert_eq!(before.len(), 1);
    enable(&e);
    let m = motion(&e);
    assert!(m.enabled);
    assert_eq!(m.frames.len(), 1);
    assert_eq!(m.current, 0);
    let (after, _) = layers(&e);
    assert_eq!(after.len(), 1, "the frame group itself is hidden from the layer strip");
    assert_eq!(after[0].id, before[0].id, "the drawing keeps its layer");
    assert_eq!(after[0].parent, None, "frame children look top-level");
    assert_line_at(&ink_rows(&e, dir.path(), "enabled"), 128);
    // Undo takes Motion back off and unpacks the frame.
    e.send(Command::Undo);
    assert!(motion(&e).frames.is_empty());
    assert_eq!(layers(&e).0.len(), 1);
    e.send(Command::Redo);
    assert_eq!(motion(&e).frames.len(), 1);
    assert_eq!(layers(&e).0.len(), 1);
}

#[test]
fn new_frames_are_blank_and_switch_the_artwork() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    enable(&e);
    draw_line(&e, 60.0);
    assert_line_at(&ink_rows(&e, dir.path(), "frame1"), 60);
    e.send(Command::Motion(MotionCommand::AddFrame));
    let m = motion(&e);
    assert_eq!(m.frames.len(), 2);
    assert_eq!(m.current, 1);
    assert!(ink_rows(&e, dir.path(), "frame2").is_empty(), "a new frame is blank");
    let (ls, _) = layers(&e);
    assert_eq!(ls.len(), 1, "the new frame has one empty layer");
    draw_line(&e, 180.0);
    assert_line_at(&ink_rows(&e, dir.path(), "frame2-drawn"), 180);
    e.send(Command::Motion(MotionCommand::SelectFrame { index: 0 }));
    assert_eq!(motion(&e).current, 0);
    assert_line_at(&ink_rows(&e, dir.path(), "back-on-frame1"), 60);
}

#[test]
fn frames_duplicate_delete_and_undo_with_their_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    enable(&e);
    draw_line(&e, 60.0);
    e.send(Command::Motion(MotionCommand::DuplicateFrame));
    let m = motion(&e);
    assert_eq!(m.frames.len(), 2);
    assert_eq!(m.current, 1);
    assert_line_at(&ink_rows(&e, dir.path(), "copy"), 60);
    // Undo removes the duplicate frame, redo brings it back.
    e.send(Command::Undo);
    assert_eq!(motion(&e).frames.len(), 1);
    assert_eq!(motion(&e).current, 0);
    e.send(Command::Redo);
    assert_eq!(motion(&e).frames.len(), 2);
    assert_line_at(&ink_rows(&e, dir.path(), "copy-redone"), 60);
    // Delete the duplicate; undo restores it with its pixels.
    e.send(Command::Motion(MotionCommand::DeleteFrame { index: 1 }));
    let m = motion(&e);
    assert_eq!(m.frames.len(), 1);
    assert_eq!(m.current, 0);
    assert_line_at(&ink_rows(&e, dir.path(), "deleted"), 60);
    e.send(Command::Undo);
    let m = motion(&e);
    assert_eq!(m.frames.len(), 2);
    assert_eq!(m.current, 1, "undo returns to the deleted frame");
    assert_line_at(&ink_rows(&e, dir.path(), "delete-undone"), 60);
}

#[test]
fn frames_reorder() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    enable(&e);
    draw_line(&e, 40.0);
    e.send(Command::Motion(MotionCommand::AddFrame));
    draw_line(&e, 200.0);
    let before = motion(&e);
    assert_line_at(&ink_rows(&e, dir.path(), "second"), 200);
    e.send(Command::Motion(MotionCommand::MoveFrame { from: 1, to: 0 }));
    let after = motion(&e);
    assert_eq!(after.frames, vec![before.frames[1], before.frames[0]]);
    assert_eq!(after.current, 0, "the current frame stays current");
    assert_line_at(&ink_rows(&e, dir.path(), "reordered"), 200);
    e.send(Command::Motion(MotionCommand::SelectFrame { index: 1 }));
    assert_line_at(&ink_rows(&e, dir.path(), "other"), 40);
    e.send(Command::Undo);
    assert_eq!(motion(&e).frames, before.frames);
}

#[test]
fn playback_advances_and_loops() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    enable(&e);
    e.send(Command::Motion(MotionCommand::AddFrame));
    e.send(Command::Motion(MotionCommand::SelectFrame { index: 0 }));
    e.send(Command::Motion(MotionCommand::SetSettings { fps: Some(60), playback: Some(Playback::Loop), onion_skin: None, onion_frames: None, onion_opacity: None, timeline: None }));
    e.send(Command::Motion(MotionCommand::Play));
    sleep(Duration::from_millis(40));
    e.send(Command::RequestFrame { vsync_ns: 0 });
    e.sync();
    assert_eq!(motion(&e).current, 1, "playback moved to the next frame");
    sleep(Duration::from_millis(40));
    e.send(Command::RequestFrame { vsync_ns: 0 });
    e.sync();
    assert_eq!(motion(&e).current, 0, "Loop wraps to the first frame");
    e.send(Command::Motion(MotionCommand::Pause));
    assert!(!motion(&e).playing);
}

#[test]
fn onion_skin_draws_neighbouring_frames() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    enable(&e);
    draw_line(&e, 60.0);
    e.send(Command::Motion(MotionCommand::AddFrame));
    draw_line(&e, 190.0);
    // Off: only the current frame's line reaches the screen.
    let off = screen_rows(&e);
    assert!(off.iter().any(|y| *y > 150), "current frame visible: {off:?}");
    assert!(!off.iter().any(|y| *y < 110), "previous frame hidden: {off:?}");
    e.send(Command::Motion(MotionCommand::SetSettings { fps: None, playback: None, onion_skin: Some(true), onion_frames: Some(1), onion_opacity: Some(0.5), timeline: None }));
    let on = screen_rows(&e);
    assert!(on.iter().any(|y| *y < 110), "the previous frame is onion-skinned: {on:?}");
    assert!(on.iter().any(|y| *y > 150), "the current frame is still there: {on:?}");
}

/// Rows of the offscreen frame that contain something dark (screen px, fitted canvas).
fn screen_rows(e: &Engine) -> Vec<u32> {
    e.send(Command::RequestFrame { vsync_ns: 0 });
    e.sync();
    let mut buf = vec![0u32; (SIZE * SIZE) as usize];
    assert!(e.read_offscreen(&mut buf), "no frame");
    (16..SIZE - 16)
        .filter(|y| (16..SIZE - 16).any(|x| {
            let p = buf[(y * SIZE + x) as usize];
            let (r, g) = ((p >> 16) & 0xFF, (p >> 8) & 0xFF);
            // Red ink (the surround and paper are grey/white: r == g).
            r > 100 && r > g + 40
        }))
        .collect()
}

fn assert_line_at(rows: &[u32], y: u32) {
    assert!(rows.iter().any(|r| (*r as i32 - y as i32).abs() <= 8), "no line at y={y}: {rows:?}");
    assert!(rows.iter().all(|r| (*r as i32 - y as i32).abs() <= 14), "unexpected ink away from y={y}: {rows:?}");
}

#[test]
fn motion_and_frames_survive_save_and_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("doc.pesto");
    let e = start(dir.path());
    enable(&e);
    draw_line(&e, 60.0);
    e.send(Command::Motion(MotionCommand::AddFrame));
    draw_line(&e, 190.0);
    e.send(Command::Motion(MotionCommand::SetSettings { fps: Some(24), playback: Some(Playback::Bounce), onion_skin: Some(true), onion_frames: Some(2), onion_opacity: Some(0.6), timeline: None }));
    e.send(Command::Save);
    e.sync();
    drop(e);
    let _ = std::fs::remove_file(dir.path().join("doc.journal"));

    let e2 = Engine::start(EngineConfig { cache_dir: dir.path().join("cache2"), ..Default::default() });
    e2.attach(SurfaceTarget::Offscreen { size: UVec2::splat(SIZE) });
    e2.send(Command::Open(path));
    e2.sync();
    let m = motion(&e2);
    assert_eq!(m.frames.len(), 2);
    assert_eq!(m.current, 1);
    assert_eq!(m.fps, 24);
    assert_eq!(m.playback, Playback::Bounce);
    assert!(m.onion_skin && m.onion_frames == 2 && (m.onion_opacity - 0.6).abs() < 0.01);
    assert_line_at(&ink_rows(&e2, dir.path(), "reopened"), 190);
    e2.send(Command::Motion(MotionCommand::SelectFrame { index: 0 }));
    assert_line_at(&ink_rows(&e2, dir.path(), "reopened-other"), 60);
}

#[test]
fn drawing_after_switching_frames_lands_in_that_frame() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    enable(&e);
    draw_line(&e, 60.0);
    e.send(Command::Motion(MotionCommand::AddFrame));
    draw_line(&e, 180.0);
    e.send(Command::Motion(MotionCommand::SelectFrame { index: 0 }));
    let m = motion(&e);
    let (ls, active) = layers(&e);
    assert!(!m.frames.iter().any(|f| f.0 == active), "a frame group is never the active layer");
    assert!(ls.iter().any(|l| l.id.0 == active && l.kind != pesto_engine::doc::LayerKind::Group), "the active layer is one of the frame's layers");
    // Drawing on frame 1 now adds to frame 1 (it used to be rejected: the frame group was active).
    draw_line(&e, 120.0);
    let rows = ink_rows(&e, dir.path(), "frame1-again");
    assert!(rows.iter().any(|r| (*r as i32 - 60).abs() <= 8) && rows.iter().any(|r| (*r as i32 - 120).abs() <= 8), "{rows:?}");
    assert!(!rows.iter().any(|r| (*r as i32 - 180).abs() <= 8), "frame 2 stays separate: {rows:?}");
}

#[test]
fn moving_a_layer_to_the_strip_top_level_keeps_it_in_the_frame() {
    let dir = tempfile::tempdir().unwrap();
    let e = start(dir.path());
    enable(&e);
    draw_line(&e, 60.0);
    e.send(Command::Layer(pesto_engine::runtime::LayerCommand::Add));
    let (ls, active) = layers(&e);
    assert_eq!(ls.len(), 2);
    e.send(Command::Layer(pesto_engine::runtime::LayerCommand::MoveInto { id: pesto_engine::doc::LayerId(active), group: None, index: 0 }));
    let (ls, _) = layers(&e);
    assert_eq!(ls.len(), 2, "the moved layer is still listed in the current frame");
    assert_line_at(&ink_rows(&e, dir.path(), "moved"), 60);
}
