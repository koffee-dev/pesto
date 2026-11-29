use pesto_engine::doc::BlendMode;
use glam::{UVec2, Vec2};
use pesto_engine::brush::{DabBlend, DabParams};
use pesto_engine::geom::{IRect, ViewTransform};
use pesto_engine::gpu::composite::{Compositor, LayerView};
use pesto_engine::gpu::readback::read_texture_rgba8;
use pesto_engine::gpu::view::{Background, ViewRenderer};
use pesto_engine::gpu::TileGrid;
use pesto_engine::stroke_render::{StrokeRenderer, TipAtlas, TipRef, LAYER_FORMAT};
use pesto_engine::test_support::{assert_golden, gpu};

const W: u32 = 512;

fn filled(color: [u8; 4], rect: IRect) -> TileGrid {
    let mut t = TileGrid::new(LAYER_FORMAT, UVec2::splat(W));
    let n = (rect.width() * rect.height()) as usize;
    t.write_rgba8(gpu(), rect, &color.repeat(n));
    t
}

fn pixel(c: &Compositor, x: i32, y: i32) -> [u8; 4] {
    let v = read_texture_rgba8(gpu(), c.texture(), IRect::new(x, y, x + 1, y + 1));
    [v[0], v[1], v[2], v[3]]
}

fn near(a: [u8; 4], b: [u8; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1)
}

#[test]
fn three_layers_composite_normal_over() {
    let g = gpu();
    let full = IRect::new(0, 0, W as i32, W as i32);
    let red = filled([255, 0, 0, 255], full);
    // 50% premultiplied green.
    let green = filled([0, 128, 0, 128], full);
    let blue = filled([0, 0, 255, 255], IRect::new(0, 0, 10, 10));
    let layers = [
        LayerView { id: pesto_engine::doc::LayerId(1), tiles: &red, visible: true, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None },
        LayerView { id: pesto_engine::doc::LayerId(1), tiles: &green, visible: true, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None },
        LayerView { id: pesto_engine::doc::LayerId(1), tiles: &blue, visible: true, opacity: 0.5, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None },
    ];
    let mut c = Compositor::new(g, UVec2::splat(W));
    c.set_active_index(1);
    c.render(g, &layers, &[], false);
    assert!(near(pixel(&c, 100, 100), [127, 128, 0, 255]), "{:?}", pixel(&c, 100, 100));
    assert!(near(pixel(&c, 5, 5), [64, 64, 128, 255]), "{:?}", pixel(&c, 5, 5));
}

#[test]
fn hidden_layer_ignored() {
    let g = gpu();
    let full = IRect::new(0, 0, W as i32, W as i32);
    let red = filled([255, 0, 0, 255], full);
    let blue = filled([0, 0, 255, 255], full);
    let layers = [LayerView { id: pesto_engine::doc::LayerId(1), tiles: &red, visible: true, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }, LayerView { id: pesto_engine::doc::LayerId(1), tiles: &blue, visible: false, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }];
    let mut c = Compositor::new(g, UVec2::splat(W));
    c.set_active_index(0);
    c.render(g, &layers, &[], false);
    assert_eq!(pixel(&c, 300, 300), [255, 0, 0, 255]);
}

fn dab(x: f32, y: f32) -> DabParams {
    DabParams { pos: Vec2::new(x, y), diameter: 40.0, angle: 0.0, roundness: 1.0, flow: 0.3, opacity_scale: 1.0, color: [0.0, 0.5, 1.0, 1.0], texture_depth: 0.0 }
}

#[test]
fn live_stroke_matches_merged_result() {
    let g = gpu();
    let full = IRect::new(0, 0, W as i32, W as i32);
    let base = filled([200, 200, 200, 255], full);
    let mut active = filled([255, 0, 0, 255], IRect::new(0, 0, 300, 300));
    let mut sr = StrokeRenderer::new(g, TipAtlas::empty(g));
    sr.begin(g, UVec2::splat(W), DabBlend::Normal, 0.7, false);
    let dabs: Vec<_> = (0..60).map(|i| dab(200.0 + i as f32 * 3.0, 260.0)).collect();
    sr.add_dabs(g, &dabs, TipRef::Round { hardness: 0.5 }, None);

    let mut live = Compositor::new(g, UVec2::splat(W));
    live.set_active_index(1);
    {
        let layers = [LayerView { id: pesto_engine::doc::LayerId(1), tiles: &base, visible: true, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }, LayerView { id: pesto_engine::doc::LayerId(1), tiles: &active, visible: true, opacity: 0.9, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }];
        live.render(g, &layers, &[&sr], false);
    }
    let live_px = read_texture_rgba8(g, live.texture(), full);

    sr.merge_into(g, &mut active);
    let mut merged = Compositor::new(g, UVec2::splat(W));
    merged.set_active_index(1);
    let layers = [LayerView { id: pesto_engine::doc::LayerId(1), tiles: &base, visible: true, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }, LayerView { id: pesto_engine::doc::LayerId(1), tiles: &active, visible: true, opacity: 0.9, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }];
    merged.render(g, &layers, &[], false);
    let merged_px = read_texture_rgba8(g, merged.texture(), full);
    let worst = live_px.iter().zip(&merged_px).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(worst <= 1, "live vs merged differ by {worst}");
}

#[test]
fn only_dirty_tiles_recomputed() {
    let g = gpu();
    let full = IRect::new(0, 0, W as i32, W as i32);
    let red = filled([255, 0, 0, 255], full);
    let layers = [LayerView { id: pesto_engine::doc::LayerId(1), tiles: &red, visible: true, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }];
    let mut c = Compositor::new(g, UVec2::splat(W));
    c.set_active_index(0);
    c.render(g, &layers, &[], false);
    assert_eq!(c.tiles_rendered_last(), 4);
    c.invalidate([pesto_engine::gpu::TileKey { x: 1, y: 0 }]);
    c.render(g, &layers, &[], false);
    assert_eq!(c.tiles_rendered_last(), 1);
    c.render(g, &layers, &[], false);
    assert_eq!(c.tiles_rendered_last(), 0);
}

#[test]
fn view_draw_rotated_matches_golden() {
    let g = gpu();
    let red = filled([255, 0, 0, 255], IRect::new(0, 0, 256, 256));
    let blue = filled([0, 0, 200, 200], IRect::new(200, 200, 450, 300));
    let layers = [LayerView { id: pesto_engine::doc::LayerId(1), tiles: &red, visible: true, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }, LayerView { id: pesto_engine::doc::LayerId(1), tiles: &blue, visible: true, opacity: 1.0, blend: BlendMode::Normal, mask: None, clipped: false, group: false, parent: None }];
    let mut c = Compositor::new(g, UVec2::splat(W));
    c.set_active_index(1);
    c.render(g, &layers, &[], false);
    let viewport = UVec2::new(400, 300);
    let mut view = ViewTransform::fit(Vec2::splat(W as f32), viewport.as_vec2());
    view.zoom_about(viewport.as_vec2() * 0.5, 0.8);
    view.rotate_about(viewport.as_vec2() * 0.5, 30f32.to_radians());
    let target = g.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: viewport.x, height: viewport.y, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut vr = ViewRenderer::new(g, wgpu::TextureFormat::Rgba8Unorm);
    vr.draw(g, &target.create_view(&Default::default()), viewport, &c, &view, Background::Checker, [0.2, 0.2, 0.22, 1.0]);
    let px = read_texture_rgba8(g, &target, IRect::new(0, 0, viewport.x as i32, viewport.y as i32));
    assert_golden("view_rotated", viewport.x, viewport.y, &px, 2);
}
