//! The engine state machine: handles one command at a time on the render thread. `Engine` wraps it
//! in a thread; replay and tests drive it directly.

use super::commands::{BrushSummary, Command, EngineConfig, Event, LayerCommand, LayerInfo, MotionCommand, MotionInfo, SelectionCommand, TransformCommand};
use crate::doc::selection::{self as sel, SelectionMode};
use crate::gpu::transform::{SourceImage, TransformPipeline};
use glam::Affine2;
use crate::brush::library::Library;
use crate::brush::{BrushPreset, DabBlend, DabParams, DynamicsEval, StrokeParams, TipShape};
use crate::doc::file::{self, FileError};
use crate::doc::journal::{ActionKind, Journal, JournalWriter, RawEntry, VectorEdit};
use crate::doc::undo::{capture_tiles, UndoRecord, UndoStack};
use crate::doc::vector::{self, VectorPoint, VectorStroke};
use crate::doc::{BlendMode, Document, EditTarget, Layer, LayerId, LayerKind, Motion, Playback};
use crate::gpu::blend::blend_reference;
use crate::geom::{IRect, ViewTransform};
use crate::gpu::composite::{Compositor, LayerView};
use crate::gpu::readback::read_texture_rgba8;
use crate::gpu::view::{Background, ViewRenderer};
use crate::gpu::{GpuContext, TileGrid, TileKey};
use crate::input::{InputSample, StrokePhase, ToolKind};
use crate::pressure::{PressureCurve, PressureLut, PressurePreset};
use crate::record::{is_recorded, Recording};
use crate::stroke::vector::VectorBuilder;
use crate::stroke::{StrokeBuilder, StrokeSettings};
use crate::stroke_render::{StrokeRenderer, TextureRef, TipAtlas, TipRef, LAYER_FORMAT};
use glam::{IVec2, UVec2, Vec2};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Undo data kept in memory before older strokes spill to disk.
pub const UNDO_BUDGET_BYTES: usize = 512 << 20;
/// Colour around the canvas: Fresco's workspace grey #252525 (sRGB-encoded; the view target is non-sRGB).
pub const CANVAS_SURROUND: [f32; 4] = [37.0 / 255.0, 37.0 / 255.0, 37.0 / 255.0, 1.0];
/// Swapchain frames in flight. 1 stalls acquisition on some drivers (seen on the emulator);
/// whether 1 is safe on the MovinkPad's Mali GPU is a device check.
const SURFACE_FRAME_LATENCY: u32 = 2;
/// Journal size estimate per entry beyond its tile bytes.
const JOURNAL_ENTRY_OVERHEAD: u64 = 1024;

/// The current brush and its slider values.
#[derive(Clone, Debug, PartialEq)]
struct BrushState {
    preset_id: String,
    size_px: f32,
    flow: f32,
    opacity: f32,
    smoothing: f32,
}

struct ActiveStroke {
    builder: StrokeBuilder,
    dynamics: DynamicsEval,
    tip: TipRef,
    texture: Option<TextureRef>,
    layer: LayerId,
    predicted: Vec<InputSample>,
    /// Kept to evaluate predicted dabs without disturbing `dynamics`.
    preset: crate::brush::BrushPreset,
    params: StrokeParams,
    seed: u64,
    /// Pressure of the latest real sample.
    last_pressure: f32,
}

/// A vector stroke in progress: either a new stroke's centre line or an eraser path.
struct ActiveVector {
    layer: LayerId,
    builder: VectorBuilder,
    /// Eraser: the samples it swept (whole strokes they touch are removed).
    points: Vec<VectorPoint>,
    preset: crate::brush::BrushPreset,
    color: [f32; 4],
    size_px: f32,
    /// Brush opacity with the colour's alpha folded in (applied once at merge time).
    opacity: f32,
    /// Mouse/finger pressure override.
    fixed: Option<f32>,
    eraser: bool,
    last_pressure: f32,
    /// Builder knots already fed to the live preview renderer.
    emitted: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SelEdit {
    Clear,
    Fill,
    Copy,
    Cut,
    Mask,
}

/// A Move & transform in progress on one layer.
struct ActiveTransform {
    layer: LayerId,
    /// Per transformed grid (the layer's pixels, and its mask under the mask id): the original
    /// tiles (put back on cancel, kept for undo on commit) and the same pixels as one texture.
    sources: Vec<(LayerId, TileGrid, Option<SourceImage>)>,
    /// Vector layers: the strokes before the transform (their curves are transformed on commit).
    strokes: Option<Vec<VectorStroke>>,
    matrix: Affine2,
    /// Transforming a selection: the unselected rest of the layer (stays put, drawn under the
    /// moving part) and the selection itself (moves with it; original kept for cancel/undo).
    rest: Option<TileGrid>,
    selection: Option<(TileGrid, Option<SourceImage>)>,
}

struct DocState {
    doc: Document,
    path: PathBuf,
    undo: UndoStack,
    journal: JournalWriter,
    journal_estimate: u64,
    compositor: Compositor,
}

/// Where frames go.
pub enum Target {
    Offscreen { texture: wgpu::Texture, size: UVec2, frame: Arc<Mutex<Option<Vec<u32>>>> },
    Surface { surface: wgpu::Surface<'static>, config: wgpu::SurfaceConfiguration },
}

pub struct Core {
    gpu: Arc<GpuContext>,
    config: EngineConfig,
    events: Vec<Event>,
    doc: Option<DocState>,
    library: Library,
    renderer: StrokeRenderer,
    predictor: StrokeRenderer,
    /// Incremental live preview of the vector stroke in progress (appended per sample batch).
    vector_live: StrokeRenderer,
    /// Offscreen renderer for brush-card previews (created on first use).
    preview: Option<StrokeRenderer>,
    /// "Try this brush" pad image.
    pad: Option<TileGrid>,
    /// Layer clipboard (Copy/Cut layer), kept across documents.
    clipboard: Option<ClipLayer>,
    brush: BrushState,
    color: [f32; 4],
    eraser: bool,
    lut: PressureLut,
    pressure_points: Vec<[f32; 2]>,
    fixed_pressure: f32,
    stroke: Option<ActiveStroke>,
    vector: Option<ActiveVector>,
    transform: Option<ActiveTransform>,
    /// Created on the first Move & transform.
    transform_pipeline: Option<TransformPipeline>,
    rejected: bool,
    next_seed: u64,
    view: ViewTransform,
    view_from_user: bool,
    target: Option<Target>,
    view_renderer: Option<(wgpu::TextureFormat, ViewRenderer)>,
    recording: Option<Recording>,
    newest_input_ns: i64,
    /// Motion playback running (transient).
    playing: bool,
    /// When the current playback frame started.
    frame_started: Instant,
    /// +1 forward, -1 backward (Bounce playback).
    bounce_dir: i32,
}

fn atlas_for(gpu: &GpuContext, lib: &Library) -> TipAtlas {
    TipAtlas::new(gpu, &lib.tips, &lib.grains)
}

impl Core {
    pub fn new(gpu: Arc<GpuContext>, config: EngineConfig) -> Self {
        let library = config.brushes_dir.as_deref().map(Library::load_dir).unwrap_or_else(Library::builtin);
        let renderer = StrokeRenderer::new(&gpu, atlas_for(&gpu, &library));
        let predictor = StrokeRenderer::new(&gpu, atlas_for(&gpu, &library));
        let vector_live = StrokeRenderer::new(&gpu, atlas_for(&gpu, &library));
        let medium = PressureCurve::preset(PressurePreset::Medium);
        Self {
            config,
            events: Vec::new(),
            doc: None,
            renderer,
            predictor,
            vector_live,
            preview: None,
            pad: None,
            clipboard: None,
            brush: BrushState { preset_id: crate::brush::library::BUILTIN_ROUND.into(), size_px: 12.0, flow: 1.0, opacity: 1.0, smoothing: 30.0 },
            color: [0.0, 0.0, 0.0, 1.0],
            eraser: false,
            lut: medium.bake(),
            pressure_points: medium.points.iter().map(|p| [p.x, p.y]).collect(),
            fixed_pressure: 1.0,
            stroke: None,
            vector: None,
            transform: None,
            transform_pipeline: None,
            rejected: false,
            next_seed: 1,
            view: ViewTransform::default(),
            view_from_user: false,
            target: None,
            view_renderer: None,
            recording: None,
            newest_input_ns: 0,
            playing: false,
            frame_started: Instant::now(),
            bounce_dir: 1,
            library,
            gpu,
        }
    }

    pub fn gpu(&self) -> &Arc<GpuContext> {
        &self.gpu
    }

    pub fn document(&self) -> Option<&Document> {
        self.doc.as_ref().map(|d| &d.doc)
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    fn error(&mut self, e: impl std::fmt::Display) {
        self.events.push(Event::Error(e.to_string()));
    }

    // ---- targets -------------------------------------------------------------------------

    pub fn attach_offscreen(&mut self, size: UVec2, frame: Arc<Mutex<Option<Vec<u32>>>>) {
        let size = size.max(UVec2::ONE);
        let texture = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen target"),
            size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.target = Some(Target::Offscreen { texture, size, frame });
        self.fit_view_if_default();
    }

    pub fn attach_surface(&mut self, surface: wgpu::Surface<'static>, size: UVec2) {
        let size = size.max(UVec2::ONE);
        let caps = surface.get_capabilities(&self.gpu.adapter);
        // Prefer a non-sRGB format: canvas values are already sRGB-encoded.
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
        // Fifo is what Android swapchains support natively; latency comes from rendering right
        // after input and from prediction, not from the present mode.
        let present_mode = wgpu::PresentMode::Fifo;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.x,
            height: size.y,
            present_mode,
            desired_maximum_frame_latency: SURFACE_FRAME_LATENCY,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![format.remove_srgb_suffix()],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&self.gpu.device, &config);
        log::info!("surface configured: {:?} {:?} {}x{}", config.format, config.present_mode, config.width, config.height);
        self.target = Some(Target::Surface { surface, config });
        self.fit_view_if_default();
    }

    pub fn resize(&mut self, size: UVec2) {
        let size = size.max(UVec2::ONE);
        match self.target.take() {
            Some(Target::Offscreen { frame, .. }) => self.attach_offscreen(size, frame),
            Some(Target::Surface { surface, mut config }) => {
                config.width = size.x;
                config.height = size.y;
                surface.configure(&self.gpu.device, &config);
                self.target = Some(Target::Surface { surface, config });
            }
            None => {}
        }
    }

    pub fn detach(&mut self) {
        self.target = None;
    }

    fn viewport(&self) -> Option<UVec2> {
        match &self.target {
            Some(Target::Offscreen { size, .. }) => Some(*size),
            Some(Target::Surface { config, .. }) => Some(UVec2::new(config.width, config.height)),
            None => None,
        }
    }

    fn fit_view_if_default(&mut self) {
        if self.view_from_user {
            return;
        }
        if let (Some(vp), Some(d)) = (self.viewport(), &self.doc) {
            self.view = ViewTransform::fit(d.doc.size.as_vec2(), vp.as_vec2());
        }
    }

    // ---- commands ------------------------------------------------------------------------

    pub fn handle(&mut self, cmd: Command) {
        if let Some(r) = &mut self.recording {
            if is_recorded(&cmd) {
                r.push(cmd.clone());
            }
        }
        match cmd {
            Command::Stroke { phase, tool, samples, predicted } => self.stroke(phase, tool, &samples, predicted),
            Command::SetBrush { preset_id, size_px, flow, opacity, smoothing } => {
                self.brush = BrushState { preset_id, size_px, flow, opacity, smoothing };
            }
            Command::SetColor(c) => self.color = c,
            Command::SetEraser(on) => self.eraser = on,
            Command::SetPressureCurve(points) => {
                self.lut = PressureCurve { points: points.iter().map(|p| Vec2::new(p[0], p[1])).collect() }.bake();
                self.pressure_points = points;
            }
            Command::SetFixedPressure(p) => self.fixed_pressure = p.clamp(0.0, 1.0),
            Command::View(v) => {
                self.view = v;
                self.view_from_user = true;
            }
            Command::Layer(lc) => self.layer_command(lc),
            Command::Undo => self.undo_redo(true),
            Command::Redo => self.undo_redo(false),
            Command::NewDocument { size, dpi, path } => self.new_document(size, dpi, path),
            Command::Open(path) => self.open(&path),
            Command::Save => self.save(),
            Command::ExportPng(path) => self.export_png(&path),
            Command::ImportImage(bytes) => self.import_image(&bytes),
            Command::ImportImageFile(path) => match std::fs::read(&path) {
                Ok(bytes) => self.import_image(&bytes),
                Err(e) => self.error(format!("cannot read {}: {e}", path.display())),
            },
            Command::RequestThumbnail { layer, max } => self.thumbnail(layer, max),
            Command::PickColor { x, y, all_layers } => self.pick_color(x, y, all_layers),
            Command::RenderBrushPreview { id, width, height, size_px, color } => self.brush_preview(id, width, height, size_px, color),
            Command::RenameDocument(name) => self.rename_document(&name),
            Command::RequestLayers => self.emit_layers(),
            Command::SetBackground(c) => {
                self.commit_stroke();
                let Some(d) = &mut self.doc else { return };
                if d.doc.background == c {
                    return;
                }
                let old = std::mem::replace(&mut d.doc.background, c);
                d.undo.push(UndoRecord::Background(old));
                self.journal(ActionKind::LayerProps, &[]);
                self.emit_document_info();
                self.emit_undo_state();
            }
            Command::ImportBrushes(path) => self.import_brushes(&path),
            Command::PadStroke { width, height, samples } => self.pad_stroke(width, height, &samples),
            Command::PadClear => self.pad_clear(),
            Command::RequestBrushPreset(id) => {
                let preset = self.library.get(&id);
                self.events.push(Event::BrushPreset(preset));
            }
            Command::UpsertBrush(preset) => {
                self.library.upsert(preset);
                self.handle(Command::RequestBrushes);
            }
            Command::SaveBrush { id, dir } => {
                if let Err(e) = self.library.save(&id, &dir) {
                    self.error(format!("saving brush {id}: {e}"));
                }
            }
            Command::RequestBrushes => {
                let list = self.library.presets.iter().map(|p| BrushSummary { id: p.id.clone(), name: p.name.clone(), category: p.category.clone(), defaults: p.defaults, vector: p.vector.is_some() }).collect();
                self.events.push(Event::Brushes(list));
            }
            Command::Background => {
                self.commit_stroke();
                self.save();
            }
            Command::Foreground => {}
            Command::SurfaceLost => {
                self.commit_stroke();
                self.detach();
            }
            Command::StartRecording => self.start_recording(),
            Command::StopRecording(path) => {
                if let Some(r) = self.recording.take() {
                    if let Err(e) = r.save(&path) {
                        self.error(e);
                    }
                }
            }
            Command::RequestFrame { vsync_ns } => self.frame(vsync_ns),
            Command::Motion(mc) => self.motion_command(mc),
            Command::Transform(tc) => self.transform_command(tc),
            Command::Selection(sc) => self.selection_command(sc),
        }
    }

