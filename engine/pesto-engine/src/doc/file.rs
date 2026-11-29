//! `.pesto` documents (zip: `document.json`, `layers/<id>/<x>_<y>.png`, `thumbnail.png`),
//! flattened PNG export, and image import.
//!
//! Layer tiles are stored as RGBA PNGs of the in-memory pixels (premultiplied, sRGB-encoded);
//! `document.json` says so with `"premultiplied": true`.

use super::document::{DocStructure, Document, Layer, LayerId, LayerKind};
use crate::geom::IRect;
use crate::gpu::composite::Compositor;
use crate::gpu::readback::read_texture_rgba8;
use crate::gpu::{GpuContext, TileGrid, TileKey, TILE};
use crate::stroke_render::LAYER_FORMAT;
use glam::{IVec2, UVec2};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const FORMAT: &str = "pesto";
pub const VERSION: u32 = 1;
pub const THUMBNAIL_MAX: u32 = 256;

#[derive(Debug, Error)]
pub enum FileError {
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("archive: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("document.json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("image: {0}")]
    Image(String),
    #[error("not a Pesto document")]
    NotPesto,
    #[error("made by a newer Pesto (format version {0})")]
    UnsupportedVersion(u32),
    #[error("{0}")]
    Doc(#[from] super::document::DocError),
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u32,
}

#[derive(Serialize, Deserialize)]
struct LayerTiles {
    id: LayerId,
    tiles: Vec<[i32; 2]>,
    /// Mask tiles (`layers/<id>/mask/<x>_<y>.png`); absent when the layer has no mask.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mask: Option<Vec<[i32; 2]>>,
}

#[derive(Serialize, Deserialize)]
struct DocumentJson {
    format: String,
    version: u32,
    premultiplied: bool,
    structure: DocStructure,
    tiles: Vec<LayerTiles>,
}

/// PNG-encodes one tile's raw RGBA bytes (fast compression: this runs on every save and journal write).
pub fn encode_tile_png(bytes: &[u8]) -> Vec<u8> {
    encode_png(TILE, TILE, bytes, png::Compression::Fast)
}

pub fn decode_tile_png(data: &[u8]) -> Result<Vec<u8>, FileError> {
    let (w, h, bytes) = decode_png(data)?;
    if w != TILE || h != TILE {
        return Err(FileError::Image(format!("tile is {w}x{h}")));
    }
    Ok(bytes)
}

fn encode_png(w: u32, h: u32, rgba: &[u8], compression: png::Compression) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(compression);
    enc.write_header().and_then(|mut wr| wr.write_image_data(rgba)).expect("png encode into memory");
    out
}

fn decode_png(data: &[u8]) -> Result<(u32, u32, Vec<u8>), FileError> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(data)).read_info().map_err(|e| FileError::Image(e.to_string()))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or_else(|| FileError::Image("png too large".into()))?];
    let info = reader.next_frame(&mut buf).map_err(|e| FileError::Image(e.to_string()))?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err(FileError::Image("tile png is not RGBA8".into()));
    }
    buf.truncate(info.buffer_size());
    Ok((info.width, info.height, buf))
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut p = path.as_os_str().to_owned();
    p.push(".tmp");
    PathBuf::from(p)
}

