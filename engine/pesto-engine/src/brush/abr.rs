//! Photoshop `.abr` brush import.
//!
//! Supports v1/v2 files (computed and sampled tips) and v6–v10 files: `8BIMsamp` sampled tips (raw
//! or PackBits RLE, 8- or 16-bit) plus the `8BIMdesc` action descriptor holding each preset's
//! settings. Settings map onto Pesto's Photoshop-shaped [`BrushPreset`]; patterns (`8BIMpatt`,
//! used for brush textures), dual brushes and wet-edge options are not imported. Every read is
//! bounds-checked: damaged files return an error, never panic.

use super::model::{BrushPreset, Control, Jitter, Scatter, TipShape, Transfer};
use crate::stroke_render::{GrayImage, ATLAS_SIZE};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum AbrError {
    #[error("the brush file ends early")]
    Truncated,
    #[error("unsupported brush file version {0}")]
    Unsupported(u16),
    #[error("damaged brush file: {0}")]
    Format(String),
}

/// One imported brush: its preset (id and category left empty for the library to fill) and tip.
pub struct AbrBrush {
    pub name: String,
    pub tip: Option<GrayImage>,
    pub preset: BrushPreset,
}

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], AbrError> {
        let end = self.p.checked_add(n).ok_or(AbrError::Truncated)?;
        let s = self.b.get(self.p..end).ok_or(AbrError::Truncated)?;
        self.p = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, AbrError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, AbrError> {
        let s = self.take(2)?;
        Ok(u16::from_be_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32, AbrError> {
        let s = self.take(4)?;
        Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn i32(&mut self) -> Result<i32, AbrError> {
        Ok(self.u32()? as i32)
    }
    fn f64(&mut self) -> Result<f64, AbrError> {
        let s = self.take(8)?;
        Ok(f64::from_be_bytes(s.try_into().expect("8 bytes")))
    }
    fn skip(&mut self, n: usize) -> Result<(), AbrError> {
        self.take(n).map(|_| ())
    }
    /// Photoshop Unicode string: u32 count of UTF-16 units.
    fn unicode(&mut self) -> Result<String, AbrError> {
        let n = self.u32()? as usize;
        let s = self.take(n.checked_mul(2).ok_or(AbrError::Truncated)?)?;
        let units: Vec<u16> = s.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        Ok(String::from_utf16_lossy(&units).trim_end_matches('\0').to_string())
    }
    /// Descriptor key / class id: u32 length, 0 = a 4-byte code.
    fn key(&mut self) -> Result<String, AbrError> {
        let n = self.u32()? as usize;
        let s = self.take(if n == 0 { 4 } else { n })?;
        Ok(String::from_utf8_lossy(s).into_owned())
    }
}

/// A value in a Photoshop action descriptor.
#[derive(Debug, Clone)]
enum Value {
    Obj(HashMap<String, Value>),
    List(Vec<Value>),
    Num(f64),
    Bool(bool),
    Text(String),
    Other,
}

impl Value {
    fn num(&self) -> Option<f64> {
        match self {
            Value::Num(v) => Some(*v),
            _ => None,
        }
    }
}

fn read_value(r: &mut Reader, ty: &[u8], depth: usize) -> Result<Value, AbrError> {
    if depth > 32 {
        return Err(AbrError::Format("descriptor nested too deep".into()));
    }
    Ok(match ty {
        b"Objc" | b"GlbO" => Value::Obj(read_descriptor(r, depth + 1)?),
        b"VlLs" => {
            let n = r.u32()?;
            let mut out = Vec::new();
            for _ in 0..n {
                let t = r.take(4)?.to_vec();
                out.push(read_value(r, &t, depth + 1)?);
            }
            Value::List(out)
        }
        b"doub" => Value::Num(r.f64()?),
        b"UntF" => {
            r.skip(4)?; // unit: #Prc, #Pxl, #Ang, ...
            Value::Num(r.f64()?)
        }
        b"long" => Value::Num(r.i32()? as f64),
        b"comp" => {
            let s = r.take(8)?;
            Value::Num(i64::from_be_bytes(s.try_into().expect("8 bytes")) as f64)
        }
        b"bool" => Value::Bool(r.u8()? != 0),
        b"TEXT" => Value::Text(r.unicode()?),
        b"enum" => {
            r.key()?;
            r.key()?;
            Value::Other
        }
        b"type" | b"GlbC" | b"Clss" => {
            r.unicode()?;
            r.key()?;
            Value::Other
        }
        b"tdta" | b"alis" | b"Pth " => {
            let n = r.u32()? as usize;
            r.skip(n)?;
            Value::Other
        }
        other => return Err(AbrError::Format(format!("descriptor type {:?}", String::from_utf8_lossy(other)))),
    })
}

fn read_descriptor(r: &mut Reader, depth: usize) -> Result<HashMap<String, Value>, AbrError> {
    r.unicode()?; // name
    r.key()?; // class id
    let n = r.u32()?;
    let mut out = HashMap::new();
    for _ in 0..n.min(10_000) {
        let k = r.key()?;
        let t = r.take(4)?.to_vec();
        out.insert(k, read_value(r, &t, depth)?);
    }
    Ok(out)
}

/// PackBits rows: `height` big-endian row lengths, then each row.
fn unpack_rle(r: &mut Reader, height: usize, row_bytes: usize) -> Result<Vec<u8>, AbrError> {
    let mut lens = Vec::with_capacity(height);
    for _ in 0..height {
        lens.push(r.u16()? as usize);
    }
    let mut out = Vec::with_capacity(height * row_bytes);
    for len in lens {
        let row = r.take(len)?;
        let start = out.len();
        let mut i = 0;
        while i < row.len() && out.len() - start < row_bytes {
            let n = row[i] as i8;
            i += 1;
            if n >= 0 {
                let count = n as usize + 1;
                let lit = row.get(i..i + count).ok_or(AbrError::Truncated)?;
                out.extend_from_slice(lit);
                i += count;
            } else if n != -128 {
                let v = *row.get(i).ok_or(AbrError::Truncated)?;
                i += 1;
                out.extend(std::iter::repeat_n(v, (-(n as i32)) as usize + 1));
            }
        }
        out.resize(start + row_bytes, 0);
    }
    Ok(out)
}

/// Reads a tip image (top, left, bottom, right, depth, compression, data) as 8-bit coverage.
fn read_bitmap(r: &mut Reader, rect: [i32; 4], depth: u16, compressed: bool) -> Result<GrayImage, AbrError> {
    let (w, h) = ((rect[3] - rect[1]).max(0) as usize, (rect[2] - rect[0]).max(0) as usize);
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return Err(AbrError::Format(format!("tip size {w}x{h}")));
    }
    let bpp = match depth {
        8 => 1,
        16 => 2,
        d => return Err(AbrError::Format(format!("tip depth {d}"))),
    };
    let row = w * bpp;
    let raw = if compressed { unpack_rle(r, h, row)? } else { r.take(row * h)?.to_vec() };
    // 16-bit samples are big-endian: keep the high byte.
    let px: Vec<u8> = if bpp == 2 { raw.chunks_exact(2).map(|c| c[0]).collect() } else { raw };
    Ok(to_atlas(w as u32, h as u32, &px))
}

/// Pads a tip to a centred square and resizes it to the atlas size.
fn to_atlas(w: u32, h: u32, px: &[u8]) -> GrayImage {
    let side = w.max(h);
    let mut sq = image::GrayImage::new(side, side);
    let (ox, oy) = ((side - w) / 2, (side - h) / 2);
    for y in 0..h {
        for x in 0..w {
            sq.put_pixel(x + ox, y + oy, image::Luma([px[(y * w + x) as usize]]));
        }
    }
    let out = if side == ATLAS_SIZE { sq } else { image::imageops::resize(&sq, ATLAS_SIZE, ATLAS_SIZE, image::imageops::FilterType::Triangle) };
    GrayImage { size: ATLAS_SIZE, data: out.into_raw() }
}

fn control(code: f64, fade_steps: f64) -> Control {
    match code as i32 {
        1 => Control::Fade { steps: fade_steps.max(1.0) as u32 },
        2 => Control::PenPressure,
        3 => Control::PenTilt,
        5 => Control::PenRotation,
        6 => Control::InitialDirection,
        7 => Control::Direction,
        _ => Control::Off,
    }
}

fn pct(o: &HashMap<String, Value>, k: &str) -> Option<f32> {
    o.get(k).and_then(Value::num).map(|v| (v / 100.0) as f32)
}

fn obj<'v>(o: &'v HashMap<String, Value>, k: &str) -> Option<&'v HashMap<String, Value>> {
    match o.get(k) {
        Some(Value::Obj(m)) => Some(m),
        _ => None,
    }
}

