//! Input recordings (`.pinput`): a canvas size plus the commands that drew on it, with original
//! timestamps. Replaying a recording is deterministic (brush randomness is seeded per stroke), so
//! recordings from the tablet become regression tests and benchmarks.
//!
//! File format: JSON lines. Line 1: `{"version":1,"canvas":[w,h]}`; then one `Command` per line.

use crate::doc::file::flatten;
use crate::runtime::core::Core;
use crate::runtime::{Command, EngineConfig};
use crate::test_support::{gpu, gpu_arc};
use glam::UVec2;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub const RECORDING_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Header {
    version: u32,
    canvas: UVec2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Recording {
    pub canvas: UVec2,
    pub commands: Vec<Command>,
}

/// Commands worth recording (they change what gets drawn).
pub fn is_recorded(cmd: &Command) -> bool {
    matches!(
        cmd,
        Command::Stroke { .. }
            | Command::SetBrush { .. }
            | Command::SetColor(_)
            | Command::SetEraser(_)
            | Command::SetPressureCurve(_)
            | Command::SetFixedPressure(_)
            | Command::Layer(_)
            | Command::Undo
            | Command::Redo
    )
}

impl Recording {
    pub fn new(canvas: UVec2) -> Self {
        Self { canvas, commands: Vec::new() }
    }

    pub fn push(&mut self, cmd: Command) {
        self.commands.push(cmd);
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut w = BufWriter::new(std::fs::File::create(path)?);
        serde_json::to_writer(&mut w, &Header { version: RECORDING_VERSION, canvas: self.canvas })?;
        w.write_all(b"\n")?;
        for c in &self.commands {
            serde_json::to_writer(&mut w, c)?;
            w.write_all(b"\n")?;
        }
        w.flush()
    }

    pub fn load(path: &Path) -> std::io::Result<Self> {
        let mut lines = BufReader::new(std::fs::File::open(path)?).lines();
        let bad = |e: serde_json::Error| std::io::Error::new(std::io::ErrorKind::InvalidData, e);
        let header: Header = serde_json::from_str(&lines.next().unwrap_or(Ok(String::new()))?).map_err(bad)?;
        if header.version > RECORDING_VERSION {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("recording version {}", header.version)));
        }
        let mut commands = Vec::new();
        for line in lines {
            let line = line?;
            if !line.trim().is_empty() {
                commands.push(serde_json::from_str(&line).map_err(bad)?);
            }
        }
        Ok(Self { canvas: header.canvas, commands })
    }
}

/// Replays a recording on a fresh document and returns the flattened image (straight RGBA8).
pub fn replay_to_rgba(rec: &Recording, brushes_dir: Option<&Path>) -> Result<Vec<u8>, String> {
    static RUN: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!("pesto-replay-{}-{}", std::process::id(), RUN.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = (|| {
        let config = EngineConfig { cache_dir: dir.join("cache"), brushes_dir: brushes_dir.map(Path::to_path_buf), ..Default::default() };
        let mut core = Core::new(gpu_arc(), config);
        core.handle(Command::NewDocument { size: rec.canvas, dpi: 72.0, path: dir.join("replay.pesto") });
        for c in &rec.commands {
            core.handle(c.clone());
        }
        let doc = core.document().ok_or("no document")?;
        Ok(flatten(doc, gpu()))
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}
