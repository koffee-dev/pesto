//! Messages between the UI and the engine. Low-frequency commands also travel as JSON from Kotlin.

use crate::brush::{BrushPreset, StrokeDefaults};
use crate::doc::{LayerId, LayerKind, LayerProps, PaintBlock, EditTarget};
use crate::geom::ViewTransform;
use crate::input::{InputSample, StrokePhase, ToolKind};
use glam::UVec2;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum LayerCommand {
    /// New pixel layer above the active one; becomes active.
    Add,
    /// New empty vector layer above the active one; becomes active.
    AddVector,
    Delete { id: LayerId },
    Move { id: LayerId, to: usize },
    SetProps { id: LayerId, props: LayerProps },
    SetActive { id: LayerId },
    Clear { id: LayerId },
    /// Bakes a vector layer's stroke raster and drops its strokes (becomes a plain pixel layer).
    ConvertToPixel { id: LayerId },
    /// Copy of the layer (pixels and properties, name + " copy") above it; becomes active.
    Duplicate { id: LayerId },
    /// Composites the layer onto the one below at its opacity, then removes it.
    MergeDown { id: LayerId },
    /// Hides every other layer, or shows them all again if they are all hidden.
    HideOthers { id: LayerId },
    /// Adds a mask: empty (hides nothing) or from the layer's contents (hides where it is empty).
    CreateMask { id: LayerId, from_contents: bool },
    DeleteMask { id: LayerId },
    /// Bakes the mask into the pixels and removes it.
    ApplyMask { id: LayerId },
    /// Strokes paint the active layer's pixels or its mask.
    SetEditTarget(EditTarget),
    /// Wraps sibling layers in a new group (placed where the topmost was); it becomes active.
    Group { ids: Vec<LayerId> },
    /// Removes a group, keeping its contents in place.
    Ungroup { id: LayerId },
    /// Moves a layer (with its contents) into `group` (top level when `None`) as sibling `index`
    /// (bottom to top).
    MoveInto { id: LayerId, group: Option<LayerId>, index: usize },
    /// Composites the listed pixel layers (blend modes, opacity, masks honoured) into the lowest
    /// one, which becomes Normal at 100%; the others are removed.
    MergeMany { ids: Vec<LayerId> },
    /// Deletes the listed layers (groups with their contents); the last pixel layer stays.
    DeleteMany { ids: Vec<LayerId> },
    SetVisibleMany { ids: Vec<LayerId>, visible: bool },
    /// Layer clipboard (pixels, mask and properties), kept across documents.
    Copy { id: LayerId },
    Cut { id: LayerId },
    /// Pastes the clipboard layer above the active layer.
    Paste,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum MotionCommand {
    /// Turns the Motion bar on; the first time, the current layers become Frame 1.
    Enable,
    /// Closes the Motion bar (frames stay in the document).
    Disable,
    /// New empty frame after the current one; becomes current.
    AddFrame,
    /// Copy of the current frame (all its layers) after it; becomes current.
    DuplicateFrame,
    DeleteFrame { index: usize },
    SelectFrame { index: usize },
    MoveFrame { from: usize, to: usize },
    Play,
    Pause,
    SetSettings {
        #[serde(default)]
        fps: Option<u32>,
        #[serde(default)]
        playback: Option<crate::doc::Playback>,
        #[serde(default)]
        onion_skin: Option<bool>,
        #[serde(default)]
        onion_frames: Option<u32>,
        #[serde(default)]
        onion_opacity: Option<f32>,
        #[serde(default)]
        timeline: Option<bool>,
    },
    /// Answered with [`Event::Motion`].
    RequestState,
    /// Frame thumbnail as PNG (timeline strip); answered with [`Event::Thumbnail`] keyed by the
    /// frame's group id.
    RequestFrameThumbnail { index: usize, max: u32 },
}

/// Selections (Fresco's Selection tool and its action bar).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SelectionCommand {
    /// A closed shape in canvas px (lasso, rectangle, ellipse and polygon all arrive as polygons).
    Polygon { points: Vec<[f32; 2]>, mode: crate::doc::selection::SelectionMode },
    /// Magic wand at canvas px (`x`, `y`): the connected area of similar colour. `tolerance` 0..1;
    /// `all_layers` samples the visible artwork instead of the active layer.
    Wand { x: f32, y: f32, tolerance: f32, all_layers: bool, mode: crate::doc::selection::SelectionMode },
    /// Softens the selection edge by `radius` px.
    Feather { radius: f32 },
    All,
    Deselect,
    Invert,
    /// Erases the selected pixels of the active layer.
    Clear,
    /// Fills the selection on the active layer with the current colour.
    Fill,
    /// Copies the selected pixels of the active layer to a new layer above it.
    Copy,
    /// As [`Self::Copy`], also clearing them from the active layer.
    Cut,
    /// Gives the active layer a mask that hides everything outside the selection.
    Mask,
}

