//! Document and layer model.

use crate::gpu::TileGrid;
use crate::stroke_render::LAYER_FORMAT;
use glam::UVec2;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// GPU memory budget for layer pixels, used to derive the layer limit (tuned on the 8 GB device).
pub const LAYER_BUDGET_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const MIN_LAYER_LIMIT: u32 = 8;
pub const MAX_LAYER_LIMIT: u32 = 200;
pub const MAX_CANVAS_SIDE: u32 = 8192;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LayerId(pub u64);

/// Set on a `LayerId` to address that layer's mask (undo records, journal tiles, stroke targets).
const MASK_BIT: u64 = 1 << 62;

impl LayerId {
    /// The id that addresses this layer's mask.
    pub fn mask(self) -> LayerId {
        LayerId(self.0 | MASK_BIT)
    }

    pub fn is_mask(self) -> bool {
        self.0 & MASK_BIT != 0
    }

    /// The layer itself (strips the mask bit).
    pub fn base(self) -> LayerId {
        LayerId(self.0 & !MASK_BIT)
    }
}

/// What strokes paint on the active layer: its pixels or its mask.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EditTarget {
    #[default]
    Pixels,
    Mask,
}

fn yes() -> bool {
    true
}

/// Only `Pixel` is created in the drawing core; the rest are reserved for later projects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayerKind {
    Pixel,
    Vector,
    Live,
    Group,
    Adjustment,
    Text,
}

/// Fresco's layer blend modes, in its menu order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Darken,
    ColorBurn,
    LinearBurn,
    Lighten,
    Screen,
    ColorDodge,
    LinearDodge,
    Overlay,
    SoftLight,
    HardLight,
    VividLight,
    LinearLight,
    PinLight,
    HardMix,
    Difference,
    Exclusion,
    Subtract,
    Divide,
    Hue,
    Saturation,
    Color,
    Luminosity,
}

impl BlendMode {
    pub const ALL: [BlendMode; 24] = [
        BlendMode::Normal, BlendMode::Multiply, BlendMode::Darken, BlendMode::ColorBurn, BlendMode::LinearBurn,
        BlendMode::Lighten, BlendMode::Screen, BlendMode::ColorDodge, BlendMode::LinearDodge, BlendMode::Overlay,
        BlendMode::SoftLight, BlendMode::HardLight, BlendMode::VividLight, BlendMode::LinearLight, BlendMode::PinLight,
        BlendMode::HardMix, BlendMode::Difference, BlendMode::Exclusion, BlendMode::Subtract, BlendMode::Divide,
        BlendMode::Hue, BlendMode::Saturation, BlendMode::Color, BlendMode::Luminosity,
    ];