/// Writes the whole document to `<path>.tmp` (fsynced) and returns that path.
pub fn save_to_temp(doc: &Document, gpu: &GpuContext, path: &Path) -> Result<PathBuf, FileError> {
    let tmp = tmp_path(path);
    let file = fs::File::create(&tmp)?;
    let mut zip = zip::ZipWriter::new(file);
    // Tile PNGs are already compressed; store them.
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let deflated = zip::write::SimpleFileOptions::default();
    let mut tiles = Vec::new();
    for layer in &doc.layers {
        let Some(grid) = &layer.pixels else { continue };
        let mut keys: Vec<TileKey> = grid.keys().copied().collect();
        keys.sort();
        let data = grid.read_tiles(gpu, &keys);
        for (k, bytes) in keys.iter().zip(&data) {
            let bytes = bytes.as_ref().expect("listed tile exists");
            zip.start_file(format!("layers/{}/{}_{}.png", layer.id.0, k.x, k.y), stored)?;
            zip.write_all(&encode_tile_png(bytes))?;
        }
        let mask = match &layer.mask {
            Some(m) => {
                let mut mk: Vec<TileKey> = m.keys().copied().collect();
                mk.sort();
                for (k, bytes) in mk.iter().zip(m.read_tiles(gpu, &mk)) {
                    zip.start_file(format!("layers/{}/mask/{}_{}.png", layer.id.0, k.x, k.y), stored)?;
                    zip.write_all(&encode_tile_png(&bytes.expect("listed tile exists")))?;
                }
                Some(mk.iter().map(|k| [k.x, k.y]).collect())
            }
            None => None,
        };
        tiles.push(LayerTiles { id: layer.id, tiles: keys.iter().map(|k| [k.x, k.y]).collect(), mask });
        if let Some(strokes) = &layer.vector {
            // Vector strokes are the editable data; the tile PNGs above are their raster cache.
            zip.start_file(format!("layers/{}/vector.json", layer.id.0), deflated)?;
            zip.write_all(&serde_json::to_vec(strokes)?)?;
        }
    }
    let json = DocumentJson { format: FORMAT.into(), version: VERSION, premultiplied: true, structure: doc.structure(), tiles };
    zip.start_file("document.json", deflated)?;
    zip.write_all(&serde_json::to_vec_pretty(&json)?)?;
    let (tw, th, thumb) = thumbnail(doc, gpu);
    zip.start_file("thumbnail.png", stored)?;
    zip.write_all(&encode_png(tw, th, &thumb, png::Compression::Fast))?;
    let file = zip.finish()?;
    file.sync_all()?;
    Ok(tmp)
}

/// Atomically replaces `path` with the finished temp file.
pub fn commit_temp(tmp: &Path, path: &Path) -> Result<(), FileError> {
    fs::rename(tmp, path)?;
    Ok(())
}

pub fn save(doc: &Document, gpu: &GpuContext, path: &Path) -> Result<(), FileError> {
    let tmp = save_to_temp(doc, gpu, path)?;
    commit_temp(&tmp, path)
}

pub fn load(gpu: &GpuContext, path: &Path) -> Result<Document, FileError> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
    let mut raw = Vec::new();
    zip.by_name("document.json").map_err(|_| FileError::NotPesto)?.read_to_end(&mut raw)?;
    let header: Header = serde_json::from_slice(&raw).map_err(|_| FileError::NotPesto)?;
    if header.format != FORMAT {
        return Err(FileError::NotPesto);
    }
    if header.version > VERSION {
        return Err(FileError::UnsupportedVersion(header.version));
    }
    let json: DocumentJson = serde_json::from_slice(&raw)?;
    let s = &json.structure;
    let mut layers = Vec::with_capacity(s.layers.len());
    for meta in &s.layers {
        let pixels = if meta.kind == LayerKind::Pixel || meta.kind == LayerKind::Vector {
            let mut grid = TileGrid::new(LAYER_FORMAT, s.size);
            if let Some(lt) = json.tiles.iter().find(|t| t.id == meta.id) {
                for &[x, y] in &lt.tiles {
                    let mut data = Vec::new();
                    zip.by_name(&format!("layers/{}/{}_{}.png", meta.id.0, x, y))?.read_to_end(&mut data)?;
                    grid.write_tile(gpu, TileKey { x, y }, &decode_tile_png(&data)?);
                }
            }
            Some(grid)
        } else {
            None
        };
        let lt = json.tiles.iter().find(|t| t.id == meta.id);
        let mask = match lt.and_then(|t| t.mask.as_ref()) {
            Some(keys) => {
                let mut grid = TileGrid::new(LAYER_FORMAT, s.size);
                for &[x, y] in keys {
                    let mut data = Vec::new();
                    zip.by_name(&format!("layers/{}/mask/{}_{}.png", meta.id.0, x, y))?.read_to_end(&mut data)?;
                    grid.write_tile(gpu, TileKey { x, y }, &decode_tile_png(&data)?);
                }
                Some(grid)
            }
            None => meta.has_mask.then(|| TileGrid::new(LAYER_FORMAT, s.size)),
        };
        let vector = if meta.has_vector {
            match zip.by_name(&format!("layers/{}/vector.json", meta.id.0)) {
                Ok(mut f) => {
                    let mut data = Vec::new();
                    f.read_to_end(&mut data)?;
                    Some(serde_json::from_slice(&data).map_err(|e| FileError::Image(format!("vector.json: {e}")))?)
                }
                Err(_) => Some(Vec::new()),
            }
        } else {
            None
        };
        layers.push(Layer { id: meta.id, kind: meta.kind, props: meta.props.clone(), pixels, mask, parent: meta.parent, vector });
    }
    Ok(Document::from_parts(s.size, s.dpi, s.background, layers, s.active, s.next_name, s.motion.clone()))
}

