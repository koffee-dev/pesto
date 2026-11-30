//! Layer compositing with a cached "below" composite of the active layer.
//!
//! Each dirty tile is built by a chain of blend passes (`BlendPipeline`, ping-ponging between two
//! tile textures): below-cache, then the active layer (merged with the live stroke), then the
//! layers above. While every layer above is a plain Normal layer they are cached too, so drawing
//! costs one blend over the caches. The result lives in one canvas-sized mipmapped texture (no tile
//! seams when the view is rotated or zoomed out). Only dirty tiles and the live stroke's tiles are
//! recomputed.

use super::blend::BlendPipeline;
use super::merge_pipeline::{MergeMode, MergePipeline};
use super::util;
use super::{GpuContext, TileGrid, TileKey, TILE};
use crate::brush::DabBlend;
use crate::doc::BlendMode;
use crate::geom::IRect;
use crate::stroke_render::{StrokeRenderer, LAYER_FORMAT};
use glam::{IVec2, UVec2};
use std::collections::HashSet;

/// One layer as the compositor sees it (bottom to top order in the slice).
pub struct LayerView<'a> {
    pub id: crate::doc::LayerId,
    pub tiles: &'a TileGrid,
    pub visible: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    /// Layer mask (alpha = hidden amount), when present and enabled.
    pub mask: Option<&'a TileGrid>,
    /// Clipping mask: shows only inside the nearest unclipped layer below.
    pub clipped: bool,
    /// A group (no tiles of its own; its children are composited in isolation).
    pub group: bool,
    /// Index (in the same slice) of the group this layer is in.
    pub parent: Option<usize>,
}

impl LayerView<'_> {
    fn shows(&self) -> bool {
        self.visible && self.opacity > 0.0
    }

    /// Composites like a plain "over" (cacheable above the active layer).
    fn plain(&self) -> bool {
        self.blend == BlendMode::Normal && self.mask.is_none() && !self.clipped && !self.group && self.parent.is_none()
    }
}

/// A unit of compositing: one layer, a layer group (children composited in isolation), or a
/// clipping group (base plus the clipped items above it, composited in isolation, then blended
/// with the base's mode and opacity).
#[derive(Clone, Debug, PartialEq)]
enum Item {
    Layer(usize),
    Group { view: usize, children: Vec<Item> },
    Clip { base: Box<Item>, clipped: Vec<Item> },
}

impl Item {
    fn contains(&self, i: usize) -> bool {
        match self {
            Item::Layer(j) => *j == i,
            Item::Group { view, children } => *view == i || children.iter().any(|c| c.contains(i)),
            Item::Clip { base, clipped } => base.contains(i) || clipped.iter().any(|c| c.contains(i)),
        }
    }

    fn plain(&self, layers: &[LayerView]) -> bool {
        matches!(self, Item::Layer(i) if layers[*i].plain())
    }

    /// The view whose properties (clipped flag) decide how this item joins a sequence.
    fn head(&self) -> usize {
        match self {
            Item::Layer(i) => *i,
            Item::Group { view, .. } => *view,
            Item::Clip { base, .. } => base.head(),
        }
    }
}

/// Builds the item tree for the children of `parent` (`None` = top level).
fn items_under(layers: &[LayerView], parent: Option<usize>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    for (i, l) in layers.iter().enumerate() {
        if l.parent != parent {
            continue;
        }
        let item = if l.group { Item::Group { view: i, children: items_under(layers, Some(i)) } } else { Item::Layer(i) };
        match out.last_mut() {
            Some(Item::Clip { clipped, .. }) if l.clipped => clipped.push(item),
            // A clipped item takes the item below as its base (unless that one is itself clipped).
            Some(last) if l.clipped && !layers[last.head()].clipped => {
                let base = std::mem::replace(last, Item::Layer(usize::MAX));
                *last = Item::Clip { base: Box::new(base), clipped: vec![item] };
            }
            _ => out.push(item),
        }
    }
    out
}

const TILE_EXTENT: wgpu::Extent3d = wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 };

/// Textures for one nesting level of isolated compositing.
struct Level {
    acc: [wgpu::Texture; 2],
    acc_views: [wgpu::TextureView; 2],
    _iso: [wgpu::Texture; 3],
    iso_views: [wgpu::TextureView; 3],
}