fn flag(o: &HashMap<String, Value>, k: &str) -> bool {
    matches!(o.get(k), Some(Value::Bool(true)))
}

/// A `brVr` dynamics object as a jitter; `minimum` overrides its own minimum when given.
fn jitter(o: Option<&HashMap<String, Value>>, minimum: Option<f32>) -> Jitter {
    let Some(o) = o else { return Jitter::default() };
    Jitter {
        amount: pct(o, "jitter").unwrap_or(0.0).clamp(0.0, 1.0),
        control: control(o.get("bVTy").and_then(Value::num).unwrap_or(0.0), o.get("fStp").and_then(Value::num).unwrap_or(25.0)),
        minimum: minimum.or_else(|| pct(o, "Mnm ")).unwrap_or(0.0).clamp(0.0, 1.0),
    }
}

/// Builds a preset from a `brushPreset` descriptor; returns it with the sampled tip id, if any.
fn preset_from(d: &HashMap<String, Value>) -> (BrushPreset, Option<String>) {
    let mut p = BrushPreset::default();
    if let Some(Value::Text(n)) = d.get("Nm  ") {
        p.name = n.clone();
    }
    let tip = obj(d, "Brsh");
    let mut sample = None;
    if let Some(t) = tip {
        if p.name.is_empty() {
            if let Some(Value::Text(n)) = t.get("Nm  ") {
                p.name = n.clone();
            }
        }
        p.defaults.size_px = t.get("Dmtr").and_then(Value::num).unwrap_or(12.0).clamp(1.0, 5000.0) as f32;
        p.angle_deg = t.get("Angl").and_then(Value::num).unwrap_or(0.0) as f32;
        p.roundness = pct(t, "Rndn").unwrap_or(1.0).clamp(0.01, 1.0);
        // Spacing off ("Intr" false) means speed-based spacing in Photoshop; 25% is close.
        p.spacing = if t.get("Intr").is_some_and(|v| matches!(v, Value::Bool(false))) { 0.25 } else { pct(t, "Spcn").unwrap_or(0.25).clamp(0.01, 10.0) };
        p.flip_x = flag(t, "flipX");
        p.flip_y = flag(t, "flipY");
        match t.get("sampledData") {
            Some(Value::Text(id)) => sample = Some(id.clone()),
            _ => p.tip = TipShape::Round { hardness: pct(t, "Hrdn").unwrap_or(1.0).clamp(0.0, 1.0) },
        }
    }
    if flag(d, "useTipDynamics") {
        p.size_jitter = jitter(obj(d, "szVr"), pct(d, "minimumDiameter"));
        p.angle_jitter = jitter(obj(d, "angleDynamics"), None);
        p.roundness_jitter = jitter(obj(d, "roundnessDynamics"), pct(d, "minimumRoundness"));
    }
    if flag(d, "useScatter") {
        p.scatter = Some(Scatter {
            amount: pct(d, "Spcn").unwrap_or(0.0),
            both_axes: flag(d, "bothAxes"),
            count: d.get("Cnt ").and_then(Value::num).unwrap_or(1.0).clamp(1.0, 16.0) as u32,
            count_jitter: jitter(obj(d, "countDynamics"), None),
        });
    }
    if flag(d, "usePaintDynamics") {
        p.transfer = Transfer { opacity_jitter: jitter(obj(d, "opVr"), None), flow_jitter: jitter(obj(d, "prVr"), None) };
    }
    if let Some(t) = obj(d, "toolOptions") {
        if let Some(f) = pct(t, "flow") {
            p.defaults.flow = f.clamp(0.01, 1.0);
        }
        if let Some(o) = pct(t, "opacity") {
            p.defaults.opacity = o.clamp(0.01, 1.0);
        }
        if let Some(s) = t.get("smoothingValue").and_then(Value::num) {
            p.defaults.smoothing = (s as f32).clamp(0.0, 100.0);
        }
    }
    if p.name.is_empty() {
        p.name = "Imported brush".into();
    }
    (p, sample)
}

