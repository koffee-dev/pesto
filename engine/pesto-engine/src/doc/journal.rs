//! Crash journal: every undoable action appends the resulting document structure and the
//! resulting contents of the tiles it changed, fsynced before the next action. Recovery replays
//! entries over the last saved file and stops cleanly at the first truncated or corrupt entry.
//!
//! Framing per entry: `u32 payload_len | u32 crc32(payload) | payload`, where payload is
//! `u32 header_len | header JSON | tile PNG blobs in header order`.

use super::document::{DocStructure, Document, LayerId};
use super::file::{decode_tile_png, encode_tile_png, FileError};
use crate::gpu::{GpuContext, TileKey};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::thread::JoinHandle;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionKind {
    Stroke,
    LayerAdd,
    LayerDelete,
    LayerMove,
    LayerProps,
    LayerClear,
    Import,
    Undo,
    Redo,
    LayerDuplicate,
    LayerMerge,
    Rename,
}

/// A vector-data change carried by a journal entry.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum VectorEdit {
    /// Strokes appended by the action (small per-stroke blobs, not the whole layer history).
    Add(Vec<super::vector::VectorStroke>),
    /// The layer's whole stroke list after the action (`None` = no longer a vector layer).
    Replace(Option<Vec<super::vector::VectorStroke>>),
}

pub struct JournalEntry {
    pub action: ActionKind,
    pub structure: DocStructure,
    /// Tile contents after the action as PNG; `None` = the tile no longer exists.
    pub tiles: Vec<(LayerId, TileKey, Option<Vec<u8>>)>,
    /// Vector-data edits after the action.
    pub vectors: Vec<(LayerId, VectorEdit)>,
}

#[derive(Serialize, Deserialize)]
struct TileHeader {
    layer: LayerId,
    x: i32,
    y: i32,
    /// PNG length; 0 = tile removed.
    len: u32,
}

#[derive(Serialize, Deserialize)]
struct VectorHeader {
    layer: LayerId,
    /// JSON length of the layer's stroke list.
    len: u32,
}

#[derive(Serialize, Deserialize)]
struct EntryHeader {
    action: ActionKind,
    structure: DocStructure,
    tiles: Vec<TileHeader>,
    /// Vector layers whose stroke lists changed (JSON blobs follow the tile PNGs).
    #[serde(default)]
    vectors: Vec<VectorHeader>,
}

/// A journal entry before PNG encoding (captured on the render thread, encoded by the writer).
pub struct RawEntry {
    pub action: ActionKind,
    pub structure: DocStructure,
    /// Raw RGBA tile bytes after the action; `None` = the tile no longer exists.
    pub tiles: Vec<(LayerId, TileKey, Option<Vec<u8>>)>,
    /// Stroke lists after the action, for vector layers that changed.
    pub vectors: Vec<(LayerId, VectorEdit)>,
}

impl RawEntry {
    /// Records the current structure, the current contents of `tiles` (one GPU round trip per layer)
    /// and the given `vectors` edits.
    pub fn capture(doc: &Document, gpu: &GpuContext, action: ActionKind, tiles: &[(LayerId, TileKey)], vectors: Vec<(LayerId, VectorEdit)>) -> Self {
        let mut out = Vec::with_capacity(tiles.len());
        let mut by_layer: Vec<(LayerId, Vec<TileKey>)> = Vec::new();
        for &(l, k) in tiles {
            match by_layer.iter_mut().find(|(id, _)| *id == l) {
                Some((_, v)) => v.push(k),
                None => by_layer.push((l, vec![k])),
            }
        }
        for (layer, keys) in by_layer {
            let data = match doc.grid(layer) {
                Some(grid) => grid.read_tiles(gpu, &keys),
                None => vec![None; keys.len()],
            };
            out.extend(keys.into_iter().zip(data).map(|(k, b)| (layer, k, b)));
        }
        Self { action, structure: doc.structure(), tiles: out, vectors }
    }
}

impl JournalEntry {
    pub fn capture(doc: &Document, gpu: &GpuContext, action: ActionKind, tiles: &[(LayerId, TileKey)]) -> Self {
        Self::from_raw(RawEntry::capture(doc, gpu, action, tiles, Vec::new()))
    }