    fn start_recording(&mut self) {
        let Some(d) = &self.doc else { return };
        let mut r = Recording::new(d.doc.size);
        let b = self.brush.clone();
        r.push(Command::SetBrush { preset_id: b.preset_id, size_px: b.size_px, flow: b.flow, opacity: b.opacity, smoothing: b.smoothing });
        r.push(Command::SetColor(self.color));
        r.push(Command::SetEraser(self.eraser));
        r.push(Command::SetPressureCurve(self.pressure_points.clone()));
        r.push(Command::SetFixedPressure(self.fixed_pressure));
        self.recording = Some(r);
    }

    // ---- documents -----------------------------------------------------------------------

    fn journal_path(path: &Path) -> PathBuf {
        path.with_extension("journal")
    }

    fn install_document(&mut self, doc: Document, path: PathBuf) -> Result<(), FileError> {
        self.stroke = None;
        let journal = JournalWriter::spawn(&Self::journal_path(&path))?;
        let compositor = Compositor::new(&self.gpu, doc.size);
        let undo = UndoStack::new(UNDO_BUDGET_BYTES, Some(self.config.cache_dir.join("undo")));
        self.events.push(Event::DocumentOpened { size: doc.size, dpi: doc.dpi, path: path.clone() });
        self.events.push(Event::DocumentInfo { background: doc.background });
        self.doc = Some(DocState { doc, path, undo, journal, journal_estimate: 0, compositor });
        self.view_from_user = false;
        self.fit_view_if_default();
        self.emit_layers();
        self.emit_motion();
        self.emit_undo_state();
        Ok(())
    }

    fn new_document(&mut self, size: UVec2, dpi: f32, path: PathBuf) {
        let doc = Document::new(size, dpi);
        let _ = std::fs::remove_file(Self::journal_path(&path));
        if let Err(e) = self.install_document(doc, path) {
            return self.error(e);
        }
        // The file exists from the start so the journal always has a base to replay onto.
        self.save();
    }

    fn open(&mut self, path: &Path) {
        let mut doc = match file::load(&self.gpu, path) {
            Ok(d) => d,
            Err(e) => return self.error(e),
        };
        let jpath = Self::journal_path(path);
        let recovered = match Journal::replay(&jpath, &mut doc, &self.gpu) {
            Ok(n) => n,
            Err(e) => {
                self.error(e);
                0
            }
        };
        if recovered > 0 {
            // Journal replay restores vector stroke lists but not their raster caches.
            self.rasterize_document_vectors(&mut doc);
        }
        if let Err(e) = self.install_document(doc, path.to_path_buf()) {
            return self.error(e);
        }
        if recovered > 0 {
            self.events.push(Event::Recovered { entries: recovered });
            // Fold the recovered entries into the file.
            self.save();
        }
    }

    fn save(&mut self) {
        let Some(d) = &mut self.doc else { return };
        if let Some(e) = d.journal.flush() {
            self.events.push(Event::Error(format!("journal: {e}")));
        }
        match file::save(&d.doc, &self.gpu, &d.path) {
            Ok(()) => {
                if let Err(e) = d.journal.truncate() {
                    self.events.push(Event::Error(format!("journal: {e}")));
                }
                d.journal_estimate = 0;
                self.events.push(Event::Saved { path: d.path.clone() });
            }
            Err(e) => self.events.push(Event::Error(e.to_string())),
        }
    }

    fn export_png(&mut self, path: &Path) {
        let Some(d) = &self.doc else { return };
        match file::export_png(&d.doc, &self.gpu, path) {
            Ok(()) => self.events.push(Event::Exported { path: path.to_path_buf() }),
            Err(e) => self.error(e),
        }
    }

    fn import_image(&mut self, bytes: &[u8]) {
        let Some(d) = &mut self.doc else { return };
        let index = d.doc.active_index() + 1;
        match file::import_image(&mut d.doc, &self.gpu, bytes) {
            Ok(id) => {
                d.doc.active = id;
                d.undo.push(UndoRecord::AddLayer { id, index, layer: None });
                d.compositor.invalidate_all();
                let tiles: Vec<_> = d.doc.layer(id).and_then(|l| l.pixels.as_ref()).map(|g| g.keys().map(|k| (id, *k)).collect()).unwrap_or_default();
                self.journal(ActionKind::Import, &tiles);
                self.emit_layers();
                self.emit_undo_state();
            }
            Err(e) => self.error(e),
        }
    }

    fn pick_color(&mut self, x: f32, y: f32, all_layers: bool) {
        // The composite the screen shows (blend modes, masks, clipping, groups), before paper.
        let composite = match &mut self.doc {
            Some(dm) if all_layers => {
                let size = dm.doc.size.as_ivec2();
                let p = IVec2::new(x.floor() as i32, y.floor() as i32);
                (p.x >= 0 && p.y >= 0 && p.x < size.x && p.y < size.y).then(|| {
                    let views = dm.doc.layer_views();
                    dm.compositor.render(&self.gpu, &views, &[], false);
                    let px = read_texture_rgba8(&self.gpu, dm.compositor.texture(), IRect { min: p, max: p + IVec2::ONE });
                    [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0, px[3] as f32 / 255.0]
                })
            }
            _ => None,
        };
        let Some(d) = &self.doc else { return };
        let size = d.doc.size.as_ivec2();
        let p = IVec2::new(x.floor() as i32, y.floor() as i32);
        let inside = p.x >= 0 && p.y >= 0 && p.x < size.x && p.y < size.y;
        let read = |l: &crate::doc::Layer| -> [f32; 4] {
            let Some(grid) = l.pixels.as_ref() else { return [0.0; 4] };
            let px = grid.read_rgba8(&self.gpu, IRect { min: p, max: p + IVec2::ONE });
            let c = [px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0, px[3] as f32 / 255.0];
            match l.mask.as_ref().filter(|_| l.props.mask_enabled) {
                Some(m) => {
                    let hidden = m.read_rgba8(&self.gpu, IRect { min: p, max: p + IVec2::ONE })[3] as f32 / 255.0;
                    c.map(|v| v * (1.0 - hidden))
                }
                None => c,
            }
        };
        // Premultiplied, sRGB-encoded, blended in gamma space like the compositor.
        let premul = if all_layers {
            let mut acc = d.doc.background;
            if inside {
                acc = blend_reference(BlendMode::Normal, acc, composite.unwrap_or([0.0; 4]), 1.0);
            }
            acc
        } else if inside {
            d.doc.layer(d.doc.active).map_or([0.0; 4], read)
        } else {
            [0.0; 4]
        };
        let a = premul[3];
        let color = if a > 0.0 { [premul[0] / a, premul[1] / a, premul[2] / a, a].map(|c| c.clamp(0.0, 1.0)) } else { [0.0; 4] };
        self.events.push(Event::ColorPicked(color));
    }

    /// Tip and texture references for `preset` in `atlas` (unknown images fall back to round).
    fn tip_and_texture(preset: &BrushPreset, atlas: &TipAtlas) -> (TipRef, Option<TextureRef>) {
        let tip = match &preset.tip {
            TipShape::Round { hardness } => TipRef::Round { hardness: *hardness },
            TipShape::Bitmap { image } => match atlas.tip_index(image) {
                Some(index) => TipRef::Bitmap { index, flip_x: preset.flip_x, flip_y: preset.flip_y },
                None => TipRef::Round { hardness: 1.0 },
            },
        };
        let texture = preset.texture.as_ref().and_then(|t| {
            atlas.grain_index(&t.grain).map(|index| TextureRef {
                index,
                scale: t.scale,
                brightness: t.brightness,
                contrast: t.contrast,
                mode: t.mode,
                each_tip: t.each_tip,
                depth: t.depth,
            })
        });
        (tip, texture)
    }

    /// Renders one stroke of `samples` with `preset` into `grid` (offscreen, no undo or journal).
    #[allow(clippy::too_many_arguments)]
    fn render_offscreen(
        &mut self,
        preset: &BrushPreset,
        params: StrokeParams,
        mode: DabBlend,
        smoothing: f32,
        lut: &PressureLut,
        samples: &[InputSample],
        grid: &mut TileGrid,
    ) {
        let renderer = self.preview.get_or_insert_with(|| StrokeRenderer::new(&self.gpu, atlas_for(&self.gpu, &self.library)));
        let (tip, texture) = Self::tip_and_texture(preset, renderer.atlas());
        let seed = self.next_seed;
        self.next_seed += 1;
        let spacing_eval = Arc::new(DynamicsEval::new(preset, &params, seed));
        let settings = StrokeSettings { smoothing, spacing_frac: preset.spacing, base_diameter: params.size_px, fixed_pressure: None };
        let mut builder = StrokeBuilder::new(settings, lut);
        builder.set_diameter_fn(Arc::new(move |p| spacing_eval.diameter_at(p)));
        let mut dynamics = DynamicsEval::new(preset, &params, seed);
        renderer.begin(&self.gpu, grid.canvas(), mode, params.opacity, false);
        let mut dabs = Vec::new();
        for sample in samples {
            for p in builder.push(*sample) {
                dabs.extend(dynamics.eval(&p));
            }
        }
        for p in builder.finish() {
            dabs.extend(dynamics.eval(&p));
        }
        renderer.add_dabs(&self.gpu, &dabs, tip, texture);
        renderer.merge_into(&self.gpu, grid);
    }

    /// PNG (straight alpha) of the whole of `grid`.
    fn grid_png(&self, grid: &TileGrid) -> Option<Vec<u8>> {
        let size = grid.canvas();
        let mut px = grid.read_rgba8(&self.gpu, IRect { min: IVec2::ZERO, max: size.as_ivec2() });
        unpremultiply(&mut px);
        let img = image::RgbaImage::from_raw(size.x, size.y, px)?;
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).ok()?;
        Some(png)
    }

    fn brush_preview(&mut self, id: String, width: u32, height: u32, size_px: f32, color: [f32; 4]) {
        let (w, h) = (width.clamp(8, 2048), height.clamp(8, 2048));
        let preset = self.library.get(&id);
        // Erasers preview as paint: erasing an empty image would show nothing.
        let mode = if preset.dab_blend == DabBlend::Erase { DabBlend::Normal } else { preset.dab_blend };
        let margin = (size_px * 0.6).min(w as f32 * 0.2);
        let amp = (h as f32 / 2.0 - size_px * 0.6).max(0.0) * 0.45;
        let n = 48;
        let samples: Vec<InputSample> = (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32;
                let pos = Vec2::new(margin + t * (w as f32 - 2.0 * margin), h as f32 / 2.0 - amp * (t * std::f32::consts::TAU).sin());
                let pressure = 0.2 + 0.8 * (t * std::f32::consts::PI).sin();
                InputSample { pos, pressure, tilt: 0.0, orientation: 0.0, time_ns: i as i64 * 4_000_000 }
            })
            .collect();
        let mut grid = TileGrid::new(LAYER_FORMAT, UVec2::new(w, h));
        let params = StrokeParams { size_px, flow: 1.0, opacity: 1.0, color };
        let lut = PressureCurve::preset(PressurePreset::Medium).bake();
        self.render_offscreen(&preset, params, mode, 0.0, &lut, &samples, &mut grid);
        if let Some(png) = self.grid_png(&grid) {
            self.events.push(Event::BrushPreview { id, png });
        }
    }

    /// "Try this brush": adds a stroke with the current brush, size, flow, colour and pressure
    /// curve to the pad image (recreated when its size changes) and sends the pad back.
    fn pad_stroke(&mut self, width: u32, height: u32, samples: &[InputSample]) {
        let size = UVec2::new(width.clamp(8, 2048), height.clamp(8, 2048));
        let mut grid = match self.pad.take() {
            Some(g) if g.canvas() == size => g,
            _ => TileGrid::new(LAYER_FORMAT, size),
        };
        let preset = self.library.get(&self.brush.preset_id);
        let mode = if self.eraser { DabBlend::Erase } else { preset.dab_blend };
        let params = StrokeParams { size_px: self.brush.size_px, flow: self.brush.flow, opacity: self.brush.opacity, color: self.color };
        let lut = self.lut.clone();
        let smoothing = self.brush.smoothing;
        self.render_offscreen(&preset, params, mode, smoothing, &lut, samples, &mut grid);
        if let Some(png) = self.grid_png(&grid) {
            self.events.push(Event::PadImage { png });
        }
        self.pad = Some(grid);
    }

    fn pad_clear(&mut self) {
        let mut grid = self.pad.take().unwrap_or_else(|| TileGrid::new(LAYER_FORMAT, UVec2::splat(8)));
        grid.clear();
        if let Some(png) = self.grid_png(&grid) {
            self.events.push(Event::PadImage { png });
        }
        self.pad = Some(grid);
    }

    fn import_brushes(&mut self, path: &Path) {
        self.commit_stroke();
        let source = match &self.config.brushes_dir {
            Some(dir) => {
                let Some(name) = path.file_name() else { return };
                let dest = dir.join(name);
                if dest != path {
                    if let Err(e) = std::fs::copy(path, &dest) {
                        return self.error(format!("cannot copy brush: {e}"));
                    }
                }
                dest
            }
            None => path.to_path_buf(),
        };
        let loaded = if source.extension().is_some_and(|x| x.eq_ignore_ascii_case("abr")) {
            self.library.load_abr(&source).map(|_| ())
        } else {
            self.library.load_archive(&source)
        };
        if let Err(e) = loaded {
            return self.error(format!("cannot read brush file: {e}"));
        }
        // New tip and grain images: rebuild the atlases.
        self.renderer = StrokeRenderer::new(&self.gpu, atlas_for(&self.gpu, &self.library));
        self.predictor = StrokeRenderer::new(&self.gpu, atlas_for(&self.gpu, &self.library));
        self.vector_live = StrokeRenderer::new(&self.gpu, atlas_for(&self.gpu, &self.library));
        self.preview = None;
        self.handle(Command::RequestBrushes);
    }

    fn rename_document(&mut self, name: &str) {
        self.commit_stroke();
        let clean: String = name.trim().chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
        let Some(d) = &mut self.doc else { return };
        if clean.is_empty() {
            return;
        }
        let new_path = d.path.with_file_name(format!("{clean}.pesto"));
        if new_path == d.path {
            return;
        }
        if new_path.exists() {
            return self.error(format!("a document named \"{clean}\" already exists"));
        }
        if let Some(e) = d.journal.flush() {
            self.events.push(Event::Error(format!("journal: {e}")));
        }
        if let Err(e) = file::save(&d.doc, &self.gpu, &new_path) {
            return self.error(e.to_string());
        }
        let journal = match JournalWriter::spawn(&Self::journal_path(&new_path)) {
            Ok(j) => j,
            Err(e) => return self.error(e.to_string()),
        };
        let old_path = std::mem::replace(&mut d.path, new_path.clone());
        drop(std::mem::replace(&mut d.journal, journal));
        d.journal_estimate = 0;
        let _ = std::fs::remove_file(&old_path);
        let _ = std::fs::remove_file(Self::journal_path(&old_path));
        self.events.push(Event::DocumentOpened { size: d.doc.size, dpi: d.doc.dpi, path: new_path.clone() });
        self.events.push(Event::Saved { path: new_path });
    }

