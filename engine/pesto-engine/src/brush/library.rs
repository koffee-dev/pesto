//! Brush library: presets plus the tip and grain images they reference.

use super::model::{BrushPreset, StrokeDefaults, TipShape};
use crate::stroke_render::{GrayImage, ATLAS_SIZE};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const BUILTIN_ROUND: &str = "pesto.builtin.round";

pub struct Library {
    pub presets: Vec<BrushPreset>,
    pub tips: Vec<(String, GrayImage)>,
    pub grains: Vec<(String, GrayImage)>,
}

/// The fallback brush, always available: a pressure-sized hard round.
pub fn builtin_round() -> BrushPreset {
    BrushPreset {
        id: BUILTIN_ROUND.into(),
        name: "Round".into(),
        category: "Basic".into(),
        tip: TipShape::Round { hardness: 0.9 },
        spacing: 0.08,
        size_pressure_range: Some((0.15, 1.0)),
        ..Default::default()
    }
}

/// Fresco's built-in vector brushes, rounded out to the handful the 5.7 install lists. They are
/// stored as presets like pixel brushes, with a [`VectorStyle`](super::model::VectorStyle) that says
/// how the centre line is swept; a stroke on a vector layer renders through the dab pipeline from
/// that data, so it can be re-rendered at any resolution.
pub fn vector_brushes() -> Vec<BrushPreset> {
    let preset = |id: &str, name: &str, size: f32, style: super::model::VectorStyle| BrushPreset {
        id: id.into(),
        name: name.into(),
        category: "Vector".into(),
        tip: TipShape::Round { hardness: 1.0 },
        spacing: 0.04,
        defaults: StrokeDefaults { size_px: size, flow: 1.0, opacity: 1.0, smoothing: 40.0 },
        vector: Some(style),
        ..Default::default()
    };
    let style = super::model::VectorStyle::default;
    vec![
        preset("pesto.vector.round", "Round", 10.0, style()),
        preset("pesto.vector.taper", "Taper", 12.0, super::model::VectorStyle { begin_taper: 0.22, end_taper: 0.3, ..style() }),
        preset("pesto.vector.gpen", "G-pen", 8.0, super::model::VectorStyle { begin_taper: 0.08, end_taper: 0.18, min_width: 0.04, ..style() }),
        preset("pesto.vector.flat", "Flat", 14.0, super::model::VectorStyle { roundness: 0.18, angle_deg: 0.0, ..style() }),
        preset("pesto.vector.chisel", "Chisel", 16.0, super::model::VectorStyle { roundness: 0.12, angle_deg: 45.0, ..style() }),
    ]
}

impl Library {
    pub fn builtin() -> Self {
        let mut presets = vec![builtin_round()];
        presets.extend(vector_brushes());
        Self { presets, tips: Vec::new(), grains: Vec::new() }
    }

