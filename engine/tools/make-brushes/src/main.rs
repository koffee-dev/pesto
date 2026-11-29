//! Generates Pesto's starter brushes: procedural tip and grain images plus `.pbrush` archives.
//! Everything is computed from fixed seeds, so the output is reproducible and contains no
//! third-party artwork.
//!
//! Usage: make-brushes <output dir>   (default: engine/assets/brushes)

use pesto_engine::brush::*;
use rand_core::{RngCore, SeedableRng};
use rand_pcg::Pcg32;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

const SIZE: u32 = 256;

/// Tileable value noise with `cells` lattice cells per side.
struct Noise {
    cells: u32,
    lattice: Vec<f32>,
}

impl Noise {
    fn new(cells: u32, seed: u64) -> Self {
        let mut rng = Pcg32::seed_from_u64(seed);
        Self { cells, lattice: (0..cells * cells).map(|_| (rng.next_u32() >> 8) as f32 / (1u32 << 24) as f32).collect() }
    }

    /// `u`, `v` in 0..1 (wraps).
    fn at(&self, u: f32, v: f32) -> f32 {
        let n = self.cells as f32;
        let (x, y) = (u.rem_euclid(1.0) * n, v.rem_euclid(1.0) * n);
        let (x0, y0) = (x.floor() as u32 % self.cells, y.floor() as u32 % self.cells);
        let (x1, y1) = ((x0 + 1) % self.cells, (y0 + 1) % self.cells);
        let (fx, fy) = (x.fract(), y.fract());
        let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let g = |a: u32, b: u32| self.lattice[(b * self.cells + a) as usize];
        let top = g(x0, y0) + (g(x1, y0) - g(x0, y0)) * sx;
        let bottom = g(x0, y1) + (g(x1, y1) - g(x0, y1)) * sx;
        top + (bottom - top) * sy
    }
}

/// Fractal sum of tileable octaves, normalised to 0..1.
fn fbm(octaves: &[Noise], u: f32, v: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut total = 0.0;
    for o in octaves {
        sum += o.at(u, v) * amp;
        total += amp;
        amp *= 0.5;
    }
    sum / total
}

fn octaves(base: u32, count: u32, seed: u64) -> Vec<Noise> {
    (0..count).map(|i| Noise::new(base << i, seed + i as u64)).collect()
}