/// The document composited over its paper colour, as straight RGBA8.
pub fn flatten(doc: &Document, gpu: &GpuContext) -> Vec<u8> {
    let mut comp = Compositor::new(gpu, doc.size);
    let views = doc.layer_views();
    comp.render(gpu, &views, &[], false);
    let mut px = read_texture_rgba8(gpu, comp.texture(), IRect { min: IVec2::ZERO, max: doc.size.as_ivec2() });
    let bg = doc.background;
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as f32 / 255.0;
        for c in 0..3 {
            // Premultiplied colour over the (opaque) paper.
            let v = p[c] as f32 / 255.0 + bg[c] * (1.0 - a);
            p[c] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        p[3] = 255;
    }
    px
}

fn thumbnail(doc: &Document, gpu: &GpuContext) -> (u32, u32, Vec<u8>) {
    let img = image::RgbaImage::from_raw(doc.size.x, doc.size.y, flatten(doc, gpu)).expect("flatten size");
    let scale = (THUMBNAIL_MAX as f32 / doc.size.max_element() as f32).min(1.0);
    let (w, h) = (((doc.size.x as f32 * scale).round() as u32).max(1), ((doc.size.y as f32 * scale).round() as u32).max(1));
    let t = image::imageops::thumbnail(&img, w, h);
    (w, h, t.into_raw())
}

pub fn export_png(doc: &Document, gpu: &GpuContext, path: &Path) -> Result<(), FileError> {
    let px = flatten(doc, gpu);
    let tmp = tmp_path(path);
    fs::write(&tmp, encode_png(doc.size.x, doc.size.y, &px, png::Compression::Balanced))?;
    commit_temp(&tmp, path)
}

/// Decodes a PNG/JPEG, fits it inside the canvas (keeping aspect), centres it on a new pixel layer
/// above the active one, and returns the layer id. The active layer is unchanged.
pub fn import_image(doc: &mut Document, gpu: &GpuContext, bytes: &[u8]) -> Result<LayerId, FileError> {
    let img = image::load_from_memory(bytes).map_err(|e| FileError::Image(e.to_string()))?.to_rgba8();
    let (w, h) = img.dimensions();
    let scale = (doc.size.x as f32 / w as f32).min(doc.size.y as f32 / h as f32).min(1.0);
    let img = if scale < 1.0 {
        let (nw, nh) = (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1));
        image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let (w, h) = img.dimensions();
    let mut rgba = img.into_raw();
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
    let id = doc.add_layer(doc.active)?;
    let origin = (doc.size - UVec2::new(w, h)).as_ivec2() / 2;
    let rect = IRect { min: origin, max: origin + IVec2::new(w as i32, h as i32) };
    doc.layer_mut(id).and_then(|l| l.pixels.as_mut()).expect("new pixel layer").write_rgba8(gpu, rect, &rgba);
    Ok(id)
}