    fn thumbnail(&mut self, layer: LayerId, max: u32) {
        let Some(d) = &self.doc else { return };
        let Some(grid) = d.doc.layer(layer).and_then(|l| l.pixels.as_ref()) else { return };
        let size = d.doc.size;
        let mut px = grid.read_rgba8(&self.gpu, IRect { min: IVec2::ZERO, max: size.as_ivec2() });
        unpremultiply(&mut px);
        let Some(img) = image::RgbaImage::from_raw(size.x, size.y, px) else { return };
        let scale = (max.max(1) as f32 / size.max_element() as f32).min(1.0);
        let (w, h) = (((size.x as f32 * scale) as u32).max(1), ((size.y as f32 * scale) as u32).max(1));
        let t = image::imageops::thumbnail(&img, w, h);
        let mut png = Vec::new();
        if image::DynamicImage::ImageRgba8(t).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).is_ok() {
            self.events.push(Event::Thumbnail { layer, png });
        }
    }

    /// Queues a journal entry (state after the action) and compacts when the journal is large.
    fn journal(&mut self, action: ActionKind, tiles: &[(LayerId, TileKey)]) {
        self.journal_with_vectors(action, tiles, Vec::new());
    }

    /// As [`Self::journal`], also recording the given vector-data edits.
    fn journal_with_vectors(&mut self, action: ActionKind, tiles: &[(LayerId, TileKey)], vectors: Vec<(LayerId, VectorEdit)>) {
        let Some(d) = &mut self.doc else { return };
        let raw = RawEntry::capture(&d.doc, &self.gpu, action, tiles, vectors);
        let bytes: u64 = raw.tiles.iter().map(|t| t.2.as_ref().map_or(0, |b| b.len() as u64)).sum();
        // Fast PNG compression roughly halves tile data.
        d.journal_estimate += bytes / 2 + JOURNAL_ENTRY_OVERHEAD;
        d.journal.append(raw);
        if d.journal_estimate > self.config.journal_limit_bytes {
            self.save();
        }
    }

    fn emit_layers(&mut self) {
        let Some(d) = &self.doc else { return };
        let current = d.doc.current_frame();
        let layers: Vec<LayerInfo> = d
            .doc
            .layers
            .iter()
            .enumerate()
            // With Motion, the strip lists the current frame's layers (frame groups stay hidden).
            .filter(|(_, l)| {
                let frame_groups = d.doc.motion.as_ref().map(|m| &m.frames);
                if frame_groups.is_some_and(|f| f.contains(&l.id)) {
                    return false;
                }
                current.is_none_or(|f| d.doc.frame_group_of(l.id) == Some(f))
            })
            .map(|(index, l)| LayerInfo {
                id: l.id,
                kind: l.kind,
                props: l.props.clone(),
                has_mask: l.mask.is_some(),
                // The frame group is an internal container: its children look top-level in the UI.
                parent: l.parent.filter(|p| Some(*p) != current),
                index,
            })
            .collect();
        let active = if current.is_none_or(|f| d.doc.frame_group_of(d.doc.active) == Some(f)) {
            d.doc.active
        } else {
            layers.iter().rev().find(|l: &&LayerInfo| l.kind != LayerKind::Group).map_or(d.doc.active, |l| l.id)
        };
        self.events.push(Event::LayersChanged { layers, active, edit_target: d.doc.edit_target });
    }

    /// `Motion` state for the frame strip and settings popover.
    fn motion_info(&self) -> MotionInfo {
        match self.doc.as_ref().and_then(|d| d.doc.motion.clone()) {
            Some(m) => MotionInfo {
                enabled: m.enabled,
                frames: m.frames,
                current: m.current,
                playing: self.playing,
                fps: m.fps,
                playback: m.playback,
                onion_skin: m.onion_skin,
                onion_frames: m.onion_frames,
                onion_opacity: m.onion_opacity,
                timeline: m.timeline,
            },
            None => MotionInfo {
                enabled: false,
                frames: vec![],
                current: 0,
                playing: false,
                fps: 12,
                playback: Playback::Loop,
                onion_skin: false,
                onion_frames: 3,
                onion_opacity: 0.4,
                timeline: false,
            },
        }
    }

    fn emit_motion(&mut self) {
        let info = self.motion_info();
        self.events.push(Event::Motion(info));
    }

    fn emit_document_info(&mut self) {
        let Some(d) = &self.doc else { return };
        self.events.push(Event::DocumentInfo { background: d.doc.background });
    }

    fn emit_undo_state(&mut self) {
        let Some(d) = &self.doc else { return };
        self.events.push(Event::UndoState { can_undo: d.undo.can_undo(), can_redo: d.undo.can_redo() });
    }

    // ---- layers and undo -----------------------------------------------------------------

    fn layer_command(&mut self, lc: LayerCommand) {
        self.commit_stroke();
        self.commit_vector();
        let Some(d) = &mut self.doc else { return };
        let mut tiles = Vec::new();
        let mut vector_edits: Vec<(LayerId, VectorEdit)> = Vec::new();
        let is_cut = matches!(lc, LayerCommand::Cut { .. });
        let action = match lc {
            LayerCommand::Add => {
                let index = d.doc.active_index() + 1;
                match d.doc.add_layer(d.doc.active) {
                    Ok(id) => {
                        d.doc.active = id;
                        d.undo.push(UndoRecord::AddLayer { id, index, layer: None });
                        ActionKind::LayerAdd
                    }
                    Err(e) => return self.error(e),
                }
            }
            LayerCommand::AddVector => {
                let index = d.doc.active_index() + 1;
                match d.doc.add_layer_kind(d.doc.active, crate::doc::LayerKind::Vector) {
                    Ok(id) => {
                        d.doc.active = id;
                        d.undo.push(UndoRecord::AddLayer { id, index, layer: None });
                        ActionKind::LayerAdd
                    }
                    Err(e) => return self.error(e),
                }
            }
            LayerCommand::ConvertToPixel { id } => {
                let Some(layer) = d.doc.layer(id) else { return };
                let old_kind = layer.kind;
                let old_strokes = layer.vector.clone();
                if old_kind != crate::doc::LayerKind::Vector {
                    return;
                }
                let layer = d.doc.layer_mut(id).expect("checked");
                layer.kind = crate::doc::LayerKind::Pixel;
                layer.vector = None;
                d.undo.push(UndoRecord::Convert { id, kind: old_kind, strokes: old_strokes });
                vector_edits.push((id, VectorEdit::Replace(None)));
                ActionKind::LayerProps
            }
            LayerCommand::Delete { id } => {
                if let Err(e) = delete_layers(d, &[id]) {
                    return self.error(e);
                }
                ActionKind::LayerDelete
            }
            LayerCommand::DeleteMany { ids } => {
                if let Err(e) = delete_layers(d, &ids) {
                    return self.error(e);
                }
                ActionKind::LayerDelete
            }
            LayerCommand::SetVisibleMany { ids, visible } => {
                let mut records = Vec::new();
                for id in ids {
                    let Some(l) = d.doc.layer(id) else { continue };
                    if l.props.visible == visible {
                        continue;
                    }
                    let mut p = l.props.clone();
                    p.visible = visible;
                    if let Ok(old) = d.doc.set_props(id, p) {
                        records.push(UndoRecord::Props { id, props: old });
                    }
                }
                if records.is_empty() {
                    return;
                }
                d.undo.push(UndoRecord::Group(records));
                ActionKind::LayerProps
            }
            LayerCommand::MergeMany { ids } => {
                let mut picked: Vec<LayerId> = ids.into_iter().filter(|id| d.doc.layer(*id).is_some_and(|l| l.pixels.is_some())).collect();
                picked.sort_by_key(|id| d.doc.index_of(*id));
                picked.dedup();
                if picked.len() < 2 {
                    return;
                }
                let target = picked[0];
                let mut keys: Vec<TileKey> = picked.iter().flat_map(|id| d.doc.grid(*id).map(|g| g.keys().copied().collect::<Vec<_>>()).unwrap_or_default()).collect();
                keys.sort();
                keys.dedup();
                // Bake every picked layer (opacity, blend, mask, visibility) onto transparent.
                let mut baked: Vec<Vec<u8>> = vec![vec![0u8; crate::doc::undo::TILE_BYTES]; keys.len()];
                for id in &picked {
                    let l = d.doc.layer(*id).expect("filtered");
                    if !l.props.visible {
                        continue;
                    }
                    let px = l.pixels.as_ref().expect("filtered").read_tiles(&self.gpu, &keys);
                    let hidden = match l.mask.as_ref().filter(|_| l.props.mask_enabled) {
                        Some(m) => m.read_tiles(&self.gpu, &keys),
                        None => vec![None; keys.len()],
                    };
                    for ((out, p), h) in baked.iter_mut().zip(px).zip(hidden) {
                        let Some(mut p) = p else { continue };
                        if let Some(h) = h {
                            for (c, m) in p.chunks_exact_mut(4).zip(h.chunks_exact(4)) {
                                let keep = 255 - m[3] as u32;
                                c.iter_mut().for_each(|v| *v = ((*v as u32 * keep + 127) / 255) as u8);
                            }
                        }
                        merge_tile(out, &p, l.props.blend, l.props.opacity);
                    }
                }
                let grid = d.doc.grid(target).expect("pixel layer");
                let before = capture_tiles(&self.gpu, grid, keys.iter().copied());
                let grid = d.doc.grid_mut(target).expect("pixel layer");
                for (k, bytes) in keys.iter().zip(&baked) {
                    if bytes.iter().any(|&v| v != 0) {
                        grid.write_tile(&self.gpu, *k, bytes);
                    } else {
                        grid.remove(*k);
                    }
                }
                let mut records = vec![UndoRecord::Pixels { layer: target, tiles: before }];
                let old_props = d.doc.layer(target).expect("exists").props.clone();
                let mut p = old_props.clone();
                p.opacity = 1.0;
                p.blend = BlendMode::Normal;
                p.visible = true;
                let _ = d.doc.set_props(target, p);
                records.push(UndoRecord::Props { id: target, props: old_props });
                let old_mask = d.doc.layer_mut(target).and_then(|l| l.mask.take());
                if old_mask.is_some() {
                    records.push(UndoRecord::Mask { id: target, mask: old_mask });
                }
                records.extend(bake_to_pixels(&mut d.doc, target, &mut vector_edits));
                for id in picked[1..].iter().rev() {
                    if let Ok((index, layer)) = d.doc.delete_layer(*id) {
                        records.push(UndoRecord::DeleteLayer { index, layer: Some(layer) });
                    }
                }
                d.doc.active = target;
                d.undo.push(UndoRecord::Group(records));
                tiles = keys.into_iter().map(|k| (target, k)).collect();
                ActionKind::LayerMerge
            }
            LayerCommand::Copy { id } | LayerCommand::Cut { id } if d.doc.layer(id).is_some_and(|l| l.pixels.is_some()) => {
                let l = d.doc.layer(id).expect("checked");
                let read = |g: &TileGrid| {
                    let keys: Vec<TileKey> = g.keys().copied().collect();
                    let data = g.read_tiles(&self.gpu, &keys);
                    keys.into_iter().zip(data).filter_map(|(k, b)| b.map(|b| (k, b))).collect::<Vec<_>>()
                };
                self.clipboard = Some(ClipLayer { props: l.props.clone(), pixels: read(l.pixels.as_ref().expect("checked")), mask: l.mask.as_ref().map(read) });
                if !is_cut {
                    return;
                }
                if let Err(e) = delete_layers(d, &[id]) {
                    return self.error(e);
                }
                ActionKind::LayerDelete
            }
            LayerCommand::Copy { .. } | LayerCommand::Cut { .. } => return,
            LayerCommand::Paste => {
                let Some(clip) = &self.clipboard else { return };
                let above = d.doc.active;
                let index = d.doc.index_of(above).map_or(0, |i| i + 1);
                let id = match d.doc.add_layer(above) {
                    Ok(id) => id,
                    Err(e) => return self.error(e),
                };
                let mut props = clip.props.clone();
                props.clipped = false;
                let _ = d.doc.set_props(id, props);
                let size = d.doc.size;
                let l = d.doc.layer_mut(id).expect("added");
                let grid = l.pixels.as_mut().expect("pixel layer");
                for (k, b) in &clip.pixels {
                    grid.write_tile(&self.gpu, *k, b);
                }
                if let Some(m) = &clip.mask {
                    let mut mask = TileGrid::new(LAYER_FORMAT, size);
                    for (k, b) in m {
                        mask.write_tile(&self.gpu, *k, b);
                    }
                    l.mask = Some(mask);
                }
                tiles = clip.pixels.iter().map(|(k, _)| (id, *k)).chain(clip.mask.iter().flatten().map(|(k, _)| (id.mask(), *k))).collect();
                d.doc.active = id;
                d.undo.push(UndoRecord::AddLayer { id, index, layer: None });
                ActionKind::LayerAdd
            }
            // With groups present, every move keeps group runs intact (a plain index move could
            // drop a layer between a group's contents and its entry).
            LayerCommand::Move { id, to } if d.doc.layers.iter().any(|l| l.kind == crate::doc::LayerKind::Group) => {
                let before = d.doc.arrangement();
                if d.doc.move_tree(id, to).is_err() || d.doc.arrangement() == before {
                    return;
                }
                d.undo.push(UndoRecord::Arrange(before));
                ActionKind::LayerMove
            }
            LayerCommand::Move { id, to } => {
                let Some(from) = d.doc.index_of(id) else { return };
                if d.doc.move_layer(id, to).is_err() || from == to {
                    return;
                }
                let to = d.doc.index_of(id).unwrap_or(to);
                d.undo.push(UndoRecord::MoveLayer { id, from, to });
                ActionKind::LayerMove
            }
            LayerCommand::SetProps { id, props } => match d.doc.set_props(id, props) {
                Ok(old) => {
                    d.undo.push(UndoRecord::Props { id, props: old });
                    ActionKind::LayerProps
                }
                Err(e) => return self.error(e),
            },
            LayerCommand::SetActive { id } => {
                if d.doc.index_of(id).is_some() && d.doc.active != id {
                    d.doc.active = id;
                    d.doc.edit_target = EditTarget::Pixels;
                }
                d.compositor.set_active(d.doc.active);
                return self.emit_layers();
            }
            LayerCommand::Duplicate { id } => {
                let Some(src) = d.doc.layer(id) else { return };
                let mut props = src.props.clone();
                props.name = format!("{} copy", props.name);
                let keys: Vec<TileKey> = src.pixels.as_ref().map(|g| g.keys().copied().collect()).unwrap_or_default();
                let data = src.pixels.as_ref().map(|g| g.read_tiles(&self.gpu, &keys)).unwrap_or_default();
                let strokes = src.vector.clone();
                let index = d.doc.index_of(id).map_or(0, |i| i + 1);
                let new_id = match d.doc.add_layer_kind(id, src.kind) {
                    Ok(n) => n,
                    Err(e) => return self.error(e),
                };
                let _ = d.doc.set_props(new_id, props);
                if let Some(layer) = d.doc.layer_mut(new_id) {
                    layer.vector = strokes.clone();
                    if let Some(v) = &strokes {
                        vector_edits.push((new_id, VectorEdit::Replace(Some(v.clone()))));
                    }
                }
                if let Some(grid) = d.doc.layer_mut(new_id).and_then(|l| l.pixels.as_mut()) {
                    for (k, bytes) in keys.iter().zip(data) {
                        if let Some(b) = bytes {
                            grid.write_tile(&self.gpu, *k, &b);
                        }
                    }
                }
                d.doc.active = new_id;
                d.undo.push(UndoRecord::AddLayer { id: new_id, index, layer: None });
                tiles = keys.into_iter().map(|k| (new_id, k)).collect();
                ActionKind::LayerDuplicate
            }
            LayerCommand::MergeDown { id } => {
                let Some(idx) = d.doc.index_of(id) else { return };
                if idx == 0 || d.doc.layers[idx].pixels.is_none() {
                    return;
                }
                let lower_id = d.doc.layers[idx - 1].id;
                // Only onto a pixel layer in the same group.
                if d.doc.layers[idx - 1].pixels.is_none() || d.doc.layers[idx - 1].parent != d.doc.layers[idx].parent {
                    return;
                }
                let upper = &d.doc.layers[idx];
                // A hidden layer contributes nothing to the merge (it is still removed).
                let opacity = if upper.props.visible { upper.props.opacity } else { 0.0 };
                let mode = upper.props.blend;
                let up_keys: Vec<TileKey> = upper.pixels.as_ref().map(|g| g.keys().copied().collect()).unwrap_or_default();
                let up_data = upper.pixels.as_ref().map(|g| g.read_tiles(&self.gpu, &up_keys)).unwrap_or_default();
                let Some(lower) = d.doc.layer_mut(lower_id).and_then(|l| l.pixels.as_mut()) else { return };
                let before = capture_tiles(&self.gpu, lower, up_keys.iter().copied());
                if opacity > 0.0 {
                    for ((k, up), (_, low)) in up_keys.iter().zip(up_data).zip(before.iter()) {
                        let Some(up) = up else { continue };
                        let mut out = low.clone().unwrap_or_else(|| vec![0u8; up.len()]);
                        merge_tile(&mut out, &up, mode, opacity);
                        lower.write_tile(&self.gpu, *k, &out);
                    }
                }
                let (index, removed) = match d.doc.delete_layer(id) {
                    Ok(r) => r,
                    Err(e) => return self.error(e),
                };
                d.doc.active = lower_id;
                let mut records = vec![UndoRecord::Pixels { layer: lower_id, tiles: before }, UndoRecord::DeleteLayer { index, layer: Some(removed) }];
                records.extend(bake_to_pixels(&mut d.doc, lower_id, &mut vector_edits));
                d.undo.push(UndoRecord::Group(records));
                tiles = up_keys.into_iter().map(|k| (lower_id, k)).collect();
                ActionKind::LayerMerge
            }
            LayerCommand::HideOthers { id } => {
                let current = d.doc.current_frame();
                let others: Vec<LayerId> = d
                    .doc
                    .layers
                    .iter()
                    .filter(|l| l.id != id && current.is_none_or(|f| d.doc.frame_group_of(l.id) == Some(f)))
                    .map(|l| l.id)
                    .collect();
                if others.is_empty() {
                    return;
                }
                let show = others.iter().all(|o| d.doc.layer(*o).is_some_and(|l| !l.props.visible));
                let mut records = Vec::new();
                for o in others {
                    let Some(l) = d.doc.layer(o) else { continue };
                    if l.props.visible == show {
                        continue;
                    }
                    let mut props = l.props.clone();
                    props.visible = show;
                    if let Ok(old) = d.doc.set_props(o, props) {
                        records.push(UndoRecord::Props { id: o, props: old });
                    }
                }
                if records.is_empty() {
                    return;
                }
                d.undo.push(UndoRecord::Group(records));
                ActionKind::LayerProps
            }
            LayerCommand::Group { ids } => {
                let before = d.doc.arrangement();
                if let Err(e) = d.doc.group(&ids) {
                    return self.error(e);
                }
                d.undo.push(UndoRecord::Arrange(before));
                d.compositor.set_active(d.doc.active);
                ActionKind::LayerMove
            }
            LayerCommand::Ungroup { id } => {
                let before = d.doc.arrangement();
                if let Err(e) = d.doc.ungroup(id) {
                    return self.error(e);
                }
                d.undo.push(UndoRecord::Arrange(before));
                ActionKind::LayerMove
            }
            LayerCommand::MoveInto { id, group, index } => {
                // With Motion, the strip's top level is the current frame group.
                let group = group.or(d.doc.current_frame());
                let before = d.doc.arrangement();
                if let Err(e) = d.doc.move_into(id, group, index) {
                    return self.error(e);
                }
                if d.doc.arrangement() == before {
                    return;
                }
                d.undo.push(UndoRecord::Arrange(before));
                ActionKind::LayerMove
            }
            LayerCommand::SetEditTarget(t) => {
                let has_mask = d.doc.layer(d.doc.active).is_some_and(|l| l.mask.is_some());
                d.doc.edit_target = if has_mask { t } else { EditTarget::Pixels };
                return self.emit_layers();
            }
            LayerCommand::CreateMask { id, from_contents } => {
                let Some(layer) = d.doc.layer(id) else { return };
                if layer.mask.is_some() || layer.pixels.is_none() {
                    return;
                }
                let mut mask = TileGrid::new(LAYER_FORMAT, d.doc.size);
                if from_contents {
                    // Hidden = 1 - layer alpha, over the whole canvas.
                    let px = layer.pixels.as_ref().expect("checked");
                    let all: Vec<TileKey> = px.tiles_for_rect(px.canvas_rect()).collect();
                    let data = px.read_tiles(&self.gpu, &all);
                    for (k, bytes) in all.iter().zip(data) {
                        let mut out = vec![255u8; crate::doc::undo::TILE_BYTES];
                        if let Some(b) = bytes {
                            for (o, p) in out.chunks_exact_mut(4).zip(b.chunks_exact(4)) {
                                o.fill(255 - p[3]);
                            }
                        }
                        if out.iter().any(|&v| v != 0) {
                            mask.write_tile(&self.gpu, *k, &out);
                        }
                    }
                }
                tiles = mask.keys().map(|k| (id.mask(), *k)).collect();
                d.doc.layer_mut(id).expect("checked").mask = Some(mask);
                d.undo.push(UndoRecord::Mask { id, mask: None });
                ActionKind::LayerProps
            }
            LayerCommand::DeleteMask { id } => {
                let Some(old) = d.doc.layer_mut(id).and_then(|l| l.mask.take()) else { return };
                if d.doc.active == id {
                    d.doc.edit_target = EditTarget::Pixels;
                }
                d.undo.push(UndoRecord::Mask { id, mask: Some(old) });
                ActionKind::LayerProps
            }
            LayerCommand::ApplyMask { id } => {
                let Some(layer) = d.doc.layer(id) else { return };
                let (Some(mask), Some(px)) = (layer.mask.as_ref(), layer.pixels.as_ref()) else { return };
                let keys: Vec<TileKey> = px.keys().copied().collect();
                let pixels = px.read_tiles(&self.gpu, &keys);
                let hidden = mask.read_tiles(&self.gpu, &keys);
                let before = capture_tiles(&self.gpu, px, keys.iter().copied());
                let enabled = layer.props.mask_enabled;
                let l = d.doc.layer_mut(id).expect("checked");
                let mask = l.mask.take();
                if enabled {
                    let grid = l.pixels.as_mut().expect("checked");
                    for ((k, p), h) in keys.iter().zip(pixels).zip(hidden) {
                        let (Some(mut p), Some(h)) = (p, h) else { continue };
                        for (c, m) in p.chunks_exact_mut(4).zip(h.chunks_exact(4)) {
                            let keep = 255 - m[3] as u32;
                            for v in c.iter_mut() {
                                *v = ((*v as u32 * keep + 127) / 255) as u8;
                            }
                        }
                        grid.write_tile(&self.gpu, *k, &p);
                    }
                }
                if d.doc.active == id {
                    d.doc.edit_target = EditTarget::Pixels;
                }
                let mut records = vec![UndoRecord::Pixels { layer: id, tiles: before }, UndoRecord::Mask { id, mask }];
                records.extend(bake_to_pixels(&mut d.doc, id, &mut vector_edits));
                d.undo.push(UndoRecord::Group(records));
                tiles = keys.into_iter().map(|k| (id, k)).collect();
                ActionKind::LayerProps
            }
            LayerCommand::Clear { id } => {
                let Some(grid) = d.doc.layer_mut(id).and_then(|l| l.pixels.as_mut()) else { return };
                let keys: Vec<TileKey> = grid.keys().copied().collect();
                let before = capture_tiles(&self.gpu, grid, keys.iter().copied());
                grid.clear();
                let old_strokes = d.doc.layer_mut(id).and_then(|l| l.vector.clone());
                let mut records = vec![UndoRecord::Pixels { layer: id, tiles: before }];
                if let Some(strokes) = old_strokes {
                    d.doc.layer_mut(id).expect("checked").vector = Some(Vec::new());
                    records.push(UndoRecord::Vector { id, strokes: Some(strokes) });
                    vector_edits.push((id, VectorEdit::Replace(Some(Vec::new()))));
                }
                d.undo.push(if records.len() == 1 { records.pop().expect("one") } else { UndoRecord::Group(records) });
                d.compositor.invalidate(keys.iter().copied());
                tiles = keys.into_iter().map(|k| (id, k)).collect();
                ActionKind::LayerClear
            }
        };
        if d.doc.motion.is_some() {
            d.doc.focus_current_frame();
        }
        d.compositor.invalidate_all();
        self.journal_with_vectors(action, &tiles, vector_edits);
        self.emit_layers();
        self.emit_undo_state();
    }

    fn undo_redo(&mut self, undo: bool) {
        self.commit_stroke();
        self.commit_vector();
        let changed = {
            let Some(d) = &mut self.doc else { return };
            if undo { d.undo.undo(&mut d.doc, &self.gpu) } else { d.undo.redo(&mut d.doc, &self.gpu) }
        };
        let Some(changed) = changed else { return };
        self.rerasterize_changed(&changed.vectors);
        {
            let Some(d) = &mut self.doc else { return };
            if changed.structure || changed.tiles.is_empty() {
                d.compositor.invalidate_all();
            } else {
                d.compositor.invalidate(changed.tiles.iter().map(|(_, k)| *k));
            }
        }
        let vector_edits: Vec<(LayerId, VectorEdit)> = changed
            .vectors
            .iter()
            .filter_map(|id| self.doc.as_ref().and_then(|d| d.doc.layer(*id)).map(|l| (*id, VectorEdit::Replace(l.vector.clone()))))
            .collect();
        self.journal_with_vectors(if undo { ActionKind::Undo } else { ActionKind::Redo }, &changed.tiles, vector_edits);
        self.emit_layers();
        self.emit_document_info();
        self.emit_undo_state();
    }

    // ---- strokes -------------------------------------------------------------------------

    fn stroke(&mut self, phase: StrokePhase, tool: ToolKind, samples: &[InputSample], predicted: Vec<InputSample>) {
        if phase != StrokePhase::Move {
            log::debug!("stroke {phase:?} {tool:?} first={:?}", samples.first().map(|s| s.pos));
        }
        if let Some(t) = samples.last() {
            self.newest_input_ns = self.newest_input_ns.max(t.time_ns);
        }
        match phase {
            StrokePhase::Down => {
                if self.playing {
                    self.stop_playback();
                }
                self.commit_stroke();
                self.commit_vector();
                self.rejected = false;
                if !self.begin_stroke(tool) {
                    self.rejected = true;
                    return;
                }
                self.add_samples(samples, predicted);
            }
            StrokePhase::Move => {
                if !self.rejected {
                    self.add_samples(samples, predicted);
                }
            }
            StrokePhase::Up => {
                if !self.rejected {
                    // The lift-off event's pressure is unreliable (often 0); the natural end taper
                    // comes from the samples before it.
                    let last = self
                        .stroke
                        .as_ref()
                        .map_or(0.0, |s| s.last_pressure)
                        .max(self.vector.as_ref().map_or(0.0, |v| v.last_pressure));
                    let lifted: Vec<InputSample> = samples.iter().map(|s| InputSample { pressure: last, ..*s }).collect();
                    self.add_samples(&lifted, Vec::new());
                    self.commit_stroke();
                    self.commit_vector();
                }
                self.rejected = false;
            }
            StrokePhase::Cancel => {
                self.renderer.cancel();
                self.predictor.cancel();
                self.vector_live.cancel();
                self.stroke = None;
                self.vector = None;
                self.rejected = false;
            }
        }
    }

    /// Makes `kind` the active layer, adding a new empty layer above the active one when the
    /// active layer is of the other kind (Fresco's automatic layer-kind routing).
    fn ensure_layer(&mut self, kind: LayerKind) -> Option<LayerId> {
        let active = self.doc.as_ref()?.doc.active;
        if self.doc.as_ref().and_then(|d| d.doc.layer(active)).is_some_and(|l| l.kind == kind) {
            return Some(active);
        }
        let id = {
            let d = self.doc.as_mut()?;
            let id = d.doc.add_layer_kind(active, kind).ok()?;
            d.doc.active = id;
            let index = d.doc.index_of(id)?;
            d.undo.push(UndoRecord::AddLayer { id, index, layer: None });
            id
        };
        self.journal(ActionKind::LayerAdd, &[]);
        self.emit_layers();
        self.emit_undo_state();
        Some(id)
    }

    fn begin_stroke(&mut self, tool: ToolKind) -> bool {
        let (active, on_mask, active_kind, preset) = {
            let Some(d) = &self.doc else { return false };
            let active = d.doc.active;
            let on_mask = d.doc.edit_target == EditTarget::Mask && d.doc.layer(active).is_some_and(|l| l.mask.is_some());
            (active, on_mask, d.doc.layer(active).map(|l| l.kind), self.library.get(&self.brush.preset_id))
        };
        let erase = self.eraser || tool == ToolKind::StylusEraser;
        if on_mask {
            return self.begin_pixel_stroke(tool, active, true, preset);
        }
        if preset.vector.is_some() && !erase {
            let Some(layer) = self.ensure_layer(LayerKind::Vector) else { return false };
            return self.begin_vector_stroke(tool, layer, preset, false);
        }
        if erase && active_kind == Some(LayerKind::Vector) {
            return self.begin_vector_stroke(tool, active, preset, true);
        }
        if active_kind == Some(LayerKind::Vector) {
            // A pixel brush on a vector layer draws on a new pixel layer above it.
            let Some(layer) = self.ensure_layer(LayerKind::Pixel) else { return false };
            return self.begin_pixel_stroke(tool, layer, false, preset);
        }
        self.begin_pixel_stroke(tool, active, false, preset)
    }

    fn begin_pixel_stroke(&mut self, tool: ToolKind, layer: LayerId, on_mask: bool, preset: crate::brush::BrushPreset) -> bool {
        let Some(d) = &self.doc else { return false };
        let check = if on_mask { d.doc.can_draw(layer).map(|_| ()) } else { d.doc.can_paint(layer) };
        if let Err(reason) = check {
            self.events.push(Event::StrokeRejected { reason });
            return false;
        }
        let alpha_lock = !on_mask && d.doc.layer(layer).is_some_and(|l| l.props.alpha_lock);
        let erase = self.eraser || tool == ToolKind::StylusEraser;
        // On a mask, painting adds hidden coverage (white, Normal) and erasing removes it.
        let mode = if erase { DabBlend::Erase } else if on_mask { DabBlend::Normal } else { preset.dab_blend };
        let color = if on_mask { [1.0, 1.0, 1.0, 1.0] } else { self.color };
        let params = StrokeParams { size_px: self.brush.size_px, flow: self.brush.flow, opacity: self.brush.opacity, color };
        let target = if on_mask { layer.mask() } else { layer };
        let seed = self.next_seed;
        self.next_seed += 1;
        let spacing_eval = Arc::new(DynamicsEval::new(&preset, &params, seed));
        let settings = StrokeSettings {
            smoothing: self.brush.smoothing,
            spacing_frac: preset.spacing,
            base_diameter: self.brush.size_px,
            fixed_pressure: matches!(tool, ToolKind::Mouse | ToolKind::Finger).then_some(self.fixed_pressure),
        };
        let mut builder = StrokeBuilder::new(settings, &self.lut);
        builder.set_diameter_fn(Arc::new(move |p| spacing_eval.diameter_at(p)));
        let (tip, texture) = Self::tip_and_texture(&preset, self.renderer.atlas());
        self.renderer.begin(&self.gpu, d.doc.size, mode, self.brush.opacity, alpha_lock);
        // Painting (pixels or a mask) stays inside the selection.
        self.renderer.set_clip(&self.gpu, d.doc.selection.as_ref());
        self.vector = None;
        self.stroke = Some(ActiveStroke {
            builder,
            dynamics: DynamicsEval::new(&preset, &params, seed),
            tip,
            texture,
            layer: target,
            predicted: Vec::new(),
            preset,
            params,
            seed,
            last_pressure: 0.0,
        });
        true
    }

    fn begin_vector_stroke(&mut self, tool: ToolKind, layer: LayerId, preset: crate::brush::BrushPreset, eraser: bool) -> bool {
        let Some(d) = &self.doc else { return false };
        if let Err(reason) = d.doc.can_draw(layer) {
            self.events.push(Event::StrokeRejected { reason });
            return false;
        }
        let fixed = matches!(tool, ToolKind::Mouse | ToolKind::Finger).then_some(self.fixed_pressure);
        self.stroke = None;
        if !eraser {
            // Live preview is built incrementally as samples arrive (never rebuilt per frame).
            let opacity = self.brush.opacity * self.color[3];
            self.vector_live.begin(&self.gpu, d.doc.size, DabBlend::Normal, opacity, false);
        }
        self.vector = Some(ActiveVector {
            layer,
            builder: VectorBuilder::new(if eraser { 0.0 } else { self.brush.smoothing }),
            points: Vec::new(),
            preset,
            color: self.color,
            size_px: self.brush.size_px,
            opacity: self.brush.opacity * self.color[3],
            fixed,
            eraser,
            last_pressure: 0.0,
            emitted: 0,
        });
        true
    }

    fn add_samples(&mut self, samples: &[InputSample], predicted: Vec<InputSample>) {
        if self.vector.is_some() {
            let lut = &self.lut;
            let gpu = &self.gpu;
            let live = &mut self.vector_live;
            let vector = self.vector.as_mut().expect("checked");
            for s in samples {
                vector.last_pressure = s.pressure;
                if vector.eraser {
                    vector.points.push(VectorPoint { x: s.pos.x, y: s.pos.y, pressure: 1.0 });
                } else {
                    vector.builder.push(*s, lut, vector.fixed);
                }
            }
            if !vector.eraser {
                let points = vector.builder.points();
                let n = points.len();
                if n > vector.emitted {
                    // Only the new tail of the path goes through the dab pipeline; the previous
                    // preview dabs stay in `vector_live`.
                    let start = vector.emitted.saturating_sub(1);
                    let dabs = vector::preview_dabs(&points[start..], &vector.preset.vector.unwrap_or_default(), vector.size_px, vector.color);
                    live.add_dabs(gpu, &dabs, TipRef::Round { hardness: 1.0 }, None);
                    vector.emitted = n;
                }
            }
            return;
        }
        let Some(s) = &mut self.stroke else { return };
        let mut dabs: Vec<DabParams> = Vec::new();
        for sample in samples {
            s.last_pressure = sample.pressure;
            for p in s.builder.push(*sample) {
                dabs.extend(s.dynamics.eval(&p));
            }
        }
        s.predicted = predicted;
        self.renderer.add_dabs(&self.gpu, &dabs, s.tip, s.texture);
    }

    /// Pen-up (or forced end): finishes the stroke, merges it into its layer, records undo and
    /// journal entries.
    fn commit_stroke(&mut self) {
        // Anything that would commit a stroke (layer edits, undo, saving, a new stroke) also applies
        // a transform in progress first.
        self.commit_transform();
        let Some(mut s) = self.stroke.take() else { return };
        let mut dabs = Vec::new();
        for p in s.builder.finish() {
            dabs.extend(s.dynamics.eval(&p));
        }
        self.renderer.add_dabs(&self.gpu, &dabs, s.tip, s.texture);
        self.predictor.cancel();
        let Some(d) = &mut self.doc else { return self.renderer.cancel() };
        let Some(grid) = d.doc.grid_mut(s.layer) else { return self.renderer.cancel() };
        let touched: Vec<TileKey> = self.renderer.touched_tiles().into_iter().collect();
        log::debug!("stroke committed on {:?}: {} tiles", s.layer, touched.len());
        if touched.is_empty() {
            return;
        }
        let before = capture_tiles(&self.gpu, grid, touched.iter().copied());
        self.renderer.merge_into(&self.gpu, grid);
        d.undo.push(UndoRecord::Pixels { layer: s.layer, tiles: before });
        d.compositor.invalidate_active(touched.iter().copied());
        let tiles: Vec<_> = touched.into_iter().map(|k| (s.layer, k)).collect();
        self.journal(ActionKind::Stroke, &tiles);
        self.emit_undo_state();
    }

    // ---- vector strokes ------------------------------------------------------------------

    /// Finishes a vector stroke or eraser path: changes the layer's stroke list, re-renders its
    /// raster cache, records undo and journals the new stroke data. Only the new stroke is
    /// rasterised for an add, so pen-up cost is constant instead of growing with the layer.
    fn commit_vector(&mut self) {
        let Some(mut v) = self.vector.take() else { return };
        self.vector_live.cancel();
        let Some(d) = &self.doc else { return };
        if d.doc.layer(v.layer).is_none() {
            return;
        }
        if v.eraser {
            if v.points.is_empty() {
                return;
            }
            let (id, after) = {
                let Some(d) = self.doc.as_mut() else { return };
                let Some(l) = d.doc.layer_mut(v.layer) else { return };
                let Some(vec) = l.vector.as_mut() else { return };
                let mut removed = Vec::new();
                let mut i = 0;
                while i < vec.len() {
                    if vector::touched_by(&vec[i], &v.points, v.size_px * 0.5) {
                        removed.push((i, vec.remove(i)));
                    } else {
                        i += 1;
                    }
                }
                if removed.is_empty() {
                    return;
                }
                d.undo.push(UndoRecord::VectorRemove { id: v.layer, removed, applied: true });
                (v.layer, vec.clone())
            };
            self.rasterize_vector(id);
            self.journal_with_vectors(ActionKind::LayerClear, &[], vec![(id, VectorEdit::Replace(Some(after)))]);
            self.emit_undo_state();
            return;
        }
        let points = v.builder.finish(&self.lut, v.fixed);
        if points.is_empty() {
            return;
        }
        let id = self.next_seed;
        self.next_seed += 1;
        let stroke = VectorStroke {
            id,
            brush: v.preset.id.clone(),
            color: v.color,
            size_px: v.size_px,
            opacity: v.opacity,
            points,
            style: v.preset.vector.unwrap_or_default(),
        };
        {
            let Some(d) = self.doc.as_mut() else { return };
            if let Some(l) = d.doc.layer_mut(v.layer) {
                let vector = l.vector.get_or_insert_with(Vec::new);
                vector.push(stroke.clone());
                // A copy for undo (one stroke, not the whole layer history).
                let undo_stroke = vector.last().expect("just pushed").clone();
                d.undo.push(UndoRecord::VectorAdd { id: v.layer, stroke: undo_stroke, present: true });
            }
        }
        self.rasterize_stroke(v.layer, &stroke);
        self.journal_with_vectors(ActionKind::Stroke, &[], vec![(v.layer, VectorEdit::Add(vec![stroke]))]);
        self.emit_undo_state();
    }

    /// Rasterises one new stroke on top of a vector layer's existing cache (constant pen-up cost).
    fn rasterize_stroke(&mut self, layer: LayerId, stroke: &VectorStroke) {
        let Some(d) = self.doc.as_mut() else { return };
        let size = d.doc.size;
        let dabs = vector::dabs(stroke);
        if dabs.is_empty() {
            return;
        }
        let Some(grid) = d.doc.grid_mut(layer) else { return };
        self.renderer.begin(&self.gpu, size, DabBlend::Normal, stroke.opacity, false);
        self.renderer.add_dabs(&self.gpu, &dabs, TipRef::Round { hardness: 1.0 }, None);
        let touched: Vec<TileKey> = self.renderer.touched_tiles().into_iter().collect();
        self.renderer.merge_into(&self.gpu, grid);
        d.compositor.invalidate_active(touched.iter().copied());
    }

    /// Rebuilds a vector layer's raster cache from its stroke list (tile PNGs are only a cache;
    /// the strokes are the editable data).
    fn rasterize_vector(&mut self, layer: LayerId) {
        let Some(d) = self.doc.as_mut() else { return };
        let Some(strokes) = d.doc.layer(layer).and_then(|l| l.vector.clone()) else { return };
        let size = d.doc.size;
        let Some(grid) = d.doc.grid_mut(layer) else { return };
        grid.clear();
        for s in &strokes {
            let dabs = vector::dabs(s);
            if dabs.is_empty() {
                continue;
            }
            self.renderer.begin(&self.gpu, size, DabBlend::Normal, s.opacity, false);
            self.renderer.add_dabs(&self.gpu, &dabs, TipRef::Round { hardness: 1.0 }, None);
            self.renderer.merge_into(&self.gpu, grid);
        }
        if let Some(c) = self.doc.as_mut().map(|d| &mut d.compositor) {
            c.invalidate_all();
        }
    }

    /// Re-renders vector layers an undo/redo returned to their stroke data.
    fn rerasterize_changed(&mut self, ids: &[LayerId]) {
        for id in ids {
            if self.doc.as_ref().and_then(|d| d.doc.layer(*id)).is_some_and(|l| l.vector.is_some()) {
                self.rasterize_vector(*id);
            }
        }
    }

    /// Re-renders every vector layer of `doc` (after journal replay, where strokes were restored
    /// but only the saved raster tiles existed before).
    fn rasterize_document_vectors(&mut self, doc: &mut Document) {
        let size = doc.size;
        let ids: Vec<LayerId> = doc.layers.iter().filter(|l| l.vector.is_some()).map(|l| l.id).collect();
        for id in ids {
            let strokes = doc.layer(id).and_then(|l| l.vector.clone()).unwrap_or_default();
            let mut grid = TileGrid::new(LAYER_FORMAT, size);
            for s in &strokes {
                let dabs = vector::dabs(s);
                if dabs.is_empty() {
                    continue;
                }
                self.renderer.begin(&self.gpu, size, DabBlend::Normal, s.opacity, false);
                self.renderer.add_dabs(&self.gpu, &dabs, TipRef::Round { hardness: 1.0 }, None);
                self.renderer.merge_into(&self.gpu, &mut grid);
            }
            if let Some(l) = doc.layer_mut(id) {
                l.pixels = Some(grid);
            }
        }
    }

    // ---- selection -------------------------------------------------------------------------

    fn selection_command(&mut self, sc: SelectionCommand) {
        self.commit_stroke();
        self.commit_vector();
        if self.doc.is_none() {
            return;
        }
        match sc {
            SelectionCommand::Polygon { points, mode } => {
                let pts: Vec<glam::Vec2> = points.iter().map(|p| glam::Vec2::new(p[0], p[1])).collect();
                self.select_polygon(&pts, mode);
            }
            SelectionCommand::Wand { x, y, tolerance, all_layers, mode } => self.select_wand(x, y, tolerance, all_layers, mode),
            SelectionCommand::Feather { radius } => {
                let Some(d) = &self.doc else { return };
                let Some(full) = self.selection_full() else { return };
                let mut full = full;
                let size = d.doc.size;
                sel::feather(&mut full, size.x, size.y, radius);
                self.select_full(full, SelectionMode::Replace);
            }
            SelectionCommand::All => {
                let Some(d) = &self.doc else { return };
                let s = d.doc.size.as_vec2();
                self.select_polygon(&[glam::Vec2::ZERO, glam::Vec2::new(s.x, 0.0), s, glam::Vec2::new(0.0, s.y)], SelectionMode::Replace);
            }
            SelectionCommand::Deselect => {
                let Some(d) = &mut self.doc else { return };
                if d.doc.selection.is_none() {
                    return;
                }
                let old = d.doc.selection.take();
                d.undo.push(UndoRecord::Selection(old));
                self.after_selection_change();
            }
            SelectionCommand::Invert => {
                let Some(d) = &mut self.doc else { return };
                let mut grid = TileGrid::new(LAYER_FORMAT, d.doc.size);
                let all: Vec<TileKey> = grid.tiles_for_rect(grid.canvas_rect()).collect();
                let old = d.doc.selection.as_ref().map(|g| g.read_tiles(&self.gpu, &all)).unwrap_or_else(|| vec![None; all.len()]);
                for (k, bytes) in all.iter().zip(old) {
                    let mut cov = bytes.map(|b| sel::alpha_of(&b)).unwrap_or_else(|| vec![0; crate::doc::undo::TILE_BYTES / 4]);
                    cov.iter_mut().for_each(|a| *a = 255 - *a);
                    if cov.iter().any(|&a| a != 0) {
                        grid.write_tile(&self.gpu, *k, &sel::to_rgba(&cov));
                    }
                }
                let old = std::mem::replace(&mut d.doc.selection, (grid.tile_count() > 0).then_some(grid));
                d.undo.push(UndoRecord::Selection(old));
                self.after_selection_change();
            }
            SelectionCommand::Clear => self.selection_edit(SelEdit::Clear),
            SelectionCommand::Fill => self.selection_edit(SelEdit::Fill),
            SelectionCommand::Copy => self.selection_edit(SelEdit::Copy),
            SelectionCommand::Cut => self.selection_edit(SelEdit::Cut),
            SelectionCommand::Mask => self.selection_edit(SelEdit::Mask),
        }
    }

    fn select_polygon(&mut self, points: &[glam::Vec2], mode: SelectionMode) {
        let Some(d) = &self.doc else { return };
        let grid = TileGrid::new(LAYER_FORMAT, d.doc.size);
        let shape_rect = {
            let (lo, hi) = points.iter().fold((glam::Vec2::splat(f32::MAX), glam::Vec2::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
            IRect { min: lo.floor().as_ivec2(), max: hi.ceil().as_ivec2() }
        };
        let keys: Vec<TileKey> = if shape_rect.is_empty() { Vec::new() } else { grid.tiles_for_rect(shape_rect).collect() };
        self.apply_shape(keys, |k| sel::rasterize_polygon(points, k), mode);
    }

    /// Magic wand: the connected area around (`x`, `y`) on the active layer or the visible artwork.
    fn select_wand(&mut self, x: f32, y: f32, tolerance: f32, all_layers: bool, mode: SelectionMode) {
        let Some(d) = &self.doc else { return };
        let size = d.doc.size;
        let rgba = if all_layers {
            file::flatten(&d.doc, &self.gpu)
        } else {
            match d.doc.grid(d.doc.active) {
                Some(g) => g.read_rgba8(&self.gpu, IRect { min: IVec2::ZERO, max: size.as_ivec2() }),
                None => return,
            }
        };
        if x < 0.0 || y < 0.0 || x >= size.x as f32 || y >= size.y as f32 {
            return;
        }
        let cov = sel::flood(&rgba, size.x, size.y, x as u32, y as u32, tolerance);
        self.select_full(cov, mode);
    }

    /// The selection as canvas-sized coverage (`None` = nothing selected).
    fn selection_full(&self) -> Option<Vec<u8>> {
        let d = self.doc.as_ref()?;
        let grid = d.doc.selection.as_ref()?;
        let size = d.doc.size;
        let px = grid.read_rgba8(&self.gpu, IRect { min: IVec2::ZERO, max: size.as_ivec2() });
        Some(sel::alpha_of(&px))
    }

    /// Combines canvas-sized coverage with the selection.
    fn select_full(&mut self, full: Vec<u8>, mode: SelectionMode) {
        let Some(d) = &self.doc else { return };
        let size = d.doc.size;
        let grid = TileGrid::new(LAYER_FORMAT, size);
        let keys: Vec<TileKey> = grid.tiles_for_rect(grid.canvas_rect()).collect();
        self.apply_shape(keys, |k| sel::tile_from_full(&full, size.x, size.y, k), mode);
    }

    /// Combines a shape (`shape(tile)` = its coverage there; `keys` = the tiles it can touch) with
    /// the selection as one undo step.
    fn apply_shape(&mut self, mut keys: Vec<TileKey>, shape: impl Fn(TileKey) -> Option<Vec<u8>>, mode: SelectionMode) {
        let Some(d) = &mut self.doc else { return };
        let mut grid = TileGrid::new(LAYER_FORMAT, d.doc.size);
        // Tiles that can change: the shape's, plus (when combining) every existing selection tile.
        if mode != SelectionMode::Replace {
            if let Some(old) = &d.doc.selection {
                keys.extend(old.keys().copied());
            }
        }
        keys.sort();
        keys.dedup();
        let old_data = match (&d.doc.selection, mode) {
            (Some(old), SelectionMode::Add | SelectionMode::Subtract) => old.read_tiles(&self.gpu, &keys),
            _ => vec![None; keys.len()],
        };
        for (k, old) in keys.iter().zip(old_data) {
            let shape = shape(*k);
            let old_cov = old.map(|b| sel::alpha_of(&b));
            let cov = sel::combine(old_cov.as_deref(), shape.as_deref(), mode);
            if cov.iter().any(|&a| a != 0) {
                grid.write_tile(&self.gpu, *k, &sel::to_rgba(&cov));
            }
        }
        let new = (grid.tile_count() > 0).then_some(grid);
        if new.is_none() && d.doc.selection.is_none() {
            return self.emit_selection();
        }
        let old = std::mem::replace(&mut d.doc.selection, new);
        d.undo.push(UndoRecord::Selection(old));
        self.after_selection_change();
    }

    fn after_selection_change(&mut self) {
        self.emit_selection();
        self.emit_undo_state();
    }

    /// Sends the selection outline (traced at a resolution that keeps the work bounded).
    fn emit_selection(&mut self) {
        let Some(d) = &self.doc else { return };
        let Some(grid) = &d.doc.selection else {
            return self.events.push(Event::Selection { active: false, outline: vec![], bounds: [0.0; 4] });
        };
        let keys: Vec<TileKey> = grid.keys().copied().collect();
        let data: std::collections::HashMap<TileKey, Vec<u8>> = keys.iter().copied().zip(grid.read_tiles(&self.gpu, &keys)).filter_map(|(k, b)| b.map(|b| (k, b))).collect();
        let size = d.doc.size;
        let t = crate::gpu::TILE;
        let alpha = |x: u32, y: u32| -> u8 {
            let k = TileKey { x: (x / t) as i32, y: (y / t) as i32 };
            data.get(&k).map_or(0, |b| b[(((y % t) * t + (x % t)) * 4 + 3) as usize])
        };
        let step = (size.max_element() / 1024).max(1);
        let outline = sel::outline(size.x, size.y, step, alpha);
        let (mut lo, mut hi) = (glam::Vec2::splat(f32::MAX), glam::Vec2::splat(f32::MIN));
        for p in outline.iter().flatten() {
            lo = lo.min(glam::Vec2::from(*p));
            hi = hi.max(glam::Vec2::from(*p));
        }
        let bounds = if lo.x <= hi.x { [lo.x, lo.y, hi.x, hi.y] } else { [0.0; 4] };
        self.events.push(Event::Selection { active: true, outline, bounds });
    }

    /// Selection action-bar edits of the active layer.
    fn selection_edit(&mut self, edit: SelEdit) {
        let color = self.color;
        let Some(d) = &mut self.doc else { return };
        let Some(selection) = &d.doc.selection else { return };
        let id = d.doc.active;
        let blocked = match edit {
            SelEdit::Copy => d.doc.layer(id).map_or(true, |l| l.pixels.is_none()),
            SelEdit::Mask => d.doc.layer(id).map_or(true, |l| l.pixels.is_none()),
            _ => d.doc.can_paint(id).is_err(),
        };
        if blocked {
            if let Err(reason) = d.doc.can_paint(id) {
                self.events.push(Event::StrokeRejected { reason });
            }
            return;
        }
        let sel_keys: Vec<TileKey> = selection.keys().copied().collect();
        let sel_data: Vec<Vec<u8>> = selection.read_tiles(&self.gpu, &sel_keys).into_iter().map(|b| b.map(|b| sel::alpha_of(&b)).unwrap_or_default()).collect();
        let mut records = Vec::new();
        let mut tiles: Vec<(LayerId, TileKey)> = Vec::new();
        let mut vector_edits = Vec::new();
        let action;
        match edit {
            SelEdit::Clear | SelEdit::Fill | SelEdit::Cut | SelEdit::Copy => {
                let grid = d.doc.grid(id).expect("checked");
                let px = grid.read_tiles(&self.gpu, &sel_keys);
                // The selected part, for Copy / Cut.
                let mut lifted: Vec<(TileKey, Vec<u8>)> = Vec::new();
                let mut writes: Vec<(TileKey, Option<Vec<u8>>)> = Vec::new();
                for ((k, cov), p) in sel_keys.iter().zip(&sel_data).zip(px) {
                    if cov.is_empty() {
                        continue;
                    }
                    match edit {
                        SelEdit::Copy | SelEdit::Cut => {
                            let Some(p) = &p else { continue };
                            let mut part = p.clone();
                            for (c, &a) in part.chunks_exact_mut(4).zip(cov) {
                                c.iter_mut().for_each(|v| *v = ((*v as u32 * a as u32 + 127) / 255) as u8);
                            }
                            if part.iter().any(|&v| v != 0) {
                                lifted.push((*k, part));
                            }
                            if edit == SelEdit::Cut {
                                let mut rest = p.clone();
                                for (c, &a) in rest.chunks_exact_mut(4).zip(cov) {
                                    c.iter_mut().for_each(|v| *v = ((*v as u32 * (255 - a as u32) + 127) / 255) as u8);
                                }
                                writes.push((*k, rest.iter().any(|&v| v != 0).then_some(rest)));
                            }
                        }
                        SelEdit::Clear => {
                            let Some(p) = &p else { continue };
                            let mut rest = p.clone();
                            for (c, &a) in rest.chunks_exact_mut(4).zip(cov) {
                                c.iter_mut().for_each(|v| *v = ((*v as u32 * (255 - a as u32) + 127) / 255) as u8);
                            }
                            writes.push((*k, rest.iter().any(|&v| v != 0).then_some(rest)));
                        }
                        SelEdit::Fill => {
                            let base = p.unwrap_or_else(|| vec![0; cov.len() * 4]);
                            let mut out = base.clone();
                            let premul = [color[0] * color[3], color[1] * color[3], color[2] * color[3], color[3]];
                            for (o, &a) in out.chunks_exact_mut(4).zip(cov) {
                                let s = a as f32 / 255.0;
                                let src = premul.map(|v| v * s);
                                for i in 0..4 {
                                    let dst = o[i] as f32 / 255.0;
                                    o[i] = ((src[i] + dst * (1.0 - src[3])) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
                                }
                            }
                            writes.push((*k, Some(out)));
                        }
                        SelEdit::Mask => {}
                    }
                }
                if !writes.is_empty() {
                    let keys: Vec<TileKey> = writes.iter().map(|(k, _)| *k).collect();
                    let grid = d.doc.grid(id).expect("checked");
                    let before = capture_tiles(&self.gpu, grid, keys.iter().copied());
                    let grid = d.doc.grid_mut(id).expect("checked");
                    for (k, w) in writes {
                        match w {
                            Some(b) => grid.write_tile(&self.gpu, k, &b),
                            None => {
                                grid.remove(k);
                            }
                        }
                        tiles.push((id, k));
                    }
                    records.push(UndoRecord::Pixels { layer: id, tiles: before });
                    // Editing a vector layer's pixels makes it a pixel layer.
                    records.extend(bake_to_pixels(&mut d.doc, id, &mut vector_edits));
                }
                if matches!(edit, SelEdit::Copy | SelEdit::Cut) {
                    if lifted.is_empty() && records.is_empty() {
                        return;
                    }
                    let index = d.doc.index_of(id).map_or(0, |i| i + 1);
                    let new_id = match d.doc.add_layer(id) {
                        Ok(n) => n,
                        Err(e) => return self.error(e),
                    };
                    let grid = d.doc.grid_mut(new_id).expect("pixel layer");
                    for (k, b) in &lifted {
                        grid.write_tile(&self.gpu, *k, b);
                        tiles.push((new_id, *k));
                    }
                    d.doc.active = new_id;
                    records.push(UndoRecord::AddLayer { id: new_id, index, layer: None });
                    action = ActionKind::LayerAdd;
                } else {
                    if records.is_empty() {
                        return;
                    }
                    action = if edit == SelEdit::Fill { ActionKind::Stroke } else { ActionKind::LayerClear };
                }
            }
            SelEdit::Mask => {
                // Hidden = 1 − selected, over the whole canvas.
                let size = d.doc.size;
                let mut mask = TileGrid::new(LAYER_FORMAT, size);
                let all: Vec<TileKey> = mask.tiles_for_rect(mask.canvas_rect()).collect();
                for k in &all {
                    let cov = sel_keys.iter().position(|s| s == k).map(|i| &sel_data[i]);
                    let hidden: Vec<u8> = match cov {
                        Some(c) if !c.is_empty() => c.iter().map(|a| 255 - a).collect(),
                        _ => vec![255; crate::doc::undo::TILE_BYTES / 4],
                    };
                    if hidden.iter().any(|&a| a != 0) {
                        mask.write_tile(&self.gpu, *k, &sel::to_rgba(&hidden));
                        tiles.push((id.mask(), *k));
                    }
                }
                let old = d.doc.layer_mut(id).expect("checked").mask.replace(mask);
                if let Some(l) = d.doc.layer_mut(id) {
                    l.props.mask_enabled = true;
                }
                records.push(UndoRecord::Mask { id, mask: old });
                action = ActionKind::LayerProps;
            }
        }
        d.undo.push(UndoRecord::Group(records));
        d.compositor.invalidate_all();
        self.journal_with_vectors(action, &tiles, vector_edits);
        self.emit_layers();
        self.emit_undo_state();
    }

    // ---- move & transform ------------------------------------------------------------------

    fn transform_command(&mut self, tc: TransformCommand) {
        match tc {
            TransformCommand::Begin => self.begin_transform(),
            TransformCommand::Update { matrix: [a, b, c, d, e, f] } => {
                let m = Affine2::from_cols_array(&[a, d, b, e, c, f]);
                if m.is_finite() {
                    self.update_transform(m);
                }
            }
            TransformCommand::Commit => self.commit_transform(),
            TransformCommand::Cancel => self.cancel_transform(),
        }
    }

    fn begin_transform(&mut self) {
        self.commit_stroke(); // also commits a transform already in progress
        self.commit_vector();
        let Some(d) = &mut self.doc else { return };
        let layer = d.doc.active;
        match d.doc.can_draw(layer) {
            Ok(LayerKind::Pixel) | Ok(LayerKind::Vector) => {}
            Ok(_) | Err(crate::doc::PaintBlock::NotPixel) => {
                self.events.push(Event::Error("Select a layer to transform".into()));
                return self.events.push(Event::Transform { active: false, bounds: [0.0; 4] });
            }
            Err(reason) => {
                self.events.push(Event::StrokeRejected { reason });
                return self.events.push(Event::Transform { active: false, bounds: [0.0; 4] });
            }
        }
        let pipeline = self.transform_pipeline.get_or_insert_with(|| TransformPipeline::new(&self.gpu, LAYER_FORMAT));
        // With a selection on a pixel layer only the selected pixels move (Fresco's selection bar
        // Transform); vector layers always transform whole strokes.
        let is_pixel = d.doc.layer(layer).is_some_and(|l| l.kind == LayerKind::Pixel);
        if is_pixel && d.doc.selection.is_some() {
            let Some((lifted, rest)) = split_by_selection(&self.gpu, &d.doc, layer) else {
                self.events.push(Event::Error("Nothing selected on this layer".into()));
                return self.events.push(Event::Transform { active: false, bounds: [0.0; 4] });
            };
            let Some(bounds) = content_bounds(&self.gpu, &lifted) else {
                self.events.push(Event::Error("Nothing selected on this layer".into()));
                return self.events.push(Event::Transform { active: false, bounds: [0.0; 4] });
            };
            let image = SourceImage::from_grid(&self.gpu, &lifted);
            let size = d.doc.size;
            let grid = d.doc.grid_mut(layer).expect("pixel layer");
            let original = std::mem::replace(grid, TileGrid::new(LAYER_FORMAT, size));
            if let Some(img) = &image {
                pipeline.render_onto(&self.gpu, img, Affine2::IDENTITY, grid, Some(&rest));
            }
            let sel_grid = d.doc.selection.take().expect("checked");
            let sel_image = SourceImage::from_grid(&self.gpu, &sel_grid);
            // The selection is re-rendered from its source on commit; meanwhile keep it in place.
            let mut live_sel = TileGrid::new(LAYER_FORMAT, size);
            if let Some(img) = &sel_image {
                pipeline.render(&self.gpu, img, Affine2::IDENTITY, &mut live_sel);
            }
            d.doc.selection = Some(live_sel);
            self.transform = Some(ActiveTransform {
                layer,
                sources: vec![(layer, original, image)],
                strokes: None,
                matrix: Affine2::IDENTITY,
                rest: Some(rest),
                selection: Some((sel_grid, sel_image)),
            });
            d.compositor.invalidate_all();
            let r = bounds;
            return self.events.push(Event::Transform { active: true, bounds: [r.min.x as f32, r.min.y as f32, r.max.x as f32, r.max.y as f32] });
        }
        let bounds = d.doc.grid(layer).and_then(|g| content_bounds(&self.gpu, g));
        let Some(bounds) = bounds else {
            self.events.push(Event::Error("This layer is empty".into()));
            return self.events.push(Event::Transform { active: false, bounds: [0.0; 4] });
        };
        let mut sources = Vec::new();
        let has_mask = d.doc.layer(layer).is_some_and(|l| l.mask.is_some());
        let ids: Vec<LayerId> = if has_mask { vec![layer, layer.mask()] } else { vec![layer] };
        for id in ids {
            let Some(grid) = d.doc.grid_mut(id) else { continue };
            let size = grid.canvas();
            let original = std::mem::replace(grid, TileGrid::new(LAYER_FORMAT, size));
            let image = SourceImage::from_grid(&self.gpu, &original);
            if let Some(img) = &image {
                pipeline.render(&self.gpu, img, Affine2::IDENTITY, grid);
            }
            sources.push((id, original, image));
        }
        let strokes = d.doc.layer(layer).and_then(|l| l.vector.clone());
        self.transform = Some(ActiveTransform { layer, sources, strokes, matrix: Affine2::IDENTITY, rest: None, selection: None });
        d.compositor.invalidate_all();
        let r = bounds;
        self.events.push(Event::Transform { active: true, bounds: [r.min.x as f32, r.min.y as f32, r.max.x as f32, r.max.y as f32] });
    }

    fn update_transform(&mut self, m: Affine2) {
        let (Some(t), Some(d), Some(pipeline)) = (&mut self.transform, &mut self.doc, &self.transform_pipeline) else { return };
        t.matrix = m;
        let mut dirty: Vec<TileKey> = Vec::new();
        for (id, _, image) in &t.sources {
            let Some(grid) = d.doc.grid_mut(*id) else { continue };
            dirty.extend(grid.keys().copied());
            if let Some(img) = image {
                dirty.extend(pipeline.render_onto(&self.gpu, img, m, grid, t.rest.as_ref()));
            } else {
                grid.clear();
            }
        }
        d.compositor.invalidate_active(dirty);
    }

    /// Applies the transform in progress as one undo step (an untouched transform just ends).
    fn commit_transform(&mut self) {
        let Some(t) = self.transform.take() else { return };
        let identity = t.matrix.abs_diff_eq(Affine2::IDENTITY, 1e-4);
        if identity {
            self.restore_transform_sources(t);
            self.events.push(Event::Transform { active: false, bounds: [0.0; 4] });
            return;
        }
        let Some(d) = &mut self.doc else { return };
        let mut records = Vec::new();
        let mut tiles: Vec<(LayerId, TileKey)> = Vec::new();
        if let Some((original_sel, image)) = t.selection {
            // The selection moves with the pixels it selected.
            let mut moved = TileGrid::new(LAYER_FORMAT, d.doc.size);
            if let (Some(img), Some(pipeline)) = (&image, &self.transform_pipeline) {
                pipeline.render(&self.gpu, img, t.matrix, &mut moved);
            }
            d.doc.selection = (moved.tile_count() > 0).then_some(moved);
            records.push(UndoRecord::Selection(Some(original_sel)));
        }
        for (id, original, _) in t.sources {
            if let Some(grid) = d.doc.grid(id) {
                tiles.extend(grid.keys().map(|k| (id, *k)));
            }
            tiles.extend(original.keys().map(|k| (id, *k)));
            records.push(UndoRecord::Grid { id, grid: original });
        }
        let mut vector_edits = Vec::new();
        if let Some(old) = t.strokes {
            // Vector layers transform their curves (and re-render crisp) instead of the raster.
            let m = t.matrix;
            let scale = m.matrix2.determinant().abs().sqrt();
            let moved: Vec<VectorStroke> = old
                .iter()
                .map(|s| {
                    let mut s = s.clone();
                    for p in &mut s.points {
                        let q = m.transform_point2(glam::Vec2::new(p.x, p.y));
                        p.x = q.x;
                        p.y = q.y;
                    }
                    s.size_px *= scale;
                    s
                })
                .collect();
            if let Some(l) = d.doc.layer_mut(t.layer) {
                l.vector = Some(moved.clone());
            }
            records.push(UndoRecord::Vector { id: t.layer, strokes: Some(old) });
            vector_edits.push((t.layer, VectorEdit::Replace(Some(moved))));
        }
        tiles.sort_by_key(|(id, k)| (id.0, *k));
        tiles.dedup();
        d.undo.push(UndoRecord::Group(records));
        if !vector_edits.is_empty() {
            self.rasterize_vector(t.layer);
            if let Some(grid) = self.doc.as_ref().and_then(|d| d.doc.grid(t.layer)) {
                tiles.extend(grid.keys().map(|k| (t.layer, *k)));
                tiles.sort_by_key(|(id, k)| (id.0, *k));
                tiles.dedup();
            }
        }
        if let Some(d) = &mut self.doc {
            d.compositor.invalidate_all();
        }
        self.journal_with_vectors(ActionKind::LayerProps, &tiles, vector_edits);
        self.events.push(Event::Transform { active: false, bounds: [0.0; 4] });
        self.emit_selection();
        self.emit_undo_state();
    }

    fn cancel_transform(&mut self) {
        let Some(t) = self.transform.take() else { return };
        self.restore_transform_sources(t);
        self.events.push(Event::Transform { active: false, bounds: [0.0; 4] });
    }

    fn restore_transform_sources(&mut self, t: ActiveTransform) {
        let Some(d) = &mut self.doc else { return };
        if let Some((original_sel, _)) = t.selection {
            d.doc.selection = Some(original_sel);
        }
        for (id, original, _) in t.sources {
            if let Some(grid) = d.doc.grid_mut(id) {
                *grid = original;
            }
        }
        d.compositor.invalidate_all();
    }

    // ---- motion --------------------------------------------------------------------------

    fn motion_command(&mut self, mc: MotionCommand) {
        match mc {
            MotionCommand::RequestState => self.emit_motion(),
            MotionCommand::Enable => self.enable_motion(),
            MotionCommand::Disable => {
                if let Some(m) = self.doc.as_mut().and_then(|d| d.doc.motion.as_mut()) {
                    m.enabled = false;
                }
                self.stop_playback();
                self.invalidate_composite();
                self.journal(ActionKind::LayerProps, &[]);
            }
            MotionCommand::AddFrame => self.add_frame(),
            MotionCommand::DuplicateFrame => self.duplicate_frame(),
            MotionCommand::DeleteFrame { index } => self.delete_frame(index),
            MotionCommand::SelectFrame { index } => self.select_frame(index),
            MotionCommand::MoveFrame { from, to } => self.move_frame(from, to),
            MotionCommand::Play => {
                if self.doc.as_ref().is_some_and(|d| d.doc.motion.as_ref().is_some_and(|m| m.enabled)) {
                    // Once from the last frame starts over.
                    let restart = self.doc.as_ref().and_then(|d| d.doc.motion.as_ref()).is_some_and(|m| m.playback == Playback::Once && m.current + 1 >= m.frames.len());
                    if restart {
                        if let Some(d) = &mut self.doc {
                            if d.doc.select_frame(0).is_ok() {
                                d.compositor.invalidate_all();
                            }
                        }
                    }
                    self.playing = true;
                    self.frame_started = Instant::now();
                    self.bounce_dir = 1;
                    self.emit_motion();
                }
            }
            MotionCommand::Pause => self.stop_playback(),
            MotionCommand::SetSettings { fps, playback, onion_skin, onion_frames, onion_opacity, timeline } => {
                let changed = {
                    let Some(d) = &mut self.doc else { return };
                    let Some(m) = &mut d.doc.motion else { return };
                    if let Some(v) = fps {
                        m.fps = v.clamp(1, 60);
                    }
                    if let Some(v) = playback {
                        m.playback = v;
                    }
                    if let Some(v) = onion_skin {
                        m.onion_skin = v;
                    }
                    if let Some(v) = onion_frames {
                        m.onion_frames = v.clamp(1, 5);
                    }
                    if let Some(v) = onion_opacity {
                        m.onion_opacity = v.clamp(0.0, 1.0);
                    }
                    if let Some(v) = timeline {
                        m.timeline = v;
                    }
                    true
                };
                if changed {
                    self.invalidate_composite();
                    self.journal(ActionKind::LayerProps, &[]);
                    self.emit_motion();
                }
            }
            MotionCommand::RequestFrameThumbnail { index, max } => self.frame_thumbnail(index, max),
        }
    }

    fn invalidate_composite(&mut self) {
        if let Some(d) = self.doc.as_mut() {
            d.compositor.invalidate_all();
        }
    }

    /// Turns Motion on; the first time, today's layers become Frame 1.
    fn enable_motion(&mut self) {
        self.commit_stroke();
        self.commit_vector();
        let outcome = {
            let Some(d) = &mut self.doc else { return };
            match &mut d.doc.motion {
                Some(m) => {
                    m.enabled = true;
                    Ok(())
                }
                None => {
                    let top = d.doc.children(None);
                    if top.is_empty() {
                        return;
                    }
                    let before = d.doc.arrangement();
                    let previous_active = d.doc.active;
                    match d.doc.group(&top) {
                        Ok(gid) => {
                            if let Some(l) = d.doc.layer_mut(gid) {
                                l.props.name = "Frame 1".into();
                            }
                            let mut motion = Motion::default();
                            motion.enabled = true;
                            motion.frames = vec![gid];
                            motion.current = 0;
                            d.doc.motion = Some(motion);
                            d.doc.active = previous_active;
                            d.doc.focus_current_frame();
                            d.undo.push(UndoRecord::Group(vec![
                                UndoRecord::Motion { motion: None },
                                UndoRecord::Arrange(before),
                            ]));
                            Ok(())
                        }
                        Err(e) => Err(e),
                    }
                }
            }
        };
        match outcome {
            Ok(()) => {}
            Err(e) => return self.error(e),
        }
        self.invalidate_composite();
        self.journal(ActionKind::LayerProps, &[]);
        self.emit_layers();
        self.emit_motion();
        self.emit_undo_state();
    }

    fn add_frame(&mut self) {
        self.commit_stroke();
        self.commit_vector();
        let Some(before) = self.doc.as_ref().and_then(|d| d.doc.motion.clone()) else { return };
        let index = before.current;
        let added = {
            let Some(d) = &mut self.doc else { return };
            d.doc.add_frame(index).map(|gid| (gid, d.doc.subtree_range(gid).map_or(0, |r| r.start)))
        };
        let (gid, at) = match added {
            Ok(v) => v,
            Err(e) => return self.error(e),
        };
        {
            let Some(d) = &mut self.doc else { return };
            d.undo.push(UndoRecord::Group(vec![
                UndoRecord::Motion { motion: Some(before) },
                UndoRecord::Frame { id: gid, index: at, layers: None },
            ]));
        }
        self.invalidate_composite();
        self.journal(ActionKind::LayerProps, &[]);
        self.emit_layers();
        self.emit_motion();
        self.emit_undo_state();
    }

    /// Copies the current frame (all its layers, pixels, masks and vector strokes) after it.
    fn duplicate_frame(&mut self) {
        self.commit_stroke();
        self.commit_vector();
        let Some(before) = self.doc.as_ref().and_then(|d| d.doc.motion.clone()) else { return };
        let index = before.current;
        let Some(d) = &mut self.doc else { return };
        let Some(frame) = before.frames.get(index).copied() else { return };
        let Some(range) = d.doc.subtree_range(frame) else { return };
        let size = d.doc.size;
        let gid = LayerId(d.doc.alloc_id());
        let mut ids = std::collections::HashMap::new();
        let source_ids: Vec<LayerId> = d.doc.layers[range.clone()].iter().map(|l| l.id).collect();
        for id in source_ids {
            ids.insert(id, LayerId(d.doc.alloc_id()));
        }
        ids.insert(frame, gid);
        let mut copies: Vec<Layer> = Vec::with_capacity(range.len());
        let mut tiles: Vec<(LayerId, TileKey)> = Vec::new();
        let mut vectors: Vec<(LayerId, VectorEdit)> = Vec::new();
        for src in &d.doc.layers[range.clone()] {
            let new_id = ids[&src.id];
            let parent = src.parent.and_then(|p| ids.get(&p).copied());
            let mut props = src.props.clone();
            if src.id == frame {
                props.name = format!("Frame {}", before.frames.len() + 1);
            }
            let mut layer = Layer {
                id: new_id,
                kind: src.kind,
                props,
                pixels: src.pixels.as_ref().map(|_| TileGrid::new(LAYER_FORMAT, size)),
                mask: src.mask.as_ref().map(|_| TileGrid::new(LAYER_FORMAT, size)),
                parent,
                vector: src.vector.clone(),
            };
            if let (Some(g), Some(dst)) = (&src.pixels, &mut layer.pixels) {
                let keys: Vec<TileKey> = g.keys().copied().collect();
                let data = g.read_tiles(&self.gpu, &keys);
                for (k, b) in keys.iter().zip(data) {
                    if let Some(b) = b {
                        dst.write_tile(&self.gpu, *k, &b);
                        tiles.push((new_id, *k));
                    }
                }
            }
            if let (Some(m), Some(dst)) = (&src.mask, &mut layer.mask) {
                let keys: Vec<TileKey> = m.keys().copied().collect();
                let data = m.read_tiles(&self.gpu, &keys);
                for (k, b) in keys.iter().zip(data) {
                    if let Some(b) = b {
                        dst.write_tile(&self.gpu, *k, &b);
                        tiles.push((new_id.mask(), *k));
                    }
                }
            }
            if let Some(v) = &layer.vector {
                vectors.push((new_id, VectorEdit::Replace(Some(v.clone()))));
            }
            copies.push(layer);
        }
        let active = copies.iter().rev().find(|l| l.kind != LayerKind::Group).map_or(gid, |l| l.id);
        let at = range.end;
        d.doc.attach_subtree(at, copies);
        if let Some(m) = &mut d.doc.motion {
            m.frames.insert(index + 1, gid);
            m.current = index + 1;
        }
        d.doc.active = active;
        d.doc.edit_target = EditTarget::Pixels;
        d.undo.push(UndoRecord::Group(vec![
            UndoRecord::Motion { motion: Some(before) },
            UndoRecord::Frame { id: gid, index: at, layers: None },
        ]));
        d.compositor.invalidate_all();
        self.journal_with_vectors(ActionKind::LayerProps, &tiles, vectors);
        self.emit_layers();
        self.emit_motion();
        self.emit_undo_state();
    }

    fn delete_frame(&mut self, index: usize) {
        self.commit_stroke();
        self.commit_vector();
        let Some(before) = self.doc.as_ref().and_then(|d| d.doc.motion.clone()) else { return };
        if before.frames.len() <= 1 {
            return;
        }
        let idx = index.min(before.frames.len() - 1);
        let gid = before.frames[idx];
        let detached = {
            let Some(d) = &mut self.doc else { return };
            d.doc.detach_subtree(gid)
        };
        let (at, layers) = match detached {
            Ok(v) => v,
            Err(e) => return self.error(e),
        };
        let old_current = before.current;
        {
            let Some(d) = &mut self.doc else { return };
            if let Some(m) = &mut d.doc.motion {
                m.frames.remove(idx);
                m.current = if idx < old_current { old_current - 1 } else { old_current.min(m.frames.len() - 1) };
            }
            d.doc.focus_current_frame();
            d.undo.push(UndoRecord::Group(vec![
                UndoRecord::Motion { motion: Some(before) },
                UndoRecord::Frame { id: gid, index: at, layers: Some(layers) },
            ]));
            d.compositor.invalidate_all();
        }
        self.journal(ActionKind::LayerProps, &[]);
        self.emit_layers();
        self.emit_motion();
        self.emit_undo_state();
    }

    fn select_frame(&mut self, index: usize) {
        let changed = {
            let Some(d) = &mut self.doc else { return };
            let Some(m) = &d.doc.motion else { return };
            if index >= m.frames.len() || index == m.current {
                false
            } else {
                d.doc.select_frame(index).is_ok() && {
                    d.compositor.invalidate_all();
                    true
                }
            }
        };
        if changed {
            self.playing = false;
            self.emit_layers();
            self.emit_motion();
        }
    }

    fn move_frame(&mut self, from: usize, to: usize) {
        self.commit_stroke();
        self.commit_vector();
        let Some(before) = self.doc.as_ref().and_then(|d| d.doc.motion.clone()) else { return };
        let n = before.frames.len();
        if from >= n || to >= n || from == to {
            return;
        }
        let mut order = before.frames.clone();
        let moved = order.remove(from);
        order.insert(to, moved);
        let old_current = before.current;
        let current_frame = before.frames[old_current];
        let new_current = order.iter().position(|f| *f == current_frame).unwrap_or(0);
        let Some(d) = &mut self.doc else { return };
        let arrangement = d.doc.arrangement();
        let start = d.doc.subtree_range(before.frames[0]).map_or(0, |r| r.start);
        let mut runs: Vec<(LayerId, Vec<Layer>)> = Vec::new();
        for f in &before.frames {
            if let Ok((_, run)) = d.doc.detach_subtree(*f) {
                runs.push((*f, run));
            }
        }
        let mut at = start;
        for f in &order {
            if let Some(pos) = runs.iter().position(|(id, _)| id == f) {
                let (_, run) = runs.remove(pos);
                let len = run.len();
                d.doc.attach_subtree(at, run);
                at += len;
            }
        }
        if let Some(m) = &mut d.doc.motion {
            m.frames = order;
            m.current = new_current;
        }
        d.undo.push(UndoRecord::Group(vec![
            UndoRecord::Motion { motion: Some(before) },
            UndoRecord::Arrange(arrangement),
        ]));
        d.compositor.invalidate_all();
        self.journal(ActionKind::LayerProps, &[]);
        self.emit_layers();
        self.emit_motion();
        self.emit_undo_state();
    }

    /// Advances playback by one frame when its time is up (called each rendered frame).
    fn advance_playback(&mut self) {
        if !self.playing {
            return;
        }
        let Some(d) = &self.doc else { return };
        let Some(m) = &d.doc.motion else {
            self.playing = false;
            return;
        };
        if !m.enabled || m.frames.len() <= 1 {
            return;
        }
        let interval = 1.0 / m.fps.max(1) as f32;
        if self.frame_started.elapsed().as_secs_f32() < interval {
            return;
        }
        self.frame_started = Instant::now();
        let n = m.frames.len() as i64;
        let mut next = m.current as i64 + self.bounce_dir as i64;
        match m.playback {
            Playback::Loop => next = next.rem_euclid(n),
            Playback::Once => {
                if next >= n {
                    return self.stop_playback();
                }
                if next < 0 {
                    next = 0;
                }
            }
            Playback::Bounce => {
                if next < 0 {
                    next = 0;
                    self.bounce_dir = 1;
                } else if next >= n {
                    next = n - 1;
                    self.bounce_dir = -1;
                }
            }
        }
        let next = next.clamp(0, n - 1) as usize;
        if next == m.current {
            return;
        }
        if let Some(d) = &mut self.doc {
            if d.doc.select_frame(next).is_ok() {
                d.compositor.invalidate_all();
            }
        }
        // The layer list is sent once playback stops (sending it every played frame makes the UI
        // rebuild the strip and re-request thumbnails at the frame rate).
        self.emit_motion();
    }

    /// Stops playback and sends the layer list of the frame it stopped on.
    fn stop_playback(&mut self) {
        let was = self.playing;
        self.playing = false;
        if was {
            self.emit_layers();
        }
        self.emit_motion();
    }

    /// PNG of one frame's composited artwork for the timeline strip.
    fn frame_thumbnail(&mut self, index: usize, max: u32) {
        let Some(d) = &mut self.doc else { return };
        let Some(frame) = d.doc.motion.as_ref().and_then(|m| m.frames.get(index).copied()) else { return };
        let views = d.doc.frame_views(&[(frame, 1.0)]);
        let size = d.doc.size;
        d.compositor.render(&self.gpu, &views, &[], false);
        let mut px = read_texture_rgba8(&self.gpu, d.compositor.texture(), IRect { min: IVec2::ZERO, max: size.as_ivec2() });
        d.compositor.invalidate_all();
        unpremultiply(&mut px);
        let Some(img) = image::RgbaImage::from_raw(size.x, size.y, px) else { return };
        let scale = (max.max(1) as f32 / size.max_element() as f32).min(1.0);
        let (w, h) = (((size.x as f32 * scale) as u32).max(1), ((size.y as f32 * scale) as u32).max(1));
        let t = image::imageops::thumbnail(&img, w, h);
        let mut png = Vec::new();
        if image::DynamicImage::ImageRgba8(t).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).is_ok() {
            self.events.push(Event::Thumbnail { layer: frame, png });
        }
    }

    // ---- frames --------------------------------------------------------------------------

    fn frame(&mut self, vsync_ns: i64) {
        let started = Instant::now();
        self.advance_playback();
        let Some(d) = &mut self.doc else { return };
        // Predicted tail: a throwaway stroke buffer redrawn every frame.
        self.predictor.cancel();
        if let Some(s) = &self.stroke {
            if !s.predicted.is_empty() {
                let mut eval = DynamicsEval::new(&s.preset, &s.params, s.seed ^ 0x9E37_79B9_7F4A_7C15);
                let dabs: Vec<DabParams> = s.builder.predict(&s.predicted).iter().flat_map(|p| eval.eval(p)).collect();
                self.predictor.begin(&self.gpu, d.doc.size, self.renderer.mode(), self.renderer.opacity(), self.renderer.alpha_lock());
                self.predictor.share_clip(&self.renderer);
                self.predictor.add_dabs(&self.gpu, &dabs, s.tip, s.texture);
            }
        }
        d.compositor.set_active(d.doc.active);
        let onion = d.doc.motion.clone().filter(|m| m.enabled && m.onion_skin && !self.playing);
        let views: Vec<LayerView> = match onion {
            Some(m) => d.doc.onion_views(m.onion_frames, m.onion_frames, m.onion_opacity),
            None => d.doc.layer_views(),
        };
        let mut live: Vec<&StrokeRenderer> = Vec::new();
        if let Some(v) = &self.vector {
            // The live buffer was appended to as the stroke grew; no per-frame path rebuild.
            if !v.eraser {
                live.push(&self.vector_live);
            }
        } else if self.stroke.is_some() {
            live.push(&self.renderer);
            live.push(&self.predictor);
        }
        let on_mask = self.stroke.as_ref().is_some_and(|s| s.layer.is_mask());
        d.compositor.render(&self.gpu, &views, &live, on_mask);
        let bg = d.doc.background;
        let background = Background::Color([bg[0] * bg[3], bg[1] * bg[3], bg[2] * bg[3], bg[3]]);

        let gpu = self.gpu.clone();
        let (Some(target), Some(viewport)) = (self.target.as_ref(), self.viewport()) else { return };
        let format = match target {
            Target::Offscreen { .. } => wgpu::TextureFormat::Rgba8Unorm,
            Target::Surface { config, .. } => config.format.remove_srgb_suffix(),
        };
        if self.view_renderer.as_ref().map(|(f, _)| *f) != Some(format) {
            self.view_renderer = Some((format, ViewRenderer::new(&gpu, format)));
        }
        let vr = &mut self.view_renderer.as_mut().expect("created above").1;
        let compositor = &self.doc.as_ref().expect("checked above").compositor;
        match target {
            Target::Offscreen { texture, size, frame } => {
                vr.draw(&gpu, &texture.create_view(&Default::default()), viewport, compositor, &self.view, background, CANVAS_SURROUND);
                let rgba = read_texture_rgba8(&gpu, texture, IRect { min: IVec2::ZERO, max: size.as_ivec2() });
                let argb = rgba.chunks_exact(4).map(|p| (p[3] as u32) << 24 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32).collect();
                *frame.lock().expect("frame lock") = Some(argb);
            }
            Target::Surface { surface, config } => {
                let tex = match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
                    other => {
                        log::warn!("no surface texture: {}", match other { wgpu::CurrentSurfaceTexture::Timeout => "timeout", _ => "lost/outdated/occluded" });
                        surface.configure(&gpu.device, config);
                        return;
                    }
                };
                let view = tex.texture.create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() });
                vr.draw(&gpu, &view, viewport, compositor, &self.view, background, CANVAS_SURROUND);
                gpu.queue.present(tex);
            }
        }
        let frame_ms = started.elapsed().as_secs_f32() * 1000.0;
        let input_ms = if self.newest_input_ns > 0 { (vsync_ns - self.newest_input_ns) as f32 / 1e6 + frame_ms } else { 0.0 };
        self.events.push(Event::FrameStats { input_to_present_ms: input_ms.max(0.0), frame_ms });
    }
}