    pub fn from_raw(raw: RawEntry) -> Self {
        let tiles = raw.tiles.into_iter().map(|(l, k, b)| (l, k, b.map(|b| encode_tile_png(&b)))).collect();
        Self { action: raw.action, structure: raw.structure, tiles, vectors: raw.vectors }
    }

    fn to_payload(&self) -> Vec<u8> {
        let mut vector_json = Vec::new();
        let mut vector_headers = Vec::new();
        for (layer, edit) in &self.vectors {
            let json = serde_json::to_vec(edit).expect("vector edit serialises");
            vector_headers.push(VectorHeader { layer: *layer, len: json.len() as u32 });
            vector_json.extend_from_slice(&json);
        }
        let header = EntryHeader {
            action: self.action,
            structure: self.structure.clone(),
            tiles: self
                .tiles
                .iter()
                .map(|(layer, k, png)| TileHeader { layer: *layer, x: k.x, y: k.y, len: png.as_ref().map_or(0, |p| p.len() as u32) })
                .collect(),
            vectors: vector_headers,
        };
        let json = serde_json::to_vec(&header).expect("journal header serialises");
        let mut payload = Vec::with_capacity(4 + json.len() + self.tiles.iter().map(|t| t.2.as_ref().map_or(0, Vec::len)).sum::<usize>() + vector_json.len());
        payload.extend_from_slice(&(json.len() as u32).to_le_bytes());
        payload.extend_from_slice(&json);
        for (_, _, png) in &self.tiles {
            if let Some(p) = png {
                payload.extend_from_slice(p);
            }
        }
        payload.extend_from_slice(&vector_json);
        payload
    }

    fn from_payload(payload: &[u8]) -> Option<Self> {
        let json_len = u32::from_le_bytes(payload.get(0..4)?.try_into().ok()?) as usize;
        let header: EntryHeader = serde_json::from_slice(payload.get(4..4 + json_len)?).ok()?;
        let mut at = 4 + json_len;
        let mut tiles = Vec::with_capacity(header.tiles.len());
        for t in header.tiles {
            let png = if t.len == 0 {
                None
            } else {
                let p = payload.get(at..at + t.len as usize)?.to_vec();
                at += t.len as usize;
                Some(p)
            };
            tiles.push((t.layer, TileKey { x: t.x, y: t.y }, png));
        }
        let mut vectors = Vec::with_capacity(header.vectors.len());
        for v in header.vectors {
            let bytes = payload.get(at..at + v.len as usize)?;
            at += v.len as usize;
            vectors.push((v.layer, serde_json::from_slice::<VectorEdit>(bytes).ok()?));
        }
        Some(Self { action: header.action, structure: header.structure, tiles, vectors })
    }

    fn apply(&self, doc: &mut Document, gpu: &GpuContext) -> Result<(), FileError> {
        doc.apply_structure(&self.structure);
        for (layer, key, png) in &self.tiles {
            let Some(grid) = doc.grid_mut(*layer) else { continue };
            match png {
                Some(p) => grid.write_tile(gpu, *key, &decode_tile_png(p)?),
                None => {
                    grid.remove(*key);
                }
            }
        }
        for (layer, edit) in &self.vectors {
            if let Some(l) = doc.layer_mut(*layer) {
                match edit {
                    VectorEdit::Add(strokes) => l.vector.get_or_insert_with(Vec::new).extend(strokes.clone()),
                    VectorEdit::Replace(strokes) => l.vector = strokes.clone(),
                }
            }
        }
        Ok(())
    }
}

pub struct Journal {
    path: PathBuf,
    file: File,
}