    /// Index used by `blend.wgsl` (declaration order).
    pub fn shader_id(self) -> u32 {
        Self::ALL.iter().position(|m| *m == self).unwrap_or(0) as u32
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerProps {
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub alpha_lock: bool,
    /// 0..1
    pub opacity: f32,
    pub blend: BlendMode,
    /// The layer mask (if any) is applied.
    #[serde(default = "yes")]
    pub mask_enabled: bool,
    /// Clipping mask: shows only inside the layer below.
    #[serde(default)]
    pub clipped: bool,
    /// Group collapsed in the Layers panel.
    #[serde(default)]
    pub collapsed: bool,
}

impl LayerProps {
    pub fn named(name: String) -> Self {
        Self {
            name,
            visible: true,
            locked: false,
            alpha_lock: false,
            opacity: 1.0,
            blend: BlendMode::Normal,
            mask_enabled: true,
            clipped: false,
            collapsed: false,
        }
    }
}

pub struct Layer {
    pub id: LayerId,
    pub kind: LayerKind,
    pub props: LayerProps,
    pub pixels: Option<TileGrid>,
    /// Layer mask: alpha = hidden amount, so an empty mask is sparse and hides nothing.
    pub mask: Option<TileGrid>,
    /// Group this layer is in (`None` = top level).
    pub parent: Option<LayerId>,
    /// Vector layers: the strokes, in drawing order. `pixels` is their raster cache.
    pub vector: Option<Vec<super::vector::VectorStroke>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum DocError {
    #[error("layer limit reached ({0})")]
    LayerLimit(u32),
    #[error("a document needs at least one layer")]
    LastLayer,
    #[error("no such layer")]
    NotFound,
    #[error("layers to group must be in the same group")]
    NotSiblings,
    #[error("groups can nest at most {0} deep")]
    TooDeep(u32),
}

/// Why a stroke can't start on a layer (shown to the user).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Error)]
pub enum PaintBlock {
    #[error("layer is hidden")]
    Hidden,
    #[error("layer is locked")]
    Locked,
    #[error("layer can't be painted with this tool")]
    NotPixel,
}

/// Motion playback modes (Fresco's Playback dropdown).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Playback {
    #[default]
    Loop,
    Once,
    Bounce,
}

/// Basic Motion: the document's frames are top-level layer groups ("frame groups"), and only the
/// current frame (plus onion skins while drawing) is composited. `frames` is the timeline order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion {
    pub frames: Vec<LayerId>,
    pub current: usize,
    /// The Motion bar is open (frames still exist while it is closed).
    pub enabled: bool,
    pub fps: u32,
    pub playback: Playback,
    pub onion_skin: bool,
    /// Frames shown before and after the current one.
    pub onion_frames: u32,
    /// 0..1 opacity of onion-skinned frames.
    pub onion_opacity: f32,
    /// The document timeline view is expanded.
    pub timeline: bool,
}

impl Default for Motion {
    fn default() -> Self {
        Self { frames: Vec::new(), current: 0, enabled: false, fps: 12, playback: Playback::Loop, onion_skin: false, onion_frames: 3, onion_opacity: 0.4, timeline: false }
    }
}

pub struct Document {
    pub size: UVec2,
    pub dpi: f32,
    /// Paper colour (straight RGBA, sRGB-encoded).
    pub background: [f32; 4],
    /// Bottom to top.
    pub layers: Vec<Layer>,
    pub active: LayerId,
    /// Whether strokes paint the active layer's pixels or its mask (not saved).
    pub edit_target: EditTarget,
    /// Motion frames, once the document has been switched to animation (not created otherwise).
    pub motion: Option<Motion>,
    /// The active selection (alpha = selected; not saved with the document).
    pub selection: Option<TileGrid>,
    next_id: u64,
    next_name: u32,
}

impl Document {
    pub fn new(size: UVec2, dpi: f32) -> Self {
        let size = size.clamp(UVec2::ONE, UVec2::splat(MAX_CANVAS_SIDE));
        let mut d = Self { size, dpi, background: [1.0; 4], layers: Vec::new(), active: LayerId(0), edit_target: EditTarget::Pixels, motion: None, selection: None, next_id: 1, next_name: 1 };
        let first = d.new_pixel_layer();
        d.active = first.id;
        d.layers.push(first);
        d
    }

    /// Restores a document from saved parts (file loading).
    pub fn from_parts(size: UVec2, dpi: f32, background: [f32; 4], layers: Vec<Layer>, active: LayerId, next_name: u32, motion: Option<Motion>) -> Self {
        let next_id = layers.iter().map(|l| l.id.0).max().unwrap_or(0) + 1;
        let mut d = Self { size, dpi, background, layers, active, edit_target: EditTarget::Pixels, motion, selection: None, next_id, next_name };
        d.sanitize_motion();
        d
    }

    pub fn next_name(&self) -> u32 {
        self.next_name
    }

    pub fn max_layers(size: UVec2) -> u32 {
        let bytes = size.x as u64 * size.y as u64 * 4;
        // 1.25: room for undo snapshots and composite caches.
        let n = LAYER_BUDGET_BYTES as f64 / (bytes as f64 * 1.25);
        (n.floor() as u32).clamp(MIN_LAYER_LIMIT, MAX_LAYER_LIMIT)
    }

    fn new_pixel_layer(&mut self) -> Layer {
        let id = LayerId(self.next_id);
        self.next_id += 1;
        let props = LayerProps::named(format!("Layer {}", self.next_name));
        self.next_name += 1;
        Layer { id, kind: LayerKind::Pixel, props, pixels: Some(TileGrid::new(LAYER_FORMAT, self.size)), mask: None, parent: None, vector: None }
    }

