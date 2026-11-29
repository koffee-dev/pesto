//! Layer compositing: blend modes (and, in later tasks, masks, clipping and groups).

use glam::{IVec2, UVec2, Vec2};
use pesto_engine::brush::{DabBlend, DabParams};
use pesto_engine::doc::file;
use pesto_engine::doc::{BlendMode, Document, LayerId};
use pesto_engine::geom::IRect;
use pesto_engine::gpu::blend::blend_reference;
use pesto_engine::gpu::composite::Compositor;
use pesto_engine::gpu::readback::read_texture_rgba8;
use pesto_engine::stroke_render::{StrokeRenderer, TipAtlas, TipRef};
use pesto_engine::test_support::gpu;

const SIZE: u32 = 64;

/// Straight sRGB colour -> premultiplied RGBA8 bytes, repeated over the canvas.
fn solid(c: [f32; 4]) -> Vec<u8> {
    let px = [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]].map(|v| (v * 255.0).round() as u8);
    px.iter().copied().cycle().take((SIZE * SIZE * 4) as usize).collect()
}

fn premul(c: [f32; 4]) -> [f32; 4] {
    // Quantised like the stored tiles.
    [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]].map(|v| (v * 255.0).round() / 255.0)
}

fn fill(doc: &mut Document, id: LayerId, c: [f32; 4]) {
    let grid = doc.layer_mut(id).unwrap().pixels.as_mut().unwrap();
    grid.write_rgba8(gpu(), IRect { min: IVec2::ZERO, max: IVec2::splat(SIZE as i32) }, &solid(c));
}

/// Two-layer document: bottom solid, top solid with `mode` at `opacity`.
fn two_layers(mode: BlendMode, bottom: [f32; 4], top: [f32; 4], opacity: f32) -> Document {
    let mut doc = Document::new(UVec2::splat(SIZE), 72.0);
    let b = doc.active;
    fill(&mut doc, b, bottom);
    let t = doc.add_layer(b).unwrap();
    fill(&mut doc, t, top);
    let mut p = doc.layer(t).unwrap().props.clone();
    p.blend = mode;
    p.opacity = opacity;
    doc.set_props(t, p).unwrap();
    doc
}

fn over_paper(c: [f32; 4], paper: [f32; 4]) -> [f32; 3] {
    let r = blend_reference(BlendMode::Normal, paper, c, 1.0);
    [r[0], r[1], r[2]]
}