/// Move & transform of the active layer (its pixels and mask, or a vector layer's strokes).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TransformCommand {
    /// Starts transforming the active layer; answered with [`Event::Transform`].
    Begin,
    /// The whole transform so far, `[a, b, c, d, e, f]` in canvas px: `x' = a·x + b·y + c`,
    /// `y' = d·x + e·y + f`. The live preview shows it at once.
    Update { matrix: [f32; 6] },
    /// Applies the transform as one undo step.
    Commit,
    /// Puts the layer back as it was.
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Command {
    Stroke { phase: StrokePhase, tool: ToolKind, samples: Vec<InputSample>, predicted: Vec<InputSample> },
    /// Selects a brush preset and the per-brush slider values.
    SetBrush { preset_id: String, size_px: f32, flow: f32, opacity: f32, smoothing: f32 },
    /// Straight RGBA, sRGB-encoded.
    SetColor([f32; 4]),
    /// Eraser tool: strokes remove paint with the current brush.
    SetEraser(bool),
    /// Pressure curve control points (x, y in 0..1).
    SetPressureCurve(Vec<[f32; 2]>),
    /// Pressure used for mouse and finger input.
    SetFixedPressure(f32),
    View(ViewTransform),
    Layer(LayerCommand),
    Undo,
    Redo,
    NewDocument { size: UVec2, dpi: f32, path: PathBuf },
    Open(PathBuf),
    Save,
    ExportPng(PathBuf),
    ImportImage(Vec<u8>),
    /// Same as `ImportImage`, reading the bytes from a file (avoids huge JSON from Kotlin).
    ImportImageFile(PathBuf),
    /// Asks for `Event::Brushes`.
    RequestBrushes,
    /// Asks for `Event::BrushPreset` with the full preset (brush lab).
    RequestBrushPreset(String),
    /// Adds or replaces a preset in the loaded library (brush lab edits apply live).
    UpsertBrush(BrushPreset),
    /// Writes a library preset (and the tip/grain images it uses) as `<dir>/<id>.pbrush`.
    SaveBrush { id: String, dir: PathBuf },
    /// Layer thumbnail as PNG, at most `max` px on its long side.
    RequestThumbnail { layer: LayerId, max: u32 },
    /// Eyedropper: colour at canvas px (`x`, `y`) of the whole image over the paper, or of the
    /// active layer alone. Answered with [`Event::ColorPicked`].
    PickColor { x: f32, y: f32, all_layers: bool },
    /// Renders a fixed S-curve stroke (pressure 0.2 -> 1 -> 0.2) with preset `id` on a transparent
    /// `width` x `height` image, for brush cards. Answered with [`Event::BrushPreview`].
    RenderBrushPreview { id: String, width: u32, height: u32, size_px: f32, color: [f32; 4] },
    /// Paper colour (straight sRGB RGBA); undoable; answered with `Event::DocumentInfo`.
    SetBackground([f32; 4]),
    /// Asks for `Event::LayersChanged`.
    RequestLayers,
    /// Renames the open document's file (and its journal); emits `DocumentOpened` with the new path.
    RenameDocument(String),
    /// "Add brushes": loads a `.pbrush` or Photoshop `.abr` file into the library (copied into the brushes directory
    /// when there is one) and answers with `Event::Brushes`.
    ImportBrushes(PathBuf),
    /// Brush settings "Try this brush": draws `samples` (pad px) with the current brush onto a
    /// `width` x `height` pad image; answered with [`Event::PadImage`].
    PadStroke { width: u32, height: u32, samples: Vec<InputSample> },
    /// Clears the pad (the reset arrow); answered with [`Event::PadImage`].
    PadClear,
    /// App went to the background: finish any stroke and save.
    Background,
    Foreground,
    /// The surface is going away: finish any stroke, stop presenting.
    SurfaceLost,
    StartRecording,
    StopRecording(PathBuf),
    /// Render and present a frame. `vsync_ns` is on the same clock as input timestamps.
    RequestFrame { vsync_ns: i64 },
    /// Basic Motion: frames, onion skin, playback.
    Motion(MotionCommand),
    /// Move & transform.
    Transform(TransformCommand),
    Selection(SelectionCommand),
}