    fn new_vector_layer(&mut self) -> Layer {
        let id = LayerId(self.next_id);
        self.next_id += 1;
        let props = LayerProps::named(format!("Vector {}", self.next_name));
        self.next_name += 1;
        Layer {
            id,
            kind: LayerKind::Vector,
            props,
            pixels: Some(TileGrid::new(LAYER_FORMAT, self.size)),
            mask: None,
            parent: None,
            vector: Some(Vec::new()),
        }
    }

    /// The tile grid an id addresses: a layer's pixels, or its mask for [`LayerId::mask`] ids.
    pub fn grid(&self, id: LayerId) -> Option<&TileGrid> {
        let l = self.layer(id.base())?;
        if id.is_mask() { l.mask.as_ref() } else { l.pixels.as_ref() }
    }

    pub fn grid_mut(&mut self, id: LayerId) -> Option<&mut TileGrid> {
        let l = self.layer_mut(id.base())?;
        if id.is_mask() { l.mask.as_mut() } else { l.pixels.as_mut() }
    }

    /// Every layer as the compositor sees it, bottom to top (groups have no tiles of their own).
    /// With Motion, only the current frame is included (onion skins use
    /// [`Document::onion_views`]).
    pub fn layer_views(&self) -> Vec<crate::gpu::composite::LayerView<'_>> {
        match self.motion.as_ref().and_then(|m| m.frames.get(m.current).copied()) {
            Some(frame) => self.frame_views(&[(frame, 1.0)]),
            None => self.all_views(),
        }
    }