fn parse_v12(r: &mut Reader, version: u16) -> Result<Vec<AbrBrush>, AbrError> {
    let count = r.u16()?;
    let mut out = Vec::new();
    for i in 0..count {
        let kind = r.u16()?;
        let size = r.u32()? as usize;
        let next = r.p.checked_add(size).ok_or(AbrError::Truncated)?;
        let mut p = BrushPreset::default();
        match kind {
            1 => {
                r.skip(4)?; // misc
                p.spacing = (r.u16()? as f32 / 100.0).max(0.01);
                p.defaults.size_px = r.u16()?.max(1) as f32;
                p.roundness = (r.u16()? as f32 / 100.0).clamp(0.01, 1.0);
                p.angle_deg = r.u16()? as i16 as f32;
                p.tip = TipShape::Round { hardness: (r.u16()? as f32 / 100.0).clamp(0.0, 1.0) };
                p.name = format!("Brush {}", i + 1);
                out.push(AbrBrush { name: p.name.clone(), tip: None, preset: p });
            }
            2 => {
                r.skip(4)?; // misc
                p.spacing = (r.u16()? as f32 / 100.0).max(0.01);
                p.name = if version == 2 { r.unicode()? } else { String::new() };
                if p.name.is_empty() {
                    p.name = format!("Brush {}", i + 1);
                }
                r.skip(1 + 8)?; // antialias, short bounds
                let rect = [r.i32()?, r.i32()?, r.i32()?, r.i32()?];
                let depth = r.u16()?;
                let compressed = r.u8()? != 0;
                let tip = read_bitmap(r, rect, depth, compressed)?;
                p.defaults.size_px = (rect[3] - rect[1]).max(rect[2] - rect[0]).max(1) as f32;
                p.tip = TipShape::Bitmap { image: String::new() };
                out.push(AbrBrush { name: p.name.clone(), tip: Some(tip), preset: p });
            }
            _ => {}
        }
        r.p = next.min(r.b.len());
    }
    Ok(out)
}