/// A brush as the brush panel lists it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BrushSummary {
    pub id: String,
    pub name: String,
    pub category: String,
    pub defaults: StrokeDefaults,
    /// True for vector brushes: the panel lists them for the Vector brushes tool, not the pixel one.
    #[serde(default)]
    pub vector: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerInfo {
    pub id: LayerId,
    pub kind: LayerKind,
    pub props: LayerProps,
    pub has_mask: bool,
    pub parent: Option<LayerId>,
    /// Index in the document's full layer list (stable across Motion's filtered layer list).
    #[serde(default)]
    pub index: usize,
}

/// Motion state for the frame strip and Motion settings popover.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotionInfo {
    pub enabled: bool,
    /// Frame group ids in timeline order.
    pub frames: Vec<LayerId>,
    pub current: usize,
    pub playing: bool,
    pub fps: u32,
    pub playback: crate::doc::Playback,
    pub onion_skin: bool,
    pub onion_frames: u32,
    pub onion_opacity: f32,
    pub timeline: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    DocumentOpened { size: UVec2, dpi: f32, path: PathBuf },
    LayersChanged { layers: Vec<LayerInfo>, active: LayerId, edit_target: EditTarget },
    Thumbnail { layer: LayerId, png: Vec<u8> },
    /// Straight (non-premultiplied) sRGB-encoded RGBA, 0..1.
    ColorPicked([f32; 4]),
    /// PNG (straight alpha) of a brush preview stroke.
    BrushPreview { id: String, png: Vec<u8> },
    /// Document-wide settings: sent when a document opens and when they change.
    DocumentInfo { background: [f32; 4] },
    /// PNG (straight alpha) of the "Try this brush" pad.
    PadImage { png: Vec<u8> },
    Brushes(Vec<BrushSummary>),
    BrushPreset(BrushPreset),
    UndoState { can_undo: bool, can_redo: bool },
    StrokeRejected { reason: PaintBlock },
    Saved { path: PathBuf },
    Exported { path: PathBuf },
    /// Entries recovered from the crash journal when a document was opened.
    Recovered { entries: usize },
    FrameStats { input_to_present_ms: f32, frame_ms: f32 },
    Error(String),
    /// Motion state changed (or was requested).
    Motion(MotionInfo),
    /// Move & transform started (`active`, with the layer's content bounds `[x0, y0, x1, y1]` in
    /// canvas px before transforming) or ended (`active = false`: committed, cancelled or refused).
    Transform { active: bool, bounds: [f32; 4] },
    /// The selection changed: its outline (closed polylines, canvas px) for the marching ants and
    /// its bounds; `active = false` = nothing selected.
    Selection { active: bool, outline: Vec<Vec<[f32; 2]>>, bounds: [f32; 4] },
}

/// Engine start-up configuration.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct EngineConfig {
    /// Where undo spill files go.
    pub cache_dir: PathBuf,
    /// Brush library directory (`*.pbrush`); built-in fallback brush if missing.
    pub brushes_dir: Option<PathBuf>,
    /// The journal is folded into the document file once it grows past this many bytes.
    pub journal_limit_bytes: u64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self { cache_dir: std::env::temp_dir().join("pesto"), brushes_dir: None, journal_limit_bytes: 64 << 20 }
    }
}