impl Level {
    fn new(gpu: &GpuContext, n: usize) -> Self {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        let acc = [tile_tex(gpu, &format!("acc {n}a"), usage), tile_tex(gpu, &format!("acc {n}b"), usage)];
        let iso = [tile_tex(gpu, &format!("iso {n}a"), usage), tile_tex(gpu, &format!("iso {n}b"), usage), tile_tex(gpu, &format!("iso {n}c"), usage)];
        let acc_views = [acc[0].create_view(&Default::default()), acc[1].create_view(&Default::default())];
        let iso_views = [iso[0].create_view(&Default::default()), iso[1].create_view(&Default::default()), iso[2].create_view(&Default::default())];
        Self { acc, acc_views, _iso: iso, iso_views }
    }
}

/// Nesting levels: top level plus groups (MAX_GROUP_DEPTH) plus clipping groups inside them.
const LEVELS: usize = crate::doc::layers::MAX_GROUP_DEPTH * 2 + 2;

pub struct Compositor {
    canvas: UVec2,
    /// The active layer whose pixels the live stroke is merged into (matched by id, so a filtered
    /// or onion-skin view list still finds it).
    active: Option<crate::doc::LayerId>,
    /// Positional fallback for callers that do not track layer ids.
    active_index: Option<usize>,
    below: TileGrid,
    above: TileGrid,
    texture: wgpu::Texture,
    full_view: wgpu::TextureView,
    mip_views: Vec<wgpu::TextureView>,
    /// Tiles whose final composite must be redrawn.
    dirty: HashSet<TileKey>,
    /// Tiles whose below/above caches must be rebuilt.
    cache_dirty: HashSet<TileKey>,
    all_dirty: bool,
    last_stroke: HashSet<TileKey>,
    blend: BlendPipeline,
    /// Tile textures per nesting level (level 0 = the canvas, deeper = groups / clipping groups).
    levels: Vec<Level>,
    mip_layout: wgpu::BindGroupLayout,
    mip: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    merge: MergePipeline,
    scratch_in: wgpu::Texture,
    scratch_in_view: wgpu::TextureView,
    scratch_out: wgpu::Texture,
    scratch_out_view: wgpu::TextureView,
    blank_tex: wgpu::Texture,
    blank_view: wgpu::TextureView,
    rendered_last: usize,
    /// Whether the above cache is in use (all layers above the active one are plain).
    above_cached: bool,
    /// (active item index, item count) the caches were built for.
    split: (usize, usize),
}

fn tile_tex(gpu: &GpuContext, label: &str, usage: wgpu::TextureUsages) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: LAYER_FORMAT,
        usage,
        view_formats: &[],
    })
}

fn merge_mode(b: DabBlend) -> MergeMode {
    match b {
        DabBlend::Normal => MergeMode::Normal,
        DabBlend::Multiply => MergeMode::Multiply,
        DabBlend::Erase => MergeMode::Erase,
    }
}