#[test]
fn every_blend_mode_matches_reference() {
    let bottom = [0.2, 0.5, 0.8, 1.0];
    let top = [0.9, 0.3, 0.1, 0.6];
    for mode in BlendMode::ALL {
        let doc = two_layers(mode, bottom, top, 0.75);
        let px = file::flatten(&doc, gpu());
        let got = &px[((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize..][..3];
        let expect = over_paper(blend_reference(mode, premul(bottom), premul(top), 0.75), doc.background);
        for c in 0..3 {
            let e = (expect[c] * 255.0).round() as i32;
            assert!((got[c] as i32 - e).abs() <= 2, "{mode:?} channel {c}: got {} expected {e}", got[c]);
        }
    }
}

#[test]
fn blend_modes_over_transparent_pixels_keep_the_top_layer() {
    // Fresco/Photoshop: a blend-mode layer over nothing shows its own colour.
    for mode in BlendMode::ALL {
        let doc = two_layers(mode, [0.0, 0.0, 0.0, 0.0], [0.9, 0.3, 0.1, 1.0], 1.0);
        let px = file::flatten(&doc, gpu());
        let got = &px[((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize..][..3];
        assert!((got[0] as i32 - 230).abs() <= 2 && (got[1] as i32 - 77).abs() <= 2, "{mode:?}: {got:?}");
    }
}

#[test]
fn old_format_document_opens_unchanged() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let doc = file::load(gpu(), &dir.join("pre-phase1.pesto")).expect("pre-phase1 document opens");
    let px = file::flatten(&doc, gpu());
    let expect = image::open(dir.join("pre-phase1.png")).unwrap().to_rgba8();
    let worst = px.iter().zip(expect.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
    assert!(worst <= 1, "max channel difference {worst}");
    assert!(doc.layers.iter().all(|l| l.props.blend == BlendMode::Normal));
}

#[test]
fn live_stroke_under_multiply_layer_blends_and_touches_only_stroke_tiles() {
    let size = UVec2::splat(1024);
    let mut doc = Document::new(size, 72.0);
    let active = doc.active;
    let top = doc.add_layer(active).unwrap();
    let red: Vec<u8> = [255u8, 0, 0, 255].iter().copied().cycle().take((1024 * 1024 * 4) as usize).collect();
    doc.layer_mut(top).unwrap().pixels.as_mut().unwrap().write_rgba8(gpu(), IRect { min: IVec2::ZERO, max: IVec2::splat(1024) }, &red);
    let mut p = doc.layer(top).unwrap().props.clone();
    p.blend = BlendMode::Multiply;
    doc.set_props(top, p).unwrap();

    let mut comp = Compositor::new(gpu(), size);
    comp.set_active_index(0);
    let mut stroke = StrokeRenderer::new(gpu(), TipAtlas::empty(gpu()));
    stroke.begin(gpu(), size, DabBlend::Normal, 1.0, false);
    let dab = DabParams { pos: Vec2::new(100.0, 100.0), diameter: 30.0, angle: 0.0, roundness: 1.0, flow: 1.0, opacity_scale: 1.0, color: [0.5, 0.5, 1.0, 1.0], texture_depth: 0.0 };
    stroke.add_dabs(gpu(), &[dab], TipRef::Round { hardness: 1.0 }, None);
    let views = doc.layer_views();
    comp.render(gpu(), &views, &[&stroke], false);
    comp.render(gpu(), &views, &[&stroke], false);
    assert!(comp.tiles_rendered_last() <= 2, "recomposited {} tiles", comp.tiles_rendered_last());
    let px = read_texture_rgba8(gpu(), comp.texture(), IRect { min: IVec2::splat(100), max: IVec2::splat(101) });
    // Multiply of (0.5, 0.5, 1.0) by red = (0.5, 0, 0).
    assert!((px[0] as i32 - 128).abs() <= 3 && px[1] <= 3 && px[2] <= 3 && px[3] == 255, "{px:?}");
}

/// Bottom: left half solid blue (base candidate); top: full red, clipped.
fn clip_doc(clip_mode: BlendMode) -> Document {
    let mut doc = Document::new(UVec2::splat(SIZE), 72.0);
    let base = doc.active;
    let half: Vec<u8> = (0..SIZE * SIZE)
        .flat_map(|i| if (i % SIZE) < SIZE / 2 { [0u8, 0, 255, 255] } else { [0u8, 0, 0, 0] })
        .collect();
    doc.layer_mut(base).unwrap().pixels.as_mut().unwrap().write_rgba8(gpu(), IRect { min: IVec2::ZERO, max: IVec2::splat(SIZE as i32) }, &half);
    let top = doc.add_layer(base).unwrap();
    fill(&mut doc, top, [1.0, 0.0, 0.0, 1.0]);
    let mut p = doc.layer(top).unwrap().props.clone();
    p.clipped = true;
    p.blend = clip_mode;
    doc.set_props(top, p).unwrap();
    doc
}

fn px_at(px: &[u8], x: u32, y: u32) -> [u8; 3] {
    let i = ((y * SIZE + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

#[test]
fn clipped_layer_shows_only_inside_base_alpha() {
    let px = file::flatten(&clip_doc(BlendMode::Normal), gpu());
    assert_eq!(px_at(&px, 10, 30), [255, 0, 0], "inside the base: clipped red");
    assert_eq!(px_at(&px, 50, 30), [255, 255, 255], "outside the base: paper");
}

#[test]
fn clipped_layer_uses_its_own_blend_mode_inside_base() {
    let px = file::flatten(&clip_doc(BlendMode::Multiply), gpu());
    assert_eq!(px_at(&px, 10, 30), [0, 0, 0], "red multiplied onto blue");
    assert_eq!(px_at(&px, 50, 30), [255, 255, 255]);
}

#[test]
fn clip_follows_layer_below_after_edits() {
    // Delete the base: the clipped layer is now the bottom layer and draws normally.
    let mut doc = clip_doc(BlendMode::Normal);
    let base = doc.layers[0].id;
    doc.delete_layer(base).unwrap();
    let px = file::flatten(&doc, gpu());
    assert_eq!(px_at(&px, 50, 30), [255, 0, 0], "no base: unclipped");

    // A new layer below becomes the base.
    let mut doc = clip_doc(BlendMode::Normal);
    let top = doc.layers[1].id;
    let base = doc.layers[0].id;
    doc.delete_layer(base).unwrap();
    let nb = doc.add_layer(top).unwrap();
    doc.move_layer(nb, 0).unwrap();
    let right: Vec<u8> = (0..SIZE * SIZE)
        .flat_map(|i| if (i % SIZE) >= SIZE / 2 { [0u8, 255, 0, 255] } else { [0u8, 0, 0, 0] })
        .collect();
    doc.layer_mut(nb).unwrap().pixels.as_mut().unwrap().write_rgba8(gpu(), IRect { min: IVec2::ZERO, max: IVec2::splat(SIZE as i32) }, &right);
    let px = file::flatten(&doc, gpu());
    assert_eq!(px_at(&px, 10, 30), [255, 255, 255], "outside the new base");
    assert_eq!(px_at(&px, 50, 30), [255, 0, 0], "inside the new base");

    // Hiding the base hides its clipped layers.
    let mut doc = clip_doc(BlendMode::Normal);
    let base = doc.layers[0].id;
    let mut p = doc.layer(base).unwrap().props.clone();
    p.visible = false;
    doc.set_props(base, p).unwrap();
    let px = file::flatten(&doc, gpu());
    assert_eq!(px_at(&px, 10, 30), [255, 255, 255]);
}

#[test]
fn base_opacity_applies_to_the_clipping_group() {
    let mut doc = clip_doc(BlendMode::Normal);
    let base = doc.layers[0].id;
    let mut p = doc.layer(base).unwrap().props.clone();
    p.opacity = 0.5;
    doc.set_props(base, p).unwrap();
    let px = file::flatten(&doc, gpu());
    let c = px_at(&px, 10, 30);
    assert!((c[0] as i32 - 255).abs() <= 2 && (c[1] as i32 - 128).abs() <= 2 && (c[2] as i32 - 128).abs() <= 2, "{c:?}");
}