    /// Loads every `*.pbrush` archive in `dir` (sorted by file name). Archives that fail to load are
    /// skipped; the built-in round brush is always included.
    pub fn load_dir(dir: &Path) -> Self {
        let mut lib = Self::builtin();
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "pbrush" || x == "abr")).collect())
            .unwrap_or_default();
        files.sort();
        for f in files {
            // A damaged archive must not take the rest of the library down with it.
            if f.extension().is_some_and(|x| x == "abr") {
                let _ = lib.load_abr(&f);
            } else {
                let _ = lib.load_archive(&f);
            }
        }
        lib
    }

    /// Loads one `.pbrush` archive, replacing a preset with the same id.
    pub fn load_archive(&mut self, path: &Path) -> Result<(), String> {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let mut json = Vec::new();
        zip.by_name("brush.json").map_err(|e| e.to_string())?.read_to_end(&mut json).map_err(|e| e.to_string())?;
        let preset: BrushPreset = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
        if let TipShape::Bitmap { image } = &preset.tip {
            if !self.tips.iter().any(|(n, _)| n == image) {
                let img = read_gray(&mut zip, image)?;
                self.tips.push((image.clone(), img));
            }
        }
        if let Some(t) = &preset.texture {
            if !self.grains.iter().any(|(n, _)| n == &t.grain) {
                let img = read_gray(&mut zip, &t.grain)?;
                self.grains.push((t.grain.clone(), img));
            }
        }
        self.presets.retain(|p| p.id != preset.id);
        self.presets.push(preset);
        Ok(())
    }

    /// Loads a Photoshop `.abr` file: presets `abr.<file stem>.<n>` in category `<file stem>`.
    /// Returns the ids added.
    pub fn load_abr(&mut self, path: &Path) -> Result<Vec<String>, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let brushes = super::abr::parse_abr(&bytes).map_err(|e| e.to_string())?;
        let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Imported".into());
        let slug: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
        let mut ids = Vec::new();
        for (n, b) in brushes.into_iter().enumerate() {
            let id = format!("abr.{slug}.{n}");
            let mut preset = b.preset;
            preset.id = id.clone();
            preset.category = stem.clone();
            if let Some(img) = b.tip {
                let name = format!("{id}.png");
                self.tips.retain(|(t, _)| *t != name);
                self.tips.push((name.clone(), img));
                preset.tip = TipShape::Bitmap { image: name };
            } else if matches!(preset.tip, TipShape::Bitmap { .. }) {
                preset.tip = TipShape::Round { hardness: 1.0 };
            }
            self.presets.retain(|p| p.id != id);
            self.presets.push(preset);
            ids.push(id);
        }
        Ok(ids)
    }

    /// Adds `preset`, replacing any preset with the same id.
    pub fn upsert(&mut self, preset: BrushPreset) {
        match self.presets.iter_mut().find(|p| p.id == preset.id) {
            Some(p) => *p = preset,
            None => self.presets.push(preset),
        }
    }

    /// Writes the preset with `id` and the images it references as `<dir>/<id>.pbrush`.
    pub fn save(&self, id: &str, dir: &Path) -> Result<PathBuf, String> {
        let preset = self.presets.iter().find(|p| p.id == id).ok_or_else(|| format!("no brush {id}"))?;
        let path = dir.join(format!("{id}.pbrush"));
        let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        let err = |e: zip::result::ZipError| e.to_string();
        zip.start_file("brush.json", opts).map_err(err)?;
        zip.write_all(&serde_json::to_vec_pretty(preset).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let mut images: Vec<(&str, &GrayImage)> = Vec::new();
        if let TipShape::Bitmap { image } = &preset.tip {
            if let Some((n, img)) = self.tips.iter().find(|(n, _)| n == image) {
                images.push((n, img));
            }
        }
        if let Some(t) = &preset.texture {
            if let Some((n, img)) = self.grains.iter().find(|(n, _)| n == &t.grain) {
                images.push((n, img));
            }
        }
        for (name, img) in images {
            let mut png_bytes = Vec::new();
            image::GrayImage::from_raw(img.size, img.size, img.data.clone())
                .ok_or("bad image size")?
                .write_to(&mut std::io::Cursor::new(&mut png_bytes), image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            zip.start_file(name, opts).map_err(err)?;
            zip.write_all(&png_bytes).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(err)?;
        Ok(path)
    }

    /// The preset with `id`, or the built-in round brush.
    pub fn get(&self, id: &str) -> BrushPreset {
        self.presets.iter().find(|p| p.id == id).cloned().unwrap_or_else(builtin_round)
    }
}

/// Reads a square grayscale (or RGB/RGBA: first channel) PNG of `ATLAS_SIZE` px from the archive.
fn read_gray(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<GrayImage, String> {
    let mut data = Vec::new();
    zip.by_name(name).map_err(|e| format!("{name}: {e}"))?.read_to_end(&mut data).map_err(|e| e.to_string())?;
    let img = image::load_from_memory(&data).map_err(|e| format!("{name}: {e}"))?.to_luma8();
    if img.width() != ATLAS_SIZE || img.height() != ATLAS_SIZE {
        return Err(format!("{name}: must be {ATLAS_SIZE}x{ATLAS_SIZE}"));
    }
    Ok(GrayImage { size: ATLAS_SIZE, data: img.into_raw() })
}
