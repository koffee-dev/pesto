//! Pesto drawing engine.

pub mod brush;
pub mod doc;
pub mod geom;
pub mod gpu;
pub mod input;
pub mod pressure;
pub mod record;
pub mod runtime;
pub mod stroke;
pub mod stroke_render;

/// Engine version, reported to the UI.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Helpers for tests and tools (headless GPU).
#[doc(hidden)]
pub mod test_support {
    use crate::gpu::GpuContext;
    use std::sync::{Arc, OnceLock};

    /// A shared headless GPU context (falls back to a software adapter).
    pub fn gpu_arc() -> Arc<GpuContext> {
        static GPU: OnceLock<Arc<GpuContext>> = OnceLock::new();
        GPU.get_or_init(|| Arc::new(pollster::block_on(GpuContext::headless()).expect("no GPU adapter, not even a fallback"))).clone()
    }

    pub fn gpu() -> &'static GpuContext {
        static GPU: OnceLock<Arc<GpuContext>> = OnceLock::new();
        GPU.get_or_init(gpu_arc)
    }

    /// Deterministic tileable value-noise grain (no external assets).
    pub fn noise_grain(size: u32, seed: u64) -> crate::stroke_render::GrayImage {
        use rand_core::{RngCore, SeedableRng};
        let mut rng = rand_pcg::Pcg32::seed_from_u64(seed);
        let cell = 8u32;
        let n = size / cell;
        let lattice: Vec<f32> = (0..n * n).map(|_| rng.next_u32() as f32 / u32::MAX as f32).collect();
        let at = |x: u32, y: u32| lattice[((y % n) * n + (x % n)) as usize];
        let mut data = Vec::with_capacity((size * size) as usize);
        for y in 0..size {
            for x in 0..size {
                let (gx, gy) = (x / cell, y / cell);
                let (fx, fy) = ((x % cell) as f32 / cell as f32, (y % cell) as f32 / cell as f32);
                let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
                let top = at(gx, gy) + (at(gx + 1, gy) - at(gx, gy)) * sx;
                let bottom = at(gx, gy + 1) + (at(gx + 1, gy + 1) - at(gx, gy + 1)) * sx;
                data.push(((top + (bottom - top) * sy) * 255.0) as u8);
            }
        }
        crate::stroke_render::GrayImage { size, data }
    }

    fn golden_path(name: &str, suffix: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden").join(format!("{name}{suffix}.png"))
    }

    fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) {
        let file = std::io::BufWriter::new(std::fs::File::create(path).expect("create png"));
        let mut enc = png::Encoder::new(file, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().and_then(|mut wr| wr.write_image_data(rgba)).expect("write png");
    }

    /// Compares `rgba` with `tests/golden/<name>.png` (per-channel tolerance). Set
    /// `PESTO_UPDATE_GOLDEN=1` to (re)write the golden. On mismatch writes `<name>.actual.png`.
    pub fn assert_golden(name: &str, w: u32, h: u32, rgba: &[u8], tolerance: u8) {
        let path = golden_path(name, "");
        if std::env::var_os("PESTO_UPDATE_GOLDEN").is_some() {
            write_png(&path, w, h, rgba);
            return;
        }
        let file = std::fs::File::open(&path).unwrap_or_else(|_| panic!("missing golden {path:?}; run with PESTO_UPDATE_GOLDEN=1"));
        let mut reader = png::Decoder::new(std::io::BufReader::new(file)).read_info().expect("read golden");
        let mut buf = vec![0; reader.output_buffer_size().expect("golden size")];
        reader.next_frame(&mut buf).expect("decode golden");
        let worst = buf.iter().zip(rgba).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(255);
        if buf.len() != rgba.len() || worst > tolerance {
            write_png(&golden_path(name, ".actual"), w, h, rgba);
            panic!("golden {name} differs (max channel diff {worst} > {tolerance}); see {name}.actual.png");
        }
    }
}
