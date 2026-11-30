//! Undo/redo. Every record is applied by swapping state and returns its own inverse, so the same
//! code serves undo and redo. Pixel records hold CPU copies of only the tiles an action touched;
//! when the in-memory total exceeds the budget, the oldest pixel records spill to disk.

use super::document::{Document, Layer, LayerId, LayerProps};
use crate::gpu::{GpuContext, TileGrid, TileKey, TILE};
use std::collections::VecDeque;
use std::fs;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::PathBuf;

/// Undo steps always kept, even over budget (unless they can't fit at all).
pub const MIN_KEEP: usize = 100;
pub const TILE_BYTES: usize = (TILE * TILE * 4) as usize;

/// Tile contents before (or after) an action; `None` = the tile didn't exist.
pub type TileSnapshot = Vec<(TileKey, Option<Vec<u8>>)>;

pub enum UndoRecord {
    /// Pixels of `layer` to swap back in.
    Pixels { layer: LayerId, tiles: TileSnapshot },
    /// A layer was added; `layer` is `Some` while it is undone (removed from the document).
    AddLayer { id: LayerId, index: usize, layer: Option<Layer> },
    /// A layer was deleted from `index`; `layer` is `Some` while it is deleted.
    DeleteLayer { index: usize, layer: Option<Layer> },
    /// A layer moved from `from` to `to`.
    MoveLayer { id: LayerId, from: usize, to: usize },
    /// Properties to swap back in.
    Props { id: LayerId, props: LayerProps },
    /// Layer order, parents and group entries to swap back in (groups, moves into groups).
    Arrange(super::layers::Arrangement),
    /// Paper colour to swap back in.
    Background([f32; 4]),
    /// A layer's whole mask to swap back in (`None` = no mask).
    Mask { id: LayerId, mask: Option<TileGrid> },
    /// A vector layer's whole stroke list to swap back in (clear / whole-frame edits).
    Vector { id: LayerId, strokes: Option<Vec<super::vector::VectorStroke>> },
    /// One appended vector stroke; `present` is its state before this undo/redo step.
    VectorAdd { id: LayerId, stroke: super::vector::VectorStroke, present: bool },
    /// Vector strokes removed from a layer (eraser / clear), with their original indices so undo
    /// puts them back in order.
    VectorRemove { id: LayerId, removed: Vec<(usize, super::vector::VectorStroke)>, applied: bool },
    /// A layer's kind and stroke data to swap back in (Convert to pixel layer).
    Convert { id: LayerId, kind: super::document::LayerKind, strokes: Option<Vec<super::vector::VectorStroke>> },
    /// Motion settings to swap back in.
    Motion { motion: Option<super::document::Motion> },
    /// A frame's layers attached (`layers: None`) or detached (`layers: Some`); adding or deleting
    /// a frame is one step because the whole frame (group and contents) comes and goes together.
    Frame { id: LayerId, index: usize, layers: Option<Vec<Layer>> },
    /// A whole tile grid (layer pixels, or a mask for mask ids) to swap back in (Move & transform).
    Grid { id: LayerId, grid: TileGrid },
    /// The selection to swap back in.
    Selection(Option<TileGrid>),
    /// Several records undone and redone as one step (applied last to first).
    Group(Vec<UndoRecord>),
}

/// What an undo/redo changed, so the caller can invalidate caches and update the UI.
#[derive(Debug, Default, PartialEq)]
pub struct Changed {
    pub layers: Vec<LayerId>,
    pub tiles: Vec<(LayerId, TileKey)>,
    /// Layer list order or membership changed.
    pub structure: bool,
    /// Vector layers whose stroke lists changed (their raster cache needs re-rendering).
    pub vectors: Vec<LayerId>,
}

/// CPU copies of `keys` in `grid` (one GPU round trip).
pub fn capture_tiles(gpu: &GpuContext, grid: &TileGrid, keys: impl IntoIterator<Item = TileKey>) -> TileSnapshot {
    let mut keys: Vec<TileKey> = keys.into_iter().collect();
    keys.sort();
    let data = grid.read_tiles(gpu, &keys);
    keys.into_iter().zip(data).collect()
}

fn restore_tiles(gpu: &GpuContext, grid: &mut TileGrid, snap: TileSnapshot) {
    for (key, bytes) in snap {
        match bytes {
            Some(b) => grid.write_tile(gpu, key, &b),
            None => {
                grid.remove(key);
            }
        }
    }
}

fn layer_bytes(l: &Layer) -> usize {
    l.pixels.as_ref().map_or(0, |p| p.tile_count() * TILE_BYTES)
}