fn parse_v6(r: &mut Reader, sub: u16) -> Result<Vec<AbrBrush>, AbrError> {
    let mut samples: Vec<(String, GrayImage)> = Vec::new();
    let mut desc = None;
    while r.p + 12 <= r.b.len() {
        if r.take(4)? != b"8BIM" {
            return Err(AbrError::Format("section tag".into()));
        }
        let key = r.take(4)?.to_vec();
        let size = r.u32()? as usize;
        let start = r.p;
        let end = start.checked_add(size).filter(|e| *e <= r.b.len()).ok_or(AbrError::Truncated)?;
        match key.as_slice() {
            b"samp" => {
                while r.p + 4 <= end {
                    let bsize = r.u32()? as usize;
                    let next = r.p + bsize.div_ceil(4) * 4;
                    let base = r.p;
                    let id_len = r.u8()? as usize;
                    let id = String::from_utf8_lossy(r.take(id_len)?).into_owned();
                    r.p = base + if sub == 1 { 47 } else { 301 };
                    let rect = [r.i32()?, r.i32()?, r.i32()?, r.i32()?];
                    let depth = r.u16()?;
                    let compressed = r.u8()? != 0;
                    // A damaged tip skips that tip only.
                    if let Ok(img) = read_bitmap(r, rect, depth, compressed) {
                        samples.push((id, img));
                    }
                    r.p = next.min(end);
                }
            }
            b"desc" => {
                r.skip(4)?; // descriptor version (16)
                desc = Some(read_descriptor(r, 0)?);
            }
            _ => {}
        }
        r.p = end;
        while r.p % 4 != 0 && r.p < r.b.len() {
            r.p += 1;
        }
    }
    let mut out = Vec::new();
    match desc.as_ref().and_then(|d| d.get("Brsh")) {
        Some(Value::List(list)) => {
            for item in list {
                let Value::Obj(d) = item else { continue };
                let (mut preset, sample) = preset_from(d);
                let tip = match sample {
                    Some(id) => match samples.iter().find(|(sid, _)| *sid == id) {
                        Some((_, img)) => {
                            preset.tip = TipShape::Bitmap { image: String::new() };
                            Some(img.clone())
                        }
                        None => None, // tip missing: falls back to the round tip
                    },
                    None => None,
                };
                out.push(AbrBrush { name: preset.name.clone(), tip, preset });
            }
        }
        // No descriptor: one plain preset per sampled tip.
        _ => {
            for (i, (_, img)) in samples.into_iter().enumerate() {
                let p = BrushPreset { name: format!("Brush {}", i + 1), tip: TipShape::Bitmap { image: String::new() }, ..Default::default() };
                out.push(AbrBrush { name: p.name.clone(), tip: Some(img), preset: p });
            }
        }
    }
    Ok(out)
}

/// Parses a Photoshop brush file into presets with their tips.
pub fn parse_abr(bytes: &[u8]) -> Result<Vec<AbrBrush>, AbrError> {
    let mut r = Reader { b: bytes, p: 0 };
    let version = r.u16()?;
    match version {
        1 | 2 => parse_v12(&mut r, version),
        6..=10 => {
            let sub = r.u16()?;
            parse_v6(&mut r, sub)
        }
        v => Err(AbrError::Unsupported(v)),
    }
}