fn image(f: impl Fn(f32, f32) -> f32) -> Vec<u8> {
    let mut out = Vec::with_capacity((SIZE * SIZE) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (u, v) = ((x as f32 + 0.5) / SIZE as f32, (y as f32 + 0.5) / SIZE as f32);
            out.push((f(u, v).clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    out
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Centred coordinates in -1..1.
fn centred(u: f32, v: f32) -> (f32, f32) {
    (u * 2.0 - 1.0, v * 2.0 - 1.0)
}

fn images() -> BTreeMap<&'static str, Vec<u8>> {
    let mut m = BTreeMap::new();
    let fine = octaves(8, 5, 11);
    let coarse = octaves(4, 4, 23);
    m.insert("tips/pencil.png", image(|u, v| {
        let (x, y) = centred(u, v);
        let r = (x * x + y * y).sqrt();
        let n = fbm(&fine, u, v);
        let edge = 1.0 - smoothstep(0.7, 0.95, r + (n - 0.5) * 0.35);
        edge * (0.65 + 0.35 * smoothstep(0.3, 0.7, n))
    }));
    m.insert("tips/tilt_pencil.png", image(|u, v| {
        let (x, y) = centred(u, v);
        let r = (x * x + (y / 0.45) * (y / 0.45)).sqrt();
        let n = fbm(&fine, u * 1.7, v * 1.7);
        (1.0 - smoothstep(0.6, 1.0, r + (n - 0.5) * 0.3)) * (0.55 + 0.45 * n)
    }));
    m.insert("tips/chisel.png", image(|u, v| {
        let (x, y) = centred(u, v);
        // Rounded rectangle 0.9 x 0.36 with a soft 2 px edge.
        let (hx, hy, rad) = (0.9f32, 0.36f32, 0.12f32);
        let qx = (x.abs() - (hx - rad)).max(0.0);
        let qy = (y.abs() - (hy - rad)).max(0.0);
        let d = (qx * qx + qy * qy).sqrt() - rad;
        1.0 - smoothstep(-0.015, 0.015, d)
    }));
    m.insert("tips/charcoal.png", image(|u, v| {
        let (x, y) = centred(u, v);
        let r = (x * x + y * y).sqrt();
        let blobs = smoothstep(0.3, 0.6, fbm(&coarse, u * 2.0, v * 2.0));
        let speck = smoothstep(0.3, 0.6, fbm(&fine, u * 3.0, v * 3.0));
        (1.0 - smoothstep(0.7, 1.0, r)) * (0.5 + 0.5 * blobs * speck)
    }));
    m.insert("tips/chalk.png", image(|u, v| {
        let (x, y) = centred(u, v);
        let r = (x * x + y * y).sqrt();
        let n = fbm(&fine, u * 2.0, v * 2.0);
        (1.0 - smoothstep(0.55, 0.95, r + (n - 0.5) * 0.6)) * smoothstep(0.25, 0.55, n)
    }));
    m.insert("grains/paper.png", image(|u, v| {
        // Fine tooth plus faint fibres along x.
        let tooth = fbm(&fine, u * 4.0, v * 4.0);
        let fibres = fbm(&coarse, u * 1.0, v * 16.0);
        0.5 + (tooth - 0.5) * 1.6 + (fibres - 0.5) * 0.4
    }));
    m.insert("grains/coarse.png", image(|u, v| 0.5 + (fbm(&coarse, u * 3.0, v * 3.0) - 0.5) * 2.0));
    m
}

fn jitter(amount: f32, control: Control, minimum: f32) -> Jitter {
    Jitter { amount, control, minimum }
}

fn defaults(size_px: f32, flow: f32, smoothing: f32) -> StrokeDefaults {
    StrokeDefaults { size_px, flow, opacity: 1.0, smoothing }
}

fn texture(grain: &str, scale: f32, depth: f32, mode: TextureMode) -> Option<Texture> {
    Some(Texture { grain: grain.into(), scale, depth, mode, ..Default::default() })
}

fn presets() -> Vec<BrushPreset> {
    let round = |hardness: f32| TipShape::Round { hardness };
    let bitmap = |image: &str| TipShape::Bitmap { image: image.into() };
    let base = |id: &str, name: &str, category: &str| BrushPreset { id: id.into(), name: name.into(), category: category.into(), ..Default::default() };
    vec![
        BrushPreset { tip: round(0.95), spacing: 0.06, size_pressure_range: Some((0.15, 1.0)), defaults: defaults(12.0, 1.0, 30.0), ..base("pesto.basic.hard_round", "Hard Round", "Basic") },
        BrushPreset { tip: round(0.0), spacing: 0.05, flow_pressure_range: Some((0.05, 1.0)), defaults: defaults(60.0, 0.6, 20.0), ..base("pesto.basic.soft_round", "Soft Round", "Basic") },
        BrushPreset {
            tip: round(0.95),
            spacing: 0.06,
            size_pressure_range: Some((0.2, 1.0)),
            flow_pressure_range: Some((0.3, 1.0)),
            defaults: defaults(16.0, 1.0, 30.0),
            ..base("pesto.basic.hard_round_size_flow", "Hard Round Size & Flow", "Basic")
        },
        BrushPreset { tip: round(0.0), spacing: 0.04, flow_pressure_range: Some((0.0, 1.0)), defaults: defaults(140.0, 0.15, 10.0), ..base("pesto.basic.airbrush", "Airbrush", "Basic") },
        BrushPreset {
            tip: bitmap("tips/pencil.png"),
            spacing: 0.08,
            angle_jitter: jitter(1.0, Control::Off, 0.0),
            size_pressure_range: Some((0.6, 1.0)),
            flow_pressure_range: Some((0.25, 1.0)),
            texture: texture("grains/paper.png", 0.5, 0.4, TextureMode::Subtract),
            defaults: defaults(5.0, 1.0, 25.0),
            ..base("pesto.sketch.pencil", "Pencil", "Sketching")
        },
        BrushPreset {
            tip: bitmap("tips/tilt_pencil.png"),
            spacing: 0.12,
            roundness_jitter: jitter(0.0, Control::PenTilt, 0.3),
            angle_jitter: jitter(0.0, Control::PenTilt, 0.0),
            flow_pressure_range: Some((0.1, 1.0)),
            texture: texture("grains/paper.png", 0.5, 0.45, TextureMode::Subtract),
            defaults: defaults(14.0, 0.8, 25.0),
            ..base("pesto.sketch.tilt_pencil", "Shading Pencil", "Sketching")
        },
        BrushPreset { tip: round(1.0), spacing: 0.04, size_pressure_range: Some((0.05, 1.0)), defaults: defaults(6.0, 1.0, 55.0), ..base("pesto.ink.pen", "Ink Pen", "Ink") },
        BrushPreset {
            tip: round(1.0),
            spacing: 0.03,
            size_pressure_range: Some((0.0, 1.0)),
            size_jitter: jitter(0.0, Control::Velocity, 0.7),
            defaults: defaults(14.0, 1.0, 45.0),
            ..base("pesto.ink.brush_pen", "Brush Pen", "Ink")
        },
        BrushPreset {
            tip: bitmap("tips/chisel.png"),
            angle_deg: 40.0,
            spacing: 0.05,
            dab_blend: DabBlend::Multiply,
            defaults: StrokeDefaults { size_px: 24.0, flow: 0.35, opacity: 0.85, smoothing: 30.0 },
            ..base("pesto.marker.flat", "Flat Marker", "Marker")
        },
        BrushPreset {
            tip: bitmap("tips/charcoal.png"),
            spacing: 0.06,
            angle_jitter: jitter(1.0, Control::Off, 0.0),
            scatter: Some(Scatter { amount: 0.05, both_axes: true, count: 1, count_jitter: Jitter::default() }),
            size_pressure_range: Some((0.5, 1.0)),
            flow_pressure_range: Some((0.2, 1.0)),
            texture: texture("grains/coarse.png", 0.7, 0.5, TextureMode::Subtract),
            defaults: defaults(22.0, 0.85, 20.0),
            ..base("pesto.dry.charcoal", "Charcoal", "Dry Media")
        },
        BrushPreset {
            tip: bitmap("tips/chalk.png"),
            spacing: 0.1,
            angle_jitter: jitter(1.0, Control::Off, 0.0),
            flow_pressure_range: Some((0.2, 1.0)),
            texture: texture("grains/paper.png", 1.0, 0.6, TextureMode::Height),
            defaults: defaults(28.0, 0.9, 20.0),
            ..base("pesto.dry.chalk", "Soft Chalk", "Dry Media")
        },
        BrushPreset { tip: round(0.95), spacing: 0.06, defaults: defaults(30.0, 1.0, 20.0), ..base("pesto.eraser.hard", "Hard Eraser", "Erasers") },
        BrushPreset { tip: round(0.0), spacing: 0.05, flow_pressure_range: Some((0.1, 1.0)), defaults: defaults(80.0, 0.8, 20.0), ..base("pesto.eraser.soft", "Soft Eraser", "Erasers") },
    ]
}

fn png_gray(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, SIZE, SIZE);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut w| w.write_image_data(data)).expect("encode png");
    out
}

fn write_brush(dir: &Path, preset: &BrushPreset, imgs: &BTreeMap<&'static str, Vec<u8>>) -> std::io::Result<()> {
    let file = std::fs::File::create(dir.join(format!("{}.pbrush", preset.id)))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().last_modified_time(zip::DateTime::default());
    zip.start_file("brush.json", opts)?;
    zip.write_all(&serde_json::to_vec_pretty(preset)?)?;
    let mut used: Vec<&str> = Vec::new();
    if let TipShape::Bitmap { image } = &preset.tip {
        used.push(image);
    }
    if let Some(t) = &preset.texture {
        used.push(&t.grain);
    }
    for name in used {
        zip.start_file(name, opts)?;
        zip.write_all(&png_gray(&imgs[name]))?;
    }
    zip.finish()?;
    Ok(())
}

fn main() -> std::io::Result<()> {
    let out: PathBuf = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("assets/brushes"));
    std::fs::create_dir_all(&out)?;
    let imgs = images();
    for p in presets() {
        write_brush(&out, &p, &imgs)?;
    }
    let manifest: Vec<&str> = imgs.keys().copied().collect();
    std::fs::write(out.join("generated-manifest.json"), serde_json::to_vec_pretty(&manifest)?)?;
    println!("wrote {} brushes to {}", presets().len(), out.display());
    Ok(())
}
