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
    pub tiles: &'a TileGrid,
    pub visible: bool,
    pub opacity: f32,
    pub blend: BlendMode,
    /// Layer mask (alpha = hidden amount), when present and enabled.
    pub mask: Option<&'a TileGrid>,
}

impl LayerView<'_> {
    fn shows(&self) -> bool {
        self.visible && self.opacity > 0.0
    }

    /// Composites like a plain "over" (cacheable above the active layer).
    fn plain(&self) -> bool {
        self.blend == BlendMode::Normal && self.mask.is_none()
    }
}

const TILE_EXTENT: wgpu::Extent3d = wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 };

pub struct Compositor {
    canvas: UVec2,
    active: usize,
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
    /// Ping-pong tiles for blend chains.
    acc: [wgpu::Texture; 2],
    acc_views: [wgpu::TextureView; 2],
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

        let acc_usage = wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST;
        let acc = [tile_tex(gpu, "blend acc 0", acc_usage), tile_tex(gpu, "blend acc 1", acc_usage)];
        let acc_views = [acc[0].create_view(&Default::default()), acc[1].create_view(&Default::default())];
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
            active: 0,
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
            acc,
            acc_views,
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

    pub fn set_active(&mut self, idx: usize) {
        if idx != self.active {
            self.active = idx;
            self.all_dirty = true;
        }
    }

    /// Blends `steps` (source view, mode, opacity, mask view) in order onto `start` (transparent
    /// when `None`); returns the index of the accumulator tile that holds the result, or `None`
    /// when nothing was drawn (the result is `start`).
    fn chain(
        &self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        start: Option<&wgpu::TextureView>,
        steps: &[(&wgpu::TextureView, BlendMode, f32, Option<&wgpu::TextureView>)],
    ) -> Option<usize> {
        let mut cur: Option<usize> = None;
        for &(src, mode, opacity, mask) in steps {
            let out = cur.map_or(0, |c| 1 - c);
            let dst = match cur {
                Some(c) => &self.acc_views[c],
                None => start.unwrap_or(&self.blank_view),
            };
            self.blend.encode(gpu, enc, dst, src, mask, None, &self.acc_views[out], mode, opacity);
            cur = Some(out);
        }
        cur
    }

    /// Rebuilds one cache tile from `layers`; removes it when nothing is there.
    fn rebuild_cache(gpu: &GpuContext, this: &Self, cache: &mut TileGrid, layers: &[LayerView], key: TileKey, enc: &mut wgpu::CommandEncoder) {
        let steps: Vec<_> = layers
            .iter()
            .filter(|l| l.shows())
            .filter_map(|l| l.tiles.get(key).map(|t| (&t.view, l.blend, l.opacity, l.mask.and_then(|m| m.get(key)).map(|m| &m.view))))
            .collect();
        let Some(result) = this.chain(gpu, enc, None, &steps) else {
            cache.remove(key);
            return;
        };
        let tile = cache.get_or_alloc(gpu, key);
        enc.copy_texture_to_texture(this.acc[result].as_image_copy(), tile.texture.as_image_copy(), TILE_EXTENT);
    }

    /// Recomputes dirty tiles (and the live stroke's tiles) and their mips.
    /// `live_on_mask`: the live stroke paints the active layer's mask, not its pixels.
    pub fn render(&mut self, gpu: &GpuContext, layers: &[LayerView], live: &[&StrokeRenderer], live_on_mask: bool) {
        let all = TileGrid::new(LAYER_FORMAT, self.canvas);
        let full = all.canvas_rect();
        let active = self.active.min(layers.len().saturating_sub(1));
        let (below_layers, rest) = layers.split_at(active.min(layers.len()));
        let above_layers = rest.get(1..).unwrap_or(&[]);
        // The above cache is an "over" composite: valid only while every layer above is plain.
        let above_cached = above_layers.iter().all(LayerView::plain);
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
            Self::rebuild_cache(gpu, self, &mut below, below_layers, key, &mut enc);
            if above_cached {
                Self::rebuild_cache(gpu, self, &mut above, above_layers, key, &mut enc);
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
                self.merge.encode(gpu, &mut enc, input, stroke_view, &self.scratch_out_view, merge_mode(s.mode()), s.opacity(), s.alpha_lock(), s.merge_texture(key));
                have_scratch_out = true;
                active_src = Some(&self.scratch_out_view);
            }

            let mut steps = Vec::new();
            if let Some(l) = active_layer.filter(|l| l.shows()) {
                if live_on_mask {
                    // A disabled mask (mask = None) shows nothing of the mask being painted.
                    if let Some(px) = pixel_tile {
                        steps.push((&px.view, l.blend, l.opacity, l.mask.and(active_src)));
                    }
                } else if let Some(src) = active_src {
                    steps.push((src, l.blend, l.opacity, mask_tile.map(|m| &m.view)));
                }
            }
            if above_cached {
                if let Some(t) = self.above.get(key) {
                    steps.push((&t.view, BlendMode::Normal, 1.0, None));
                }
            } else {
                for l in above_layers.iter().filter(|l| l.shows()) {
                    if let Some(t) = l.tiles.get(key) {
                        steps.push((&t.view, l.blend, l.opacity, l.mask.and_then(|m| m.get(key)).map(|m| &m.view)));
                    }
                }
            }
            let start = self.below.get(key);
            let result = self.chain(gpu, &mut enc, start.map(|t| &t.view), &steps);
            let src_tex = match result {
                Some(i) => &self.acc[i],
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