impl Journal {
    /// Opens (creating if needed) the journal for appending.
    pub fn open(path: &Path) -> Result<Self, FileError> {
        // Not append mode: Windows refuses set_len on append-only handles. Writes seek to the end.
        let file = OpenOptions::new().create(true).read(true).write(true).truncate(false).open(path)?;
        Ok(Self { path: path.to_path_buf(), file })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Appends one entry and fsyncs it.
    pub fn append(&mut self, entry: &JournalEntry) -> Result<(), FileError> {
        let payload = entry.to_payload();
        let mut frame = Vec::with_capacity(8 + payload.len());
        frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        frame.extend_from_slice(&crc32fast::hash(&payload).to_le_bytes());
        frame.extend_from_slice(&payload);
        self.file.seek(SeekFrom::End(0))?;
        self.file.write_all(&frame)?;
        self.file.sync_data()?;
        Ok(())
    }

    /// Empties the journal (after its entries were folded into a saved file).
    pub fn truncate(&mut self) -> Result<(), FileError> {
        self.file.set_len(0)?;
        self.file.sync_all()?;
        Ok(())
    }

    pub fn is_empty(path: &Path) -> bool {
        fs::metadata(path).map_or(true, |m| m.len() == 0)
    }

    /// Applies every intact entry to `doc`; returns how many were applied. A missing journal
    /// applies nothing.
    pub fn replay(path: &Path, doc: &mut Document, gpu: &GpuContext) -> Result<usize, FileError> {
        let mut data = Vec::new();
        match File::open(path) {
            Ok(mut f) => f.read_to_end(&mut data)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(e.into()),
        };
        let mut at = 0;
        let mut applied = 0;
        while let (Some(len), Some(crc)) = (data.get(at..at + 4), data.get(at + 4..at + 8)) {
            let len = u32::from_le_bytes(len.try_into().expect("4 bytes")) as usize;
            let crc = u32::from_le_bytes(crc.try_into().expect("4 bytes"));
            let Some(payload) = data.get(at + 8..at + 8 + len) else { break };
            if crc32fast::hash(payload) != crc {
                break;
            }
            let Some(entry) = JournalEntry::from_payload(payload) else { break };
            entry.apply(doc, gpu)?;
            applied += 1;
            at += 8 + len;
        }
        Ok(applied)
    }
}

enum WriterMsg {
    Append(RawEntry),
    Truncate(Sender<Result<(), String>>),
    /// Replies once everything before it is on disk, with the first error since the last flush.
    Flush(Sender<Option<String>>),
}

/// Appends journal entries on a background thread (PNG encoding and fsync stay off the render
/// thread). Entries are written in the order they were sent.
pub struct JournalWriter {
    tx: Sender<WriterMsg>,
    thread: Option<JoinHandle<()>>,
}

impl JournalWriter {
    pub fn spawn(path: &Path) -> Result<Self, FileError> {
        let mut journal = Journal::open(path)?;
        let (tx, rx) = channel::<WriterMsg>();
        let thread = std::thread::Builder::new()
            .name("pesto-journal".into())
            .spawn(move || {
                let mut error: Option<String> = None;
                for msg in rx {
                    match msg {
                        WriterMsg::Append(raw) => {
                            if let Err(e) = journal.append(&JournalEntry::from_raw(raw)) {
                                error.get_or_insert(e.to_string());
                            }
                        }
                        WriterMsg::Truncate(reply) => {
                            let _ = reply.send(journal.truncate().map_err(|e| e.to_string()));
                        }
                        WriterMsg::Flush(reply) => {
                            let _ = reply.send(error.take());
                        }
                    }
                }
            })?;
        Ok(Self { tx, thread: Some(thread) })
    }

    pub fn append(&self, raw: RawEntry) {
        let _ = self.tx.send(WriterMsg::Append(raw));
    }

    /// Waits until all queued entries are written; returns the first write error, if any.
    pub fn flush(&self) -> Option<String> {
        let (tx, rx) = channel();
        let _ = self.tx.send(WriterMsg::Flush(tx));
        rx.recv().unwrap_or(Some("journal writer stopped".into()))
    }

    /// Waits for queued entries, then empties the journal.
    pub fn truncate(&self) -> Result<(), String> {
        let (tx, rx) = channel();
        let _ = self.tx.send(WriterMsg::Truncate(tx));
        rx.recv().unwrap_or(Err("journal writer stopped".into()))
    }
}

impl Drop for JournalWriter {
    fn drop(&mut self) {
        let (tx, _) = channel();
        self.tx = tx;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