impl UndoRecord {
    fn bytes(&self) -> usize {
        match self {
            UndoRecord::Pixels { tiles, .. } => tiles.iter().map(|(_, b)| b.as_ref().map_or(0, Vec::len)).sum(),
            UndoRecord::AddLayer { layer: Some(l), .. } | UndoRecord::DeleteLayer { layer: Some(l), .. } => layer_bytes(l),
            UndoRecord::Group(records) => records.iter().map(UndoRecord::bytes).sum(),
            UndoRecord::Mask { mask: Some(m), .. } => m.tile_count() * TILE_BYTES,
            UndoRecord::Frame { layers: Some(layers), .. } => layers.iter().map(layer_bytes).sum(),
            UndoRecord::Grid { grid, .. } => grid.tile_count() * TILE_BYTES,
            UndoRecord::Selection(Some(g)) => g.tile_count() * TILE_BYTES,
            _ => 0,
        }
    }

    /// Applies the record to `doc` and returns its inverse plus what changed.
    fn apply(self, doc: &mut Document, gpu: &GpuContext) -> (UndoRecord, Changed) {
        match self {
            UndoRecord::Pixels { layer, tiles } => {
                let keys: Vec<TileKey> = tiles.iter().map(|(k, _)| *k).collect();
                let changed = Changed { layers: vec![layer], tiles: keys.iter().map(|k| (layer, *k)).collect(), structure: false, vectors: vec![] };
                let Some(grid) = doc.grid_mut(layer) else {
                    return (UndoRecord::Pixels { layer, tiles }, Changed::default());
                };
                let current = capture_tiles(gpu, grid, keys);
                restore_tiles(gpu, grid, tiles);
                (UndoRecord::Pixels { layer, tiles: current }, changed)
            }
            UndoRecord::AddLayer { id, index, layer: None } => {
                let removed = doc.delete_layer(id).ok().map(|(_, l)| l);
                (UndoRecord::AddLayer { id, index, layer: removed }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::AddLayer { id, index, layer: Some(l) } => {
                doc.insert_layer(index, l);
                doc.active = id;
                (UndoRecord::AddLayer { id, index, layer: None }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::DeleteLayer { index, layer: Some(l) } => {
                let id = l.id;
                doc.insert_layer(index, l);
                doc.active = id;
                (UndoRecord::DeleteLayer { index, layer: None }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::DeleteLayer { index, layer: None } => {
                let id = doc.layers.get(index).map(|l| l.id);
                let removed = id.and_then(|id| doc.delete_layer(id).ok()).map(|(_, l)| l);
                (UndoRecord::DeleteLayer { index, layer: removed }, Changed { layers: id.into_iter().collect(), tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::MoveLayer { id, from, to } => {
                let _ = doc.move_layer(id, from);
                (UndoRecord::MoveLayer { id, from: to, to: from }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::Props { id, props } => {
                let old = doc.set_props(id, props).unwrap_or_else(|_| LayerProps::named(String::new()));
                (UndoRecord::Props { id, props: old }, Changed { layers: vec![id], tiles: vec![], structure: false, vectors: vec![] })
            }
            UndoRecord::Arrange(a) => {
                let before = doc.set_arrangement(a);
                (UndoRecord::Arrange(before), Changed { layers: vec![], tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::Background(c) => {
                let old = std::mem::replace(&mut doc.background, c);
                (UndoRecord::Background(old), Changed { layers: vec![], tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::Mask { id, mask } => {
                let old = match doc.layer_mut(id) {
                    Some(l) => std::mem::replace(&mut l.mask, mask),
                    None => mask,
                };
                (UndoRecord::Mask { id, mask: old }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::Vector { id, strokes } => {
                let old = match doc.layer_mut(id) {
                    Some(l) => std::mem::replace(&mut l.vector, strokes),
                    None => strokes,
                };
                (UndoRecord::Vector { id, strokes: old }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![id] })
            }
            UndoRecord::VectorAdd { id, stroke, present } => {
                let Some(l) = doc.layer_mut(id) else {
                    return (UndoRecord::VectorAdd { id, stroke, present }, Changed::default());
                };
                let vec = l.vector.get_or_insert_with(Vec::new);
                if present {
                    vec.retain(|s| s.id != stroke.id);
                } else {
                    vec.push(stroke.clone());
                }
                (UndoRecord::VectorAdd { id, stroke, present: !present }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![id] })
            }
            UndoRecord::VectorRemove { id, removed, applied } => {
                let Some(l) = doc.layer_mut(id) else {
                    return (UndoRecord::VectorRemove { id, removed, applied }, Changed::default());
                };
                let vec = l.vector.get_or_insert_with(Vec::new);
                if applied {
                    // Undo the eraser/clear: put the strokes back where they were.
                    for (index, stroke) in &removed {
                        vec.insert((*index).min(vec.len()), stroke.clone());
                    }
                } else {
                    for (_, stroke) in &removed {
                        vec.retain(|s| s.id != stroke.id);
                    }
                }
                (UndoRecord::VectorRemove { id, removed, applied: !applied }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![id] })
            }
            UndoRecord::Convert { id, kind, strokes } => {
                let Some(l) = doc.layer_mut(id) else {
                    return (UndoRecord::Convert { id, kind, strokes }, Changed::default());
                };
                let old_kind = std::mem::replace(&mut l.kind, kind);
                let old_strokes = std::mem::replace(&mut l.vector, strokes);
                (
                    UndoRecord::Convert { id, kind: old_kind, strokes: old_strokes },
                    Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![id] },
                )
            }
            UndoRecord::Motion { motion } => {
                let old = std::mem::replace(&mut doc.motion, motion);
                (UndoRecord::Motion { motion: old }, Changed { layers: vec![], tiles: vec![], structure: true, vectors: vec![] })
            }
            UndoRecord::Frame { id, index, layers } => match layers {
                Some(layers) => {
                    let mut tiles = Vec::new();
                    let mut vectors = Vec::new();
                    let n = layers.len();
                    doc.attach_subtree(index, layers);
                    for l in &doc.layers[index.min(doc.layers.len())..(index + n).min(doc.layers.len())] {
                        if l.vector.is_some() {
                            vectors.push(l.id);
                        }
                        if let Some(g) = &l.pixels {
                            tiles.extend(g.keys().map(|k| (l.id, *k)));
                        }
                        if let Some(m) = &l.mask {
                            tiles.extend(m.keys().map(|k| (l.id.mask(), *k)));
                        }
                    }
                    (UndoRecord::Frame { id, index, layers: None }, Changed { layers: vec![id], tiles, structure: true, vectors })
                }
                None => match doc.detach_subtree(id) {
                    Ok((index, layers)) => (UndoRecord::Frame { id, index, layers: Some(layers) }, Changed { layers: vec![id], tiles: vec![], structure: true, vectors: vec![] }),
                    Err(_) => (UndoRecord::Frame { id, index, layers: None }, Changed::default()),
                },
            },
            UndoRecord::Grid { id, mut grid } => {
                let Some(current) = doc.grid_mut(id) else {
                    return (UndoRecord::Grid { id, grid }, Changed::default());
                };
                std::mem::swap(current, &mut grid);
                let mut tiles: Vec<(LayerId, TileKey)> = current.keys().chain(grid.keys()).map(|k| (id, *k)).collect();
                tiles.sort_by_key(|(_, k)| *k);
                tiles.dedup();
                (UndoRecord::Grid { id, grid }, Changed { layers: vec![id], tiles, structure: false, vectors: vec![] })
            }
            UndoRecord::Selection(sel) => {
                let old = std::mem::replace(&mut doc.selection, sel);
                (UndoRecord::Selection(old), Changed { layers: vec![], tiles: vec![], structure: false, vectors: vec![] })
            }
            UndoRecord::Group(records) => {
                let mut inverses = Vec::with_capacity(records.len());
                let mut changed = Changed::default();
                for r in records.into_iter().rev() {
                    let (inv, c) = r.apply(doc, gpu);
                    inverses.push(inv);
                    changed.layers.extend(c.layers);
                    changed.tiles.extend(c.tiles);
                    changed.structure |= c.structure;
                    changed.vectors.extend(c.vectors);
                }
                inverses.reverse();
                (UndoRecord::Group(inverses), changed)
            }
        }
    }
}

enum Entry {
    Mem(UndoRecord),
    /// A pixel record written to disk.
    Spilled { layer: LayerId, path: PathBuf },
}

pub struct UndoStack {
    undo: VecDeque<Entry>,
    redo: Vec<Entry>,
    budget: usize,
    spill_dir: Option<PathBuf>,
    next_spill: u64,
}

fn write_spill(path: &PathBuf, tiles: &TileSnapshot) -> io::Result<()> {
    let mut w = BufWriter::new(fs::File::create(path)?);
    w.write_all(&(tiles.len() as u32).to_le_bytes())?;
    for (k, b) in tiles {
        w.write_all(&k.x.to_le_bytes())?;
        w.write_all(&k.y.to_le_bytes())?;
        match b {
            Some(bytes) => {
                w.write_all(&[1])?;
                w.write_all(bytes)?;
            }
            None => w.write_all(&[0])?,
        }
    }
    w.flush()
}

fn read_spill(path: &PathBuf) -> io::Result<TileSnapshot> {
    let mut r = BufReader::new(fs::File::open(path)?);
    let mut u32b = [0u8; 4];
    r.read_exact(&mut u32b)?;
    let n = u32::from_le_bytes(u32b);
    let mut out = Vec::with_capacity(n as usize);
    for _ in 0..n {
        r.read_exact(&mut u32b)?;
        let x = i32::from_le_bytes(u32b);
        r.read_exact(&mut u32b)?;
        let y = i32::from_le_bytes(u32b);
        let mut flag = [0u8; 1];
        r.read_exact(&mut flag)?;
        let bytes = if flag[0] == 1 {
            let mut b = vec![0u8; TILE_BYTES];
            r.read_exact(&mut b)?;
            Some(b)
        } else {
            None
        };
        out.push((TileKey { x, y }, bytes));
    }
    Ok(out)
}

impl UndoStack {
    /// `budget`: bytes of undo data kept in memory; `spill_dir`: where older pixel records go.
    pub fn new(budget: usize, spill_dir: Option<PathBuf>) -> Self {
        if let Some(d) = &spill_dir {
            let _ = fs::create_dir_all(d);
        }
        Self { undo: VecDeque::new(), redo: Vec::new(), budget, spill_dir, next_spill: 0 }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Bytes of undo data held in memory.
    pub fn memory_bytes(&self) -> usize {
        self.undo.iter().chain(self.redo.iter()).map(|e| if let Entry::Mem(r) = e { r.bytes() } else { 0 }).sum()
    }

    pub fn push(&mut self, rec: UndoRecord) {
        for e in self.redo.drain(..) {
            if let Entry::Spilled { path, .. } = e {
                let _ = fs::remove_file(path);
            }
        }
        self.undo.push_back(Entry::Mem(rec));
        self.enforce_budget();
    }

    fn enforce_budget(&mut self) {
        let mut mem = self.memory_bytes();
        if let Some(dir) = self.spill_dir.clone() {
            for e in self.undo.iter_mut() {
                if mem <= self.budget {
                    break;
                }
                if let Entry::Mem(UndoRecord::Pixels { layer, tiles }) = e {
                    let path = dir.join(format!("undo-{}.bin", self.next_spill));
                    self.next_spill += 1;
                    if write_spill(&path, tiles).is_ok() {
                        mem -= tiles.iter().map(|(_, b)| b.as_ref().map_or(0, Vec::len)).sum::<usize>();
                        *e = Entry::Spilled { layer: *layer, path };
                    }
                }
            }
        }
        while mem > self.budget && self.undo.len() > MIN_KEEP {
            if let Some(e) = self.undo.pop_front() {
                match e {
                    Entry::Mem(r) => mem -= r.bytes(),
                    Entry::Spilled { path, .. } => {
                        let _ = fs::remove_file(path);
                    }
                }
            }
        }
    }

    fn load(entry: Entry) -> Option<UndoRecord> {
        match entry {
            Entry::Mem(r) => Some(r),
            Entry::Spilled { layer, path } => {
                let tiles = read_spill(&path).ok()?;
                let _ = fs::remove_file(&path);
                Some(UndoRecord::Pixels { layer, tiles })
            }
        }
    }

    pub fn undo(&mut self, doc: &mut Document, gpu: &GpuContext) -> Option<Changed> {
        let rec = Self::load(self.undo.pop_back()?)?;
        let (inverse, changed) = rec.apply(doc, gpu);
        self.redo.push(Entry::Mem(inverse));
        Some(changed)
    }

    pub fn redo(&mut self, doc: &mut Document, gpu: &GpuContext) -> Option<Changed> {
        let rec = Self::load(self.redo.pop()?)?;
        let (inverse, changed) = rec.apply(doc, gpu);
        self.undo.push_back(Entry::Mem(inverse));
        self.enforce_budget();
        Some(changed)
    }
}

impl Drop for UndoStack {
    fn drop(&mut self) {
        for e in self.undo.iter().chain(self.redo.iter()) {
            if let Entry::Spilled { path, .. } = e {
                let _ = fs::remove_file(path);
            }
        }
    }
}