impl Compositor {
    pub fn new(gpu: &GpuContext, canvas: UVec2) -> Self {
        let device = &gpu.device;
        let mip_count = canvas.max_element().max(1).ilog2() + 1;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("canvas composite"),
            size: wgpu::Extent3d { width: canvas.x, height: canvas.y, depth_or_array_layers: 1 },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: LAYER_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let full_view = texture.create_view(&Default::default());
        let mip_views = (0..mip_count)
            .map(|l| texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: l, mip_level_count: Some(1), ..Default::default() }))
            .collect();

        let levels = (0..LEVELS).map(|n| Level::new(gpu, n)).collect();
        let mip_module = device.create_shader_module(wgpu::include_wgsl!("shaders/mip.wgsl"));
        let mip_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mip"),
            entries: &[util::texture_entry(0, wgpu::TextureViewDimension::D2, true), util::sampler_entry(1)],
        });
        let mip = util::pipeline(gpu, "mip", &mip_module, "vs_full", "fs_down", &mip_layout, LAYER_FORMAT, None);

        let usage_in = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
        let scratch_in = tile_tex(gpu, "composite scratch in", usage_in);
        let scratch_in_view = scratch_in.create_view(&Default::default());
        let scratch_out = tile_tex(gpu, "composite scratch out", wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let scratch_out_view = scratch_out.create_view(&Default::default());
        let blank_tex = tile_tex(gpu, "transparent tile", wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
        let blank_view = blank_tex.create_view(&Default::default());

        Self {
            canvas,
            active: None,
            active_index: None,
            below: TileGrid::new(LAYER_FORMAT, canvas),
            above: TileGrid::new(LAYER_FORMAT, canvas),
            texture,
            full_view,
            mip_views,
            dirty: HashSet::new(),
            cache_dirty: HashSet::new(),
            all_dirty: true,
            last_stroke: HashSet::new(),
            blend: BlendPipeline::new(gpu, LAYER_FORMAT),
            levels,
            mip_layout,
            mip,
            sampler: util::linear_sampler(gpu, wgpu::AddressMode::ClampToEdge),
            merge: MergePipeline::new(gpu, LAYER_FORMAT),
            scratch_in,
            scratch_in_view,
            scratch_out,
            scratch_out_view,
            blank_tex,
            blank_view,
            rendered_last: 0,
            above_cached: true,
            split: (usize::MAX, 0),
        }
    }

    pub fn canvas(&self) -> UVec2 {
        self.canvas
    }

    /// The canvas-sized composite (mip 0 is the full-resolution image).
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.full_view
    }

    /// Number of tiles whose final composite was redrawn by the last `render`.
    pub fn tiles_rendered_last(&self) -> usize {
        self.rendered_last
    }

    /// Marks tiles of any layer as changed (caches and final).
    pub fn invalidate(&mut self, tiles: impl IntoIterator<Item = TileKey>) {
        for t in tiles {
            self.dirty.insert(t);
            self.cache_dirty.insert(t);
        }
    }

    /// Marks tiles of the active layer as changed (final only; caches stay valid).
    pub fn invalidate_active(&mut self, tiles: impl IntoIterator<Item = TileKey>) {
        self.dirty.extend(tiles);
    }

    pub fn invalidate_all(&mut self) {
        self.all_dirty = true;
    }

    pub fn set_active(&mut self, id: crate::doc::LayerId) {
        if Some(id) != self.active || self.active_index.is_some() {
            self.active = Some(id);
            self.active_index = None;
            self.all_dirty = true;
        }
    }

    /// Positional variant (tests and tools that do not model layer ids).
    pub fn set_active_index(&mut self, idx: usize) {
        if Some(idx) != self.active_index || self.active.is_some() {
            self.active_index = Some(idx);
            self.active = None;
            self.all_dirty = true;
        }
    }

    /// Blends one source onto level `lv`'s accumulator (`cur`; `start`, or transparent, before the
    /// first blend).
    #[allow(clippy::too_many_arguments)]
    fn push(
        &self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        lv: usize,
        cur: &mut Option<usize>,
        start: Option<&wgpu::TextureView>,
        src: &wgpu::TextureView,
        mode: BlendMode,
        opacity: f32,
        mask: Option<&wgpu::TextureView>,
    ) {
        let level = &self.levels[lv];
        let out = cur.map_or(0, |c| 1 - c);
        let dst = match *cur {
            Some(c) => &level.acc_views[c],
            None => start.unwrap_or(&self.blank_view),
        };
        self.blend.encode(gpu, enc, dst, src, mask, None, &level.acc_views[out], mode, opacity);
        *cur = Some(out);
    }

    /// Renders one item at level `lv` into something to blend: (source, mode, opacity, mask).
    /// Groups and clipping groups render into textures of deeper levels.
    #[allow(clippy::too_many_arguments)]
    fn render_item<'s>(
        &'s self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        lv: usize,
        layers: &'s [LayerView<'s>],
        item: &Item,
        key: TileKey,
        active: Option<(usize, &'s wgpu::TextureView, bool)>,
    ) -> Option<(&'s wgpu::TextureView, BlendMode, f32, Option<&'s wgpu::TextureView>)> {
        if lv + 1 >= self.levels.len() {
            return None;
        }
        match item {
            Item::Layer(i) => {
                let l = &layers[*i];
                if !l.shows() {
                    return None;
                }
                let pixel = l.tiles.get(key).map(|t| &t.view);
                let mask = l.mask.and_then(|m| m.get(key)).map(|t| &t.view);
                let (src, mask) = match active {
                    Some((a, v, false)) if a == *i => (v, mask),
                    // Painting the mask: a disabled mask (None) shows nothing of it.
                    Some((a, v, true)) if a == *i => (pixel?, l.mask.map(|_| v)),
                    _ => (pixel?, mask),
                };
                Some((src, l.blend, l.opacity, mask))
            }
            Item::Group { view, children } => {
                let g = &layers[*view];
                if !g.shows() {
                    return None;
                }
                let r = self.eval_items(gpu, enc, lv + 1, None, layers, children, key, active)?;
                let mask = g.mask.and_then(|m| m.get(key)).map(|t| &t.view);
                Some((&self.levels[lv + 1].acc_views[r], g.blend, g.opacity, mask))
            }
            Item::Clip { base, clipped } => {
                let (src, mode, opacity, mask) = self.render_item(gpu, enc, lv + 1, layers, base, key, active)?;
                let iso = &self.levels[lv].iso_views;
                // Isolated: the masked base at full opacity, then clipped items inside its alpha.
                self.blend.encode(gpu, enc, &self.blank_view, src, mask, None, &iso[0], BlendMode::Normal, 1.0);
                let mut cur: Option<usize> = None;
                for c in clipped {
                    let Some((csrc, cmode, cop, cmask)) = self.render_item(gpu, enc, lv + 1, layers, c, key, active) else { continue };
                    let out = cur.map_or(1, |k| 3 - k);
                    self.blend.encode(gpu, enc, &iso[cur.unwrap_or(0)], csrc, cmask, Some(&iso[0]), &iso[out], cmode, cop);
                    cur = Some(out);
                }
                Some((&iso[cur.unwrap_or(0)], mode, opacity, None))
            }
        }
    }

    /// Composites `items` onto `start` for one tile at level `lv`; returns the accumulator index
    /// holding the result, or `None` when nothing was drawn. `active` overrides one layer's source
    /// (the active layer merged with the live stroke), or its mask when `.2` is true.
    #[allow(clippy::too_many_arguments)]
    fn eval_items<'s>(
        &'s self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        lv: usize,
        start: Option<&wgpu::TextureView>,
        layers: &'s [LayerView<'s>],
        items: &[Item],
        key: TileKey,
        active: Option<(usize, &'s wgpu::TextureView, bool)>,
    ) -> Option<usize> {
        let mut cur = None;
        for item in items {
            if let Some((src, mode, opacity, mask)) = self.render_item(gpu, enc, lv, layers, item, key, active) {
                self.push(gpu, enc, lv, &mut cur, start, src, mode, opacity, mask);
            }
        }
        cur
    }

    /// Rebuilds one cache tile from `items`; removes it when nothing is there.
    fn rebuild_cache(gpu: &GpuContext, this: &Self, cache: &mut TileGrid, layers: &[LayerView], items: &[Item], key: TileKey, enc: &mut wgpu::CommandEncoder) {
        let Some(result) = this.eval_items(gpu, enc, 0, None, layers, items, key, None) else {
            cache.remove(key);
            return;
        };
        let tile = cache.get_or_alloc(gpu, key);
        enc.copy_texture_to_texture(this.levels[0].acc[result].as_image_copy(), tile.texture.as_image_copy(), TILE_EXTENT);
    }

    pub fn render(&mut self, gpu: &GpuContext, layers: &[LayerView], live: &[&StrokeRenderer], live_on_mask: bool) {
        let all = TileGrid::new(LAYER_FORMAT, self.canvas);
        let full = all.canvas_rect();
        let active = self
            .active
            .and_then(|id| layers.iter().position(|l| l.id == id))
            .or(self.active_index)
            .unwrap_or(0)
            .min(layers.len().saturating_sub(1));
        let all_items = items_under(layers, None);
        // The active layer's item (a clipping group when it is a base or clipped) is composited
        // live; the items below are cached, and the items above too while they are all plain.
        let ai = all_items.iter().position(|it| it.contains(active)).unwrap_or(0);
        let below_items = &all_items[..ai.min(all_items.len())];
        let active_item = all_items.get(ai..ai + 1).unwrap_or(&[]);
        let above_items = all_items.get(ai + 1..).unwrap_or(&[]);
        let above_cached = above_items.iter().all(|it| it.plain(layers));
        if self.split != (ai, all_items.len()) {
            self.split = (ai, all_items.len());
            self.all_dirty = true;
        }
        if above_cached != self.above_cached {
            self.above_cached = above_cached;
            self.all_dirty = true;
        }
        if self.all_dirty {
            let keys: Vec<TileKey> = all.tiles_for_rect(full).collect();
            self.dirty.extend(keys.iter().copied());
            self.cache_dirty.extend(keys);
            self.all_dirty = false;
        }
        let stroke_tiles: HashSet<TileKey> = live.iter().flat_map(|s| s.touched_tiles()).collect();
        let mut todo: HashSet<TileKey> = std::mem::take(&mut self.dirty);
        todo.extend(stroke_tiles.iter().copied());
        todo.extend(self.last_stroke.drain());
        self.last_stroke = stroke_tiles;

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let cache_keys: Vec<TileKey> = self.cache_dirty.drain().collect();
        let mut below = std::mem::replace(&mut self.below, TileGrid::new(LAYER_FORMAT, self.canvas));
        let mut above = std::mem::replace(&mut self.above, TileGrid::new(LAYER_FORMAT, self.canvas));
        for &key in &cache_keys {
            Self::rebuild_cache(gpu, self, &mut below, layers, below_items, key, &mut enc);
            if above_cached {
                Self::rebuild_cache(gpu, self, &mut above, layers, above_items, key, &mut enc);
            } else {
                above.remove(key);
            }
        }
        self.below = below;
        self.above = above;

        let mut keys: Vec<TileKey> = todo.into_iter().collect();
        keys.sort();
        let mut union: Option<IRect> = None;
        for &key in &keys {
            let active_layer = layers.get(active);
            // The live stroke (committed, then predicted) merged into the active layer's pixels, or
            // into its mask while the mask is being painted.
            let pixel_tile = active_layer.and_then(|l| l.tiles.get(key));
            let mask_tile = active_layer.and_then(|l| l.mask).and_then(|m| m.get(key));
            let active_tile = if live_on_mask { mask_tile } else { pixel_tile };
            let mut active_src = active_tile.map(|t| &t.view);
            let mut have_scratch_out = false;
            for s in live {
                let Some(stroke_view) = s.stroke_view(key) else { continue };
                let input = if have_scratch_out {
                    enc.copy_texture_to_texture(self.scratch_out.as_image_copy(), self.scratch_in.as_image_copy(), TILE_EXTENT);
                    &self.scratch_in_view
                } else if let Some(t) = active_tile {
                    enc.copy_texture_to_texture(t.texture.as_image_copy(), self.scratch_in.as_image_copy(), TILE_EXTENT);
                    &self.scratch_in_view
                } else {
                    &self.blank_view
                };
                // The merge pass overwrites every pixel of scratch_out.
                self.merge.encode(gpu, &mut enc, input, stroke_view, &self.scratch_out_view, merge_mode(s.mode()), s.opacity(), s.alpha_lock(), s.merge_texture(key), s.clip_for(key));
                have_scratch_out = true;
                active_src = Some(&self.scratch_out_view);
            }

            let start = self.below.get(key);
            let override_src = active_src.filter(|_| !live.is_empty() || live_on_mask).map(|v| (active, v, live_on_mask));
            let start_view = start.map(|t| &t.view);
            let mut cur = None;
            for item in active_item {
                if let Some((src, mode, op, mask)) = self.render_item(gpu, &mut enc, 0, layers, item, key, override_src) {
                    self.push(gpu, &mut enc, 0, &mut cur, start_view, src, mode, op, mask);
                }
            }
            if above_cached {
                if let Some(t) = self.above.get(key) {
                    self.push(gpu, &mut enc, 0, &mut cur, start_view, &t.view, BlendMode::Normal, 1.0, None);
                }
            } else {
                for item in above_items {
                    if let Some((src, mode, op, mask)) = self.render_item(gpu, &mut enc, 0, layers, item, key, None) {
                        self.push(gpu, &mut enc, 0, &mut cur, start_view, src, mode, op, mask);
                    }
                }
            }
            let result = cur;
            let src_tex = match result {
                Some(i) => &self.levels[0].acc[i],
                None => start.map_or(&self.blank_tex, |t| &t.texture),
            };
            let origin = key.origin();
            let rect = key.rect().intersect(&full);
            enc.copy_texture_to_texture(
                src_tex.as_image_copy(),
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: origin.x as u32, y: origin.y as u32, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d { width: rect.width() as u32, height: rect.height() as u32, depth_or_array_layers: 1 },
            );
            union = Some(match union {
                None => rect,
                Some(u) => IRect { min: u.min.min(rect.min), max: u.max.max(rect.max) },
            });
        }
        if let Some(u) = union {
            self.encode_mips(gpu, &mut enc, u);
        }
        gpu.queue.submit([enc.finish()]);
        self.rendered_last = keys.len();
    }

    fn encode_mips(&self, gpu: &GpuContext, enc: &mut wgpu::CommandEncoder, rect: IRect) {
        let mut r = rect;
        for level in 1..self.mip_views.len() {
            let size = (self.canvas >> level as u32).max(UVec2::ONE);
            r = IRect {
                min: (r.min / 2).max(IVec2::ZERO),
                max: ((r.max + IVec2::ONE) / 2).min(size.as_ivec2()),
            };
            if r.is_empty() {
                break;
            }
            let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mip"),
                layout: &self.mip_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&self.mip_views[level - 1]) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            let mut pass = util::load_pass(enc, "mip", &self.mip_views[level]);
            pass.set_scissor_rect(r.min.x as u32, r.min.y as u32, r.width() as u32, r.height() as u32);
            pass.set_pipeline(&self.mip);
            pass.set_bind_group(0, &bg, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