    /// The current frame plus up to `before` / `after` neighbouring frames at `opacity`, for the
    /// onion-skin render. Onion frames are forced visible (they are animation guides).
    pub fn onion_views(&self, before: u32, after: u32, opacity: f32) -> Vec<crate::gpu::composite::LayerView<'_>> {
        let Some(m) = self.motion.as_ref().filter(|m| !m.frames.is_empty()) else { return self.layer_views() };
        let current = m.current.min(m.frames.len() - 1);
        let mut frames: Vec<(LayerId, f32)> = Vec::new();
        // Onion frames render below the current frame (farthest first); the current one last.
        for i in current.saturating_sub(before as usize)..current {
            frames.push((m.frames[i], opacity));
        }
        for i in (current + 1..(current + 1 + after as usize).min(m.frames.len())).rev() {
            frames.push((m.frames[i], opacity));
        }
        frames.push((m.frames[current], 1.0));
        self.frame_views(&frames)
    }

    /// Composites `frames` (group id, opacity multiplier) as one isolated stack. Parent indices are
    /// remapped to the returned slice; each frame group is a group item.
    pub fn frame_views(&self, frames: &[(LayerId, f32)]) -> Vec<crate::gpu::composite::LayerView<'_>> {
        static EMPTY: std::sync::OnceLock<TileGrid> = std::sync::OnceLock::new();
        let empty = EMPTY.get_or_init(|| TileGrid::new(LAYER_FORMAT, UVec2::ONE));
        let mut out = Vec::new();
        for (frame, scale) in frames {
            let Some(range) = self.subtree_range(*frame) else { continue };
            let start = out.len();
            let mut index = std::collections::HashMap::new();
            for (k, id) in self.layers[range.clone()].iter().enumerate() {
                index.insert(id.id, start + k);
            }
            for l in &self.layers[range] {
                let group = l.kind == LayerKind::Group;
                let parent = l.parent.and_then(|p| index.get(&p).copied());
                let visible = if l.id == *frame { true } else { l.props.visible };
                let opacity = if l.id == *frame { l.props.opacity * scale } else { l.props.opacity };
                out.push(crate::gpu::composite::LayerView {
                    id: l.id,
                    tiles: l.pixels.as_ref().unwrap_or(empty),
                    visible,
                    opacity,
                    blend: l.props.blend,
                    mask: if l.props.mask_enabled { l.mask.as_ref() } else { None },
                    clipped: l.props.clipped,
                    group,
                    parent,
                });
            }
        }
        out
    }

    /// Every layer (all frames), as the compositor sees it.
    pub fn all_views(&self) -> Vec<crate::gpu::composite::LayerView<'_>> {
        static EMPTY: std::sync::OnceLock<TileGrid> = std::sync::OnceLock::new();
        let empty = EMPTY.get_or_init(|| TileGrid::new(LAYER_FORMAT, UVec2::ONE));
        self.layers
            .iter()
            .filter(|l| l.pixels.is_some() || l.kind == LayerKind::Group)
            .map(|l| crate::gpu::composite::LayerView {
                id: l.id,
                tiles: l.pixels.as_ref().unwrap_or(empty),
                visible: l.props.visible,
                opacity: l.props.opacity,
                blend: l.props.blend,
                mask: if l.props.mask_enabled { l.mask.as_ref() } else { None },
                clipped: l.props.clipped,
                group: l.kind == LayerKind::Group,
                parent: l.parent.and_then(|p| self.layers.iter().filter(|x| x.pixels.is_some() || x.kind == LayerKind::Group).position(|x| x.id == p)),
            })
            .collect()
    }

    pub fn ids(&self) -> Vec<LayerId> {
        self.layers.iter().map(|l| l.id).collect()
    }

    pub fn index_of(&self, id: LayerId) -> Option<usize> {
        self.layers.iter().position(|l| l.id == id)
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    pub fn layer_mut(&mut self, id: LayerId) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }

    pub fn active_index(&self) -> usize {
        self.index_of(self.active).unwrap_or(0)
    }

    /// The nearest group (including `id` itself) that is a Motion frame group.
    pub fn frame_group_of(&self, id: LayerId) -> Option<LayerId> {
        let m = self.motion.as_ref()?;
        let mut cur = Some(id);
        while let Some(c) = cur {
            if m.frames.contains(&c) {
                return Some(c);
            }
            cur = self.layer(c).and_then(|l| l.parent);
        }
        None
    }

    /// The current frame's group id.
    pub fn current_frame(&self) -> Option<LayerId> {
        let m = self.motion.as_ref()?;
        m.frames.get(m.current).copied()
    }

    /// Whether `id` is the current frame group or inside it.
    pub fn in_current_frame(&self, id: LayerId) -> bool {
        match self.current_frame() {
            Some(f) => self.frame_group_of(id) == Some(f),
            None => true,
        }
    }

    /// Drops frame ids that no longer exist (loading old or damaged documents).
    pub fn sanitize_motion(&mut self) {
        let Some(mut m) = self.motion.take() else { return };
        m.frames.retain(|id| self.layer(*id).is_some_and(|l| l.kind == LayerKind::Group));
        if m.frames.is_empty() {
            return;
        }
        m.current = m.current.min(m.frames.len() - 1);
        self.motion = Some(m);
        self.focus_current_frame();
    }

    /// Makes the active layer one inside the current frame (creating an empty one if the frame has
    /// none) and clears the mask edit target.
    pub fn focus_current_frame(&mut self) {
        let Some(frame) = self.current_frame() else { return };
        // The frame group is an internal container (hidden in the UI): never leave it active.
        let outside = !self.in_current_frame(self.active) || self.active == frame;
        if outside {
            self.edit_target = EditTarget::Pixels;
        }
        let empty = self.subtree_range(frame).map_or(true, |r| r.len() <= 1);
        if empty {
            let idx = self.index_of(frame).unwrap_or(self.layers.len());
            let mut layer = self.new_pixel_layer();
            layer.parent = Some(frame);
            let id = layer.id;
            self.layers.insert(idx, layer);
            self.active = id;
            return;
        }
        if outside {
            let range = self.subtree_range(frame).expect("exists");
            self.active = self.layers[range].iter().rev().find(|l| l.kind != LayerKind::Group).map_or(frame, |l| l.id);
        }
    }

    /// Adds a new empty frame after frame `after` (a group with one empty pixel layer) and makes it
    /// current. Returns the new frame's group id.
    pub fn add_frame(&mut self, after: usize) -> Result<LayerId, DocError> {
        let (anchor, frame_count) = {
            let Some(m) = &self.motion else { return Err(DocError::NotFound) };
            if m.frames.is_empty() {
                return Err(DocError::NotFound);
            }
            (m.frames[after.min(m.frames.len() - 1)], m.frames.len())
        };
        let after = after.min(frame_count - 1);
        if self.layers.len() as u32 >= Self::max_layers(self.size) {
            return Err(DocError::LayerLimit(Self::max_layers(self.size)));
        }
        let at = self.subtree_range(anchor).map_or(0, |r| r.end);
        let gid = LayerId(self.alloc_id());
        let mut child = self.new_pixel_layer();
        child.parent = Some(gid);
        let group = Layer {
            id: gid,
            kind: LayerKind::Group,
            props: LayerProps::named(format!("Frame {}", frame_count + 1)),
            pixels: None,
            mask: None,
            parent: None,
            vector: None,
        };
        let child_id = child.id;
        self.layers.splice(at..at, vec![child, group]);
        let Some(m) = &mut self.motion else { return Err(DocError::NotFound) };
        m.frames.insert(after + 1, gid);
        m.current = after + 1;
        self.active = child_id;
        self.edit_target = EditTarget::Pixels;
        Ok(gid)
    }

    /// Removes `id` and its contents from the layer list, returning where they were and the layers.
    pub fn detach_subtree(&mut self, id: LayerId) -> Result<(usize, Vec<Layer>), DocError> {
        let r = self.subtree_range(id).ok_or(DocError::NotFound)?;
        Ok((r.start, self.layers.drain(r).collect()))
    }

    /// Re-inserts layers removed by [`Self::detach_subtree`].
    pub fn attach_subtree(&mut self, at: usize, run: Vec<Layer>) {
        let at = at.min(self.layers.len());
        self.layers.splice(at..at, run);
    }

    /// Makes frame `index` current (returns its group id) and focuses a layer in it.
    pub fn select_frame(&mut self, index: usize) -> Result<LayerId, DocError> {
        let Some(m) = &mut self.motion else { return Err(DocError::NotFound) };
        let Some(frame) = m.frames.get(index).copied() else { return Err(DocError::NotFound) };
        m.current = index;
        self.active = frame;
        self.focus_current_frame();
        Ok(frame)
    }

    /// Adds a new pixel layer directly above `above` and returns its id (does not change `active`).
    pub fn add_layer(&mut self, above: LayerId) -> Result<LayerId, DocError> {
        self.add_layer_kind(above, LayerKind::Pixel)
    }

    /// Adds a new empty layer of `kind` (Pixel or Vector) directly above `above`, in the same group.
    pub fn add_layer_kind(&mut self, above: LayerId, kind: LayerKind) -> Result<LayerId, DocError> {
        let limit = Self::max_layers(self.size);
        if self.layers.len() as u32 >= limit {
            return Err(DocError::LayerLimit(limit));
        }
        let idx = self.index_of(above).ok_or(DocError::NotFound)?;
        let mut layer = match kind {
            LayerKind::Vector => self.new_vector_layer(),
            _ => self.new_pixel_layer(),
        };
        // Same group as the layer it goes above.
        layer.parent = self.layers[idx].parent;
        let id = layer.id;
        self.layers.insert(idx + 1, layer);
        Ok(id)
    }

    /// Inserts an existing layer at `index` (undo of delete, file loading, import).
    /// A fresh layer id.
    pub(crate) fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn insert_layer(&mut self, index: usize, layer: Layer) {
        self.next_id = self.next_id.max(layer.id.0 + 1);
        self.layers.insert(index.min(self.layers.len()), layer);
    }

    /// Removes a layer and returns it with its former index. The active layer moves to the
    /// layer below (or the new bottom layer).
    pub fn delete_layer(&mut self, id: LayerId) -> Result<(usize, Layer), DocError> {
        let idx = self.index_of(id).ok_or(DocError::NotFound)?;
        if self.layers.len() == 1 {
            return Err(DocError::LastLayer);
        }
        let layer = self.layers.remove(idx);
        if self.active == id {
            self.active = self.layers[idx.saturating_sub(1)].id;
        }
        Ok((idx, layer))
    }

    pub fn move_layer(&mut self, id: LayerId, to_index: usize) -> Result<(), DocError> {
        let idx = self.index_of(id).ok_or(DocError::NotFound)?;
        let layer = self.layers.remove(idx);
        self.layers.insert(to_index.min(self.layers.len()), layer);
        Ok(())
    }

    /// Replaces a layer's properties (opacity clamped to 0..1) and returns the old ones.
    pub fn set_props(&mut self, id: LayerId, mut props: LayerProps) -> Result<LayerProps, DocError> {
        props.opacity = props.opacity.clamp(0.0, 1.0);
        let layer = self.layer_mut(id).ok_or(DocError::NotFound)?;
        Ok(std::mem::replace(&mut layer.props, props))
    }

    pub fn can_paint(&self, id: LayerId) -> Result<(), PaintBlock> {
        let l = self.layer(id).ok_or(PaintBlock::NotPixel)?;
        if l.kind != LayerKind::Pixel {
            Err(PaintBlock::NotPixel)
        } else if !l.props.visible {
            Err(PaintBlock::Hidden)
        } else if l.props.locked {
            Err(PaintBlock::Locked)
        } else {
            Ok(())
        }
    }

    /// Checks a layer can be drawn on and returns its kind (pixel strokes and vector strokes both
    /// start here; groups cannot be drawn on).
    pub fn can_draw(&self, id: LayerId) -> Result<LayerKind, PaintBlock> {
        let l = self.layer(id).ok_or(PaintBlock::NotPixel)?;
        if l.kind == LayerKind::Group {
            return Err(PaintBlock::NotPixel);
        }
        if !l.props.visible {
            return Err(PaintBlock::Hidden);
        }
        if l.props.locked {
            return Err(PaintBlock::Locked);
        }
        Ok(l.kind)
    }

    /// Everything except pixels: what `document.json` and journal entries record.
    pub fn structure(&self) -> DocStructure {
        DocStructure {
            size: self.size,
            dpi: self.dpi,
            background: self.background,
            active: self.active,
            next_name: self.next_name,
            motion: self.motion.clone(),
            layers: self.layers.iter().map(|l| LayerMeta { id: l.id, kind: l.kind, props: l.props.clone(), has_mask: l.mask.is_some(), parent: l.parent, has_vector: l.vector.is_some() }).collect(),
        }
    }

    /// Makes the layer list match `s`: creates missing layers (empty), drops absent ones,
    /// reorders, and copies properties. Pixels of surviving layers are kept.
    pub fn apply_structure(&mut self, s: &DocStructure) {
        let mut old: Vec<Layer> = std::mem::take(&mut self.layers);
        for meta in &s.layers {
            let layer = match old.iter().position(|l| l.id == meta.id) {
                Some(i) => {
                    let mut l = old.swap_remove(i);
                    l.kind = meta.kind;
                    l.props = meta.props.clone();
                    l.parent = meta.parent;
                    if meta.has_mask != l.mask.is_some() {
                        l.mask = meta.has_mask.then(|| TileGrid::new(LAYER_FORMAT, self.size));
                    }
                    if meta.has_vector != l.vector.is_some() {
                        l.vector = meta.has_vector.then(Vec::new);
                    }
                    l
                }
                None => Layer {
                    id: meta.id,
                    kind: meta.kind,
                    props: meta.props.clone(),
                    pixels: (meta.kind == LayerKind::Pixel || meta.kind == LayerKind::Vector).then(|| TileGrid::new(LAYER_FORMAT, self.size)),
                    mask: meta.has_mask.then(|| TileGrid::new(LAYER_FORMAT, self.size)),
                    parent: meta.parent,
                    vector: meta.has_vector.then(Vec::new),
                },
            };
            self.next_id = self.next_id.max(meta.id.0 + 1);
            self.layers.push(layer);
        }
        self.dpi = s.dpi;
        self.background = s.background;
        self.active = s.active;
        self.next_name = s.next_name;
        self.motion = s.motion.clone();
        if self.motion.is_some() {
            self.sanitize_motion();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerMeta {
    pub id: LayerId,
    pub kind: LayerKind,
    pub props: LayerProps,
    #[serde(default)]
    pub has_mask: bool,
    #[serde(default)]
    pub parent: Option<LayerId>,
    /// Vector layers: strokes are stored separately (file entry / journal blob).
    #[serde(default)]
    pub has_vector: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DocStructure {
    pub size: UVec2,
    pub dpi: f32,
    pub background: [f32; 4],
    pub active: LayerId,
    pub next_name: u32,
    /// Motion frames, when the document has been switched to animation.
    #[serde(default)]
    pub motion: Option<Motion>,
    /// Bottom to top.
    pub layers: Vec<LayerMeta>,
}

#[cfg(test)]
mod tests {
    use super::*;


    fn doc() -> Document {
        Document::new(UVec2::new(2200, 1440), 132.0)
    }

    #[test]
    fn new_document_has_one_active_pixel_layer() {
        let d = doc();
        assert_eq!(d.layers.len(), 1);
        assert_eq!(d.layers[0].kind, LayerKind::Pixel);
        assert_eq!(d.active, d.layers[0].id);
        assert_eq!(d.layers[0].props.name, "Layer 1");
    }

    #[test]
    fn add_delete_move_ordering() {
        let mut d = doc();
        let first = d.layers[0].id;
        let second = d.add_layer(first).unwrap();
        let third = d.add_layer(first).unwrap();
        assert_eq!(d.ids(), vec![first, third, second]);
        d.move_layer(first, 2).unwrap();
        assert_eq!(d.ids(), vec![third, second, first]);
        d.delete_layer(second).unwrap();
        assert_eq!(d.ids(), vec![third, first]);
        assert_eq!(d.layer(third).unwrap().props.name, "Layer 3");
    }

    #[test]
    fn deleting_active_layer_activates_neighbour() {
        let mut d = doc();
        let first = d.layers[0].id;
        let second = d.add_layer(first).unwrap();
        d.active = second;
        d.delete_layer(second).unwrap();
        assert_eq!(d.active, first);
    }

    #[test]
    fn cannot_delete_last_layer() {
        let mut d = doc();
        let only = d.layers[0].id;
        assert_eq!(d.delete_layer(only).err(), Some(DocError::LastLayer));
    }

    #[test]
    fn can_paint_rejects_hidden_and_locked() {
        let mut d = doc();
        let id = d.layers[0].id;
        assert_eq!(d.can_paint(id), Ok(()));
        let mut p = d.layer(id).unwrap().props.clone();
        p.visible = false;
        d.set_props(id, p.clone()).unwrap();
        assert_eq!(d.can_paint(id), Err(PaintBlock::Hidden));
        p.visible = true;
        p.locked = true;
        d.set_props(id, p).unwrap();
        assert_eq!(d.can_paint(id), Err(PaintBlock::Locked));
    }

    #[test]
    fn max_layers_scales_with_size() {
        assert!(Document::max_layers(UVec2::new(2200, 1440)) >= 50);
        assert!(Document::max_layers(UVec2::new(8192, 8192)) >= 8);
        let sizes = [1024u32, 2048, 4096, 8192];
        let limits: Vec<u32> = sizes.iter().map(|&s| Document::max_layers(UVec2::splat(s))).collect();
        assert!(limits.windows(2).all(|w| w[1] <= w[0]), "{limits:?}");
    }

    #[test]
    fn add_layer_respects_limit() {
        let mut d = Document::new(UVec2::splat(8192), 300.0);
        let top = d.layers[0].id;
        let limit = Document::max_layers(d.size) as usize;
        for _ in 1..limit {
            d.add_layer(top).unwrap();
        }
        assert_eq!(d.add_layer(top), Err(DocError::LayerLimit(limit as u32)));
    }

    #[test]
    fn opacity_is_clamped() {
        let mut d = doc();
        let id = d.layers[0].id;
        let mut p = d.layer(id).unwrap().props.clone();
        p.opacity = 3.0;
        d.set_props(id, p).unwrap();
        assert_eq!(d.layer(id).unwrap().props.opacity, 1.0);
    }
}