/// Straight alpha from premultiplied RGBA8, in place (for PNG output).
fn unpremultiply(px: &mut [u8]) {
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

/// Blends premultiplied RGBA8 `src` onto `dst` in place with the compositor's formula.
fn merge_tile(dst: &mut [u8], src: &[u8], mode: BlendMode, opacity: f32) {
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let to = |p: &[u8]| [p[0], p[1], p[2], p[3]].map(|v| v as f32 / 255.0);
        let r = blend_reference(mode, to(d), to(s), opacity);
        for i in 0..4 {
            d[i] = (r[i] * 255.0).round() as u8;
        }
    }
}

/// A copied layer, as CPU tiles so it outlives the document it came from.
struct ClipLayer {
    props: crate::doc::LayerProps,
    pixels: Vec<(TileKey, Vec<u8>)>,
    mask: Option<Vec<(TileKey, Vec<u8>)>>,
}

/// Deletes `ids` (groups with their contents) as one undo step; at least one pixel layer remains.
/// Splits `layer`'s pixels by the selection: (selected part, the rest). `None` when nothing on the
/// layer is selected.
fn split_by_selection(gpu: &GpuContext, doc: &Document, layer: LayerId) -> Option<(TileGrid, TileGrid)> {
    let grid = doc.grid(layer)?;
    let selection = doc.selection.as_ref()?;
    let keys: Vec<TileKey> = grid.keys().copied().collect();
    let px = grid.read_tiles(gpu, &keys);
    let cov = selection.read_tiles(gpu, &keys);
    let mut lifted = TileGrid::new(LAYER_FORMAT, doc.size);
    let mut rest = TileGrid::new(LAYER_FORMAT, doc.size);
    for ((k, p), c) in keys.iter().zip(px).zip(cov) {
        let Some(p) = p else { continue };
        let Some(c) = c else {
            rest.write_tile(gpu, *k, &p);
            continue;
        };
        let mut a = p.clone();
        let mut b = p;
        for ((x, y), s) in a.chunks_exact_mut(4).zip(b.chunks_exact_mut(4)).zip(c.chunks_exact(4)) {
            let s = s[3] as u32;
            for i in 0..4 {
                let v = x[i] as u32;
                x[i] = ((v * s + 127) / 255) as u8;
                y[i] = ((v * (255 - s) + 127) / 255) as u8;
            }
        }
        if a.iter().any(|&v| v != 0) {
            lifted.write_tile(gpu, *k, &a);
        }
        if b.iter().any(|&v| v != 0) {
            rest.write_tile(gpu, *k, &b);
        }
    }
    (lifted.tile_count() > 0).then_some((lifted, rest))
}

