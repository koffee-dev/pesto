use glam::{UVec2, Vec2};
use pesto_engine::brush::{DabBlend, DabParams};
use pesto_engine::doc::file::{commit_temp, export_png, import_image, load, save, save_to_temp, FileError};
use pesto_engine::doc::Document;
use pesto_engine::geom::IRect;
use pesto_engine::stroke_render::{StrokeRenderer, TipAtlas, TipRef};
use pesto_engine::test_support::gpu;

/// Two layers with a stroke each; the top one is named "Inks" at 60% opacity.
pub fn painted_doc() -> Document {
    let g = gpu();
    let mut d = Document::new(UVec2::new(700, 500), 144.0);
    let top = d.add_layer(d.active).unwrap();
    let mut p = d.layer(top).unwrap().props.clone();
    p.opacity = 0.6;
    p.name = "Inks".into();
    d.set_props(top, p).unwrap();
    let mut sr = StrokeRenderer::new(g, TipAtlas::empty(g));
    for (layer, y, color) in [(d.layers[0].id, 120.0, [0.9, 0.2, 0.1, 1.0]), (top, 300.0, [0.1, 0.3, 0.9, 1.0])] {
        sr.begin(g, d.size, DabBlend::Normal, 1.0, false);
        let dabs: Vec<_> = (0..60)
            .map(|i| DabParams {
                pos: Vec2::new(30.0 + i as f32 * 10.0, y),
                diameter: 50.0,
                angle: 0.0,
                roundness: 1.0,
                flow: 0.8,
                opacity_scale: 1.0,
                color,
                texture_depth: 0.0,
            })
            .collect();
        sr.add_dabs(g, &dabs, TipRef::Round { hardness: 0.6 }, None);
        sr.merge_into(g, d.layer_mut(layer).unwrap().pixels.as_mut().unwrap());
    }
    d
}

fn pixels(d: &Document, i: usize) -> Vec<u8> {
    d.layers[i].pixels.as_ref().unwrap().read_rgba8(gpu(), IRect::new(0, 0, d.size.x as i32, d.size.y as i32))
}

#[test]
fn save_load_roundtrip_pixels_and_props() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("art.pesto");
    let d = painted_doc();
    save(&d, gpu(), &path).unwrap();
    let back = load(gpu(), &path).unwrap();
    assert_eq!(back.size, d.size);
    assert_eq!(back.dpi, d.dpi);
    assert_eq!(back.ids(), d.ids());
    assert_eq!(back.active, d.active);
    for i in 0..2 {
        assert_eq!(back.layers[i].props, d.layers[i].props);
        assert_eq!(pixels(&back, i), pixels(&d, i));
    }
    assert_eq!(back.next_name(), d.next_name());
}

#[test]
fn save_is_atomic() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("art.pesto");
    let d = painted_doc();
    save(&d, gpu(), &path).unwrap();
    let original = std::fs::read(&path).unwrap();
    let mut changed = painted_doc();
    let id = changed.active;
    changed.delete_layer(id).unwrap();
    let tmp = save_to_temp(&changed, gpu(), &path).unwrap();
    // A crash here (before commit) must leave the original intact.
    assert_eq!(std::fs::read(&path).unwrap(), original);
    commit_temp(&tmp, &path).unwrap();
    assert_eq!(load(gpu(), &path).unwrap().layers.len(), 1);
}

#[test]
fn unknown_newer_version_is_rejected_with_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("future.pesto");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    zip.start_file("document.json", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut zip, br#"{"format":"pesto","version":99}"#).unwrap();
    zip.finish().unwrap();
    assert!(matches!(load(gpu(), &path), Err(FileError::UnsupportedVersion(99))));
}

#[test]
fn export_png_matches_composite() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.png");
    let d = painted_doc();
    export_png(&d, gpu(), &path).unwrap();
    let img = image::open(&path).unwrap().to_rgba8();
    assert_eq!(img.dimensions(), (700, 500));
    // Paper (white) where nothing is painted, opaque everywhere.
    assert_eq!(img.get_pixel(5, 5).0, [255, 255, 255, 255]);
    let red = img.get_pixel(300, 120).0;
    assert!(red[0] > 200 && red[1] < 100 && red[3] == 255, "{red:?}");
    // 60% blue layer over white: red channel well below 255.
    let blue = img.get_pixel(300, 300).0;
    assert!(blue[2] > 200 && blue[0] < 150, "{blue:?}");
}

#[test]
fn import_png_and_jpg_creates_fitted_layer() {
    let mut d = Document::new(UVec2::new(400, 300), 72.0);
    for format in [image::ImageFormat::Png, image::ImageFormat::Jpeg] {
        let src = image::RgbImage::from_pixel(800, 300, image::Rgb([10, 200, 30]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(src).write_to(&mut bytes, format).unwrap();
        let before = d.layers.len();
        let id = import_image(&mut d, gpu(), bytes.get_ref()).unwrap();
        assert_eq!(d.layers.len(), before + 1);
        let grid = d.layer(id).unwrap().pixels.as_ref().unwrap();
        let px = grid.read_rgba8(gpu(), IRect::new(0, 0, 400, 300));
        // 800x300 fitted into 400x300 is 400x150, centred: rows 75..225 filled.
        let at = |x: usize, y: usize| px[(y * 400 + x) * 4..(y * 400 + x) * 4 + 4].to_vec();
        assert_eq!(at(200, 50)[3], 0, "{format:?} top margin");
        assert!(at(200, 150)[1] > 180 && at(200, 150)[3] == 255, "{format:?} centre {:?}", at(200, 150));
    }
}
