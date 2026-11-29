use glam::{UVec2, Vec2};
use pesto_engine::brush::{DabBlend, DabParams, TextureMode};
use pesto_engine::geom::IRect;
use pesto_engine::gpu::{TileGrid, TILE};
use pesto_engine::stroke_render::{StrokeRenderer, TextureRef, TipAtlas, TipRef};
use pesto_engine::test_support::{assert_golden, gpu};

fn dab(x: f32, y: f32, diameter: f32, flow: f32) -> DabParams {
    DabParams {
        pos: Vec2::new(x, y),
        diameter,
        angle: 0.0,
        roundness: 1.0,
        flow,
        opacity_scale: 1.0,
        color: [1.0, 1.0, 1.0, 1.0],
        texture_depth: 0.0,
    }
}

struct Run {
    renderer: StrokeRenderer,
    layer: TileGrid,
}

fn setup(canvas: u32) -> Run {
    let g = gpu();
    Run {
        renderer: StrokeRenderer::new(g, TipAtlas::empty(g)),
        layer: TileGrid::new(wgpu::TextureFormat::Rgba8Unorm, UVec2::splat(canvas)),
    }
}

fn paint(run: &mut Run, mode: DabBlend, opacity: f32, alpha_lock: bool, dabs: &[DabParams], tip: TipRef, tex: Option<TextureRef>) {
    let g = gpu();
    let canvas = run.layer.canvas();
    run.renderer.begin(g, canvas, mode, opacity, alpha_lock);
    run.renderer.add_dabs(g, dabs, tip, tex);
    run.renderer.merge_into(g, &mut run.layer);
}

fn alpha_at(run: &Run, x: i32, y: i32) -> u8 {
    run.layer.read_rgba8(gpu(), IRect::new(x, y, x + 1, y + 1))[3]
}

#[test]
fn hard_round_dab_covers_disc() {
    let mut r = setup(256);
    paint(&mut r, DabBlend::Normal, 1.0, false, &[dab(128.0, 128.0, 64.0, 1.0)], TipRef::Round { hardness: 1.0 }, None);
    let px = r.layer.read_rgba8(gpu(), IRect::new(0, 0, 256, 256));
    for y in 0..256 {
        for x in 0..256 {
            let d = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - Vec2::splat(128.0)).length();
            let a = px[(y * 256 + x) * 4 + 3];
            if d <= 31.0 {
                assert!(a >= 250, "inside ({x},{y}) d {d} alpha {a}");
            }
            if d >= 33.0 {
                assert_eq!(a, 0, "outside ({x},{y}) d {d}");
            }
        }
    }
}

#[test]
fn soft_dab_falls_off_smoothly() {
    let mut r = setup(256);
    paint(&mut r, DabBlend::Normal, 1.0, false, &[dab(128.0, 128.0, 100.0, 1.0)], TipRef::Round { hardness: 0.0 }, None);
    let row: Vec<u8> = (128..180).map(|x| alpha_at(&r, x, 128)).collect();
    assert!(row.windows(2).all(|w| w[1] <= w[0]), "{row:?}");
    assert!(row[0] > row[25] && row[25] > row[45]);
}

#[test]
fn flow_builds_up_but_never_exceeds_opacity() {
    let mut r = setup(256);
    let dabs = vec![dab(100.0, 100.0, 40.0, 0.1); 200];
    paint(&mut r, DabBlend::Normal, 0.5, false, &dabs, TipRef::Round { hardness: 1.0 }, None);
    let a = alpha_at(&r, 100, 100) as i32;
    assert!((a - 128).abs() <= 1, "alpha {a}");
}

#[test]
fn low_flow_soft_brush_reaches_opacity() {
    let mut r = setup(256);
    let dabs = vec![dab(100.0, 100.0, 60.0, 0.02); 2000];
    paint(&mut r, DabBlend::Normal, 1.0, false, &dabs, TipRef::Round { hardness: 0.0 }, None);
    assert!(alpha_at(&r, 100, 100) >= 254);
}

#[test]
fn erase_removes_alpha() {
    let g = gpu();
    let mut r = setup(256);
    r.layer.write_rgba8(g, IRect::new(0, 0, 256, 256), &vec![255u8; 256 * 256 * 4]);
    paint(&mut r, DabBlend::Erase, 1.0, false, &[dab(128.0, 128.0, 40.0, 1.0)], TipRef::Round { hardness: 1.0 }, None);
    assert_eq!(alpha_at(&r, 128, 128), 0);
    assert_eq!(alpha_at(&r, 10, 10), 255);
}