/// Tight bounds of the non-transparent pixels in `grid` (one readback, once per transform).
fn content_bounds(gpu: &GpuContext, grid: &TileGrid) -> Option<IRect> {
    let keys: Vec<TileKey> = grid.keys().copied().collect();
    let data = grid.read_tiles(gpu, &keys);
    let t = crate::gpu::TILE as i32;
    let (mut lo, mut hi) = (IVec2::splat(i32::MAX), IVec2::splat(i32::MIN));
    for (k, bytes) in keys.iter().zip(data) {
        let Some(bytes) = bytes else { continue };
        for (i, px) in bytes.chunks_exact(4).enumerate() {
            if px[3] != 0 {
                let p = k.origin() + IVec2::new(i as i32 % t, i as i32 / t);
                lo = lo.min(p);
                hi = hi.max(p + IVec2::ONE);
            }
        }
    }
    (lo.x < hi.x).then_some(IRect { min: lo, max: hi })
}

/// Turns a vector layer whose pixels were just baked (merge, apply mask) into a pixel layer: its
/// raster cache becomes the pixels and its strokes go, so a later re-render from the strokes cannot
/// wipe the baked pixels (undo brings them back). Returns the undo record (none for other layers).
fn bake_to_pixels(doc: &mut Document, id: LayerId, vector_edits: &mut Vec<(LayerId, VectorEdit)>) -> Option<UndoRecord> {
    let l = doc.layer_mut(id)?;
    if l.kind != LayerKind::Vector {
        return None;
    }
    l.kind = LayerKind::Pixel;
    let strokes = l.vector.take();
    vector_edits.push((id, VectorEdit::Replace(None)));
    Some(UndoRecord::Convert { id, kind: LayerKind::Vector, strokes })
}

fn delete_layers(d: &mut DocState, ids: &[LayerId]) -> Result<(), crate::doc::DocError> {
    let mut doomed: Vec<LayerId> = Vec::new();
    for id in ids {
        if let Some(r) = d.doc.subtree_range(*id) {
            doomed.extend(d.doc.layers[r].iter().map(|l| l.id));
        }
    }
    doomed.sort_by_key(|id| d.doc.index_of(*id));
    doomed.dedup();
    if doomed.is_empty() {
        return Ok(());
    }
    if !d.doc.layers.iter().any(|l| l.kind != crate::doc::LayerKind::Group && !doomed.contains(&l.id)) {
        return Err(crate::doc::DocError::LastLayer);
    }
    let mut records = Vec::new();
    for victim in doomed.iter().rev() {
        if let Ok((index, layer)) = d.doc.delete_layer(*victim) {
            records.push(UndoRecord::DeleteLayer { index, layer: Some(layer) });
        }
    }
    if d.doc.layer(d.doc.active).is_none() {
        d.doc.active = d.doc.layers.last().map_or(d.doc.active, |l| l.id);
    }
    d.undo.push(if records.len() == 1 { records.pop().expect("one") } else { UndoRecord::Group(records) });
    Ok(())
}
