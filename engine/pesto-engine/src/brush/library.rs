//! Brush library: presets plus the tip and grain images they reference.

use super::model::{BrushPreset, TipShape};
use crate::stroke_render::{GrayImage, ATLAS_SIZE};
use std::io::Read;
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

impl Library {
    pub fn builtin() -> Self {
        Self { presets: vec![builtin_round()], tips: Vec::new(), grains: Vec::new() }
    }

    /// Loads every `*.pbrush` archive in `dir` (sorted by file name). Archives that fail to load are
    /// skipped; the built-in round brush is always included.
    pub fn load_dir(dir: &Path) -> Self {
        let mut lib = Self::builtin();
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "pbrush")).collect())
            .unwrap_or_default();
        files.sort();
        for f in files {
            // A damaged archive must not take the rest of the library down with it.
            let _ = lib.load_archive(&f);
        }
        lib
    }

    fn load_archive(&mut self, path: &Path) -> Result<(), String> {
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