#[test]
fn alpha_lock_preserves_transparent_pixels() {
    let g = gpu();
    let mut r = setup(256);
    // Opaque black on the left half only.
    let mut half = vec![0u8; 256 * 256 * 4];
    for y in 0..256 {
        for x in 0..128 {
            half[(y * 256 + x) * 4 + 3] = 255;
        }
    }
    r.layer.write_rgba8(g, IRect::new(0, 0, 256, 256), &half);
    let dabs: Vec<_> = (0..40).map(|i| dab(60.0 + i as f32 * 4.0, 128.0, 30.0, 1.0)).collect();
    paint(&mut r, DabBlend::Normal, 1.0, true, &dabs, TipRef::Round { hardness: 1.0 }, None);
    let left = r.layer.read_rgba8(g, IRect::new(100, 128, 101, 129));
    assert_eq!(left, vec![255, 255, 255, 255]);
    assert_eq!(alpha_at(&r, 180, 128), 0);
}

#[test]
fn tiny_dabs_do_not_vanish() {
    let mut r = setup(256);
    let dabs: Vec<_> = (0..200).map(|i| dab(20.0 + i as f32 * 0.5, 50.5, 0.6, 1.0)).collect();
    paint(&mut r, DabBlend::Normal, 1.0, false, &dabs, TipRef::Round { hardness: 1.0 }, None);
    for x in 22..118 {
        assert!(alpha_at(&r, x, 50) > 0, "gap at x={x}");
    }
}

#[test]
fn huge_dab_at_edge_clips_to_canvas() {
    let mut r = setup(1000);
    paint(&mut r, DabBlend::Normal, 1.0, false, &[dab(0.0, 0.0, 4000.0, 1.0)], TipRef::Round { hardness: 1.0 }, None);
    let max = (1000 + TILE - 1) / TILE;
    assert!(r.renderer.touched_tiles().iter().all(|k| k.x >= 0 && k.y >= 0 && (k.x as u32) < max && (k.y as u32) < max));
    assert_eq!(alpha_at(&r, 999, 999), 255);
}

#[test]
fn golden_textured_pencil_stroke() {
    let g = gpu();
    let grain = pesto_engine::test_support::noise_grain(256, 42);
    let atlas = TipAtlas::new(g, &[], &[("noise".into(), grain)]);
    let mut r = Run { renderer: StrokeRenderer::new(g, atlas), layer: TileGrid::new(wgpu::TextureFormat::Rgba8Unorm, UVec2::new(256, 128)) };
    let dabs: Vec<_> = (0..180)
        .map(|i| {
            let t = i as f32 / 179.0;
            DabParams { color: [0.15, 0.15, 0.2, 1.0], texture_depth: 1.0, ..dab(20.0 + t * 216.0, 64.0 + (t * 6.0).sin() * 30.0, 14.0 * (0.4 + t * 0.6), 0.6) }
        })
        .collect();
    let tex = TextureRef { index: 0, scale: 0.5, brightness: 0.0, contrast: 0.3, mode: TextureMode::Subtract, each_tip: true, depth: 1.0 };
    paint(&mut r, DabBlend::Normal, 1.0, false, &dabs, TipRef::Round { hardness: 0.8 }, Some(tex));
    let px = r.layer.read_rgba8(g, IRect::new(0, 0, 256, 128));
    assert_golden("textured_pencil", 256, 128, &px, 2);
}

#[test]
fn low_flow_white_reaches_full_color() {
    // Premultiplied fp16 blending stalls around 252/255 here; the stroke buffer must not.
    let mut r = setup(256);
    let dabs = vec![dab(100.0, 100.0, 60.0, 0.02); 2000];
    paint(&mut r, DabBlend::Normal, 1.0, false, &dabs, TipRef::Round { hardness: 0.0 }, None);
    let px = r.layer.read_rgba8(gpu(), IRect::new(100, 100, 101, 101));
    assert!(px.iter().all(|&c| c >= 254), "{px:?}");
}

#[test]
fn stroke_level_texture_keeps_grain_at_full_flow() {
    // Texture applied to the whole stroke (Photoshop "Texture Each Tip" off): heavy overlap at
    // full flow must still show the grain instead of filling in solid.
    let g = gpu();
    let grain = pesto_engine::test_support::noise_grain(256, 7);
    let atlas = TipAtlas::new(g, &[], &[("noise".into(), grain)]);
    let mut r = Run { renderer: StrokeRenderer::new(g, atlas), layer: TileGrid::new(wgpu::TextureFormat::Rgba8Unorm, UVec2::new(256, 128)) };
    let dabs: Vec<_> = (0..400).map(|i| DabParams { texture_depth: 0.8, ..dab(20.0 + i as f32 * 0.55, 64.0, 24.0, 1.0) }).collect();
    let tex = TextureRef { index: 0, scale: 0.25, brightness: 0.0, contrast: 0.5, mode: TextureMode::Subtract, each_tip: false, depth: 0.8 };
    paint(&mut r, DabBlend::Normal, 1.0, false, &dabs, TipRef::Round { hardness: 1.0 }, Some(tex));
    let row: Vec<u8> = (60..200).map(|x| alpha_at(&r, x, 64)).collect();
    let (lo, hi) = (*row.iter().min().unwrap(), *row.iter().max().unwrap());
    assert!(hi > 200 && lo < 150, "grain filled in: alpha {lo}..{hi}");
}
