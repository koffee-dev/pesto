//! Layer compositing with cached "below" and "above" composites of the active layer.
//!
//! A frame composites three things per dirty tile: below + (active layer merged with the live
//! stroke) + above. The result lives in one canvas-sized mipmapped texture (no tile seams when the
//! view is rotated or zoomed out). Only dirty tiles and the live stroke's tiles are recomputed.

use super::merge_pipeline::{MergeMode, MergePipeline};
use super::util::{self, OVER};
use super::{GpuContext, TileGrid, TileKey, TILE};
use crate::brush::DabBlend;
use crate::geom::IRect;
use crate::stroke_render::{StrokeRenderer, LAYER_FORMAT};
use bytemuck::{Pod, Zeroable};
use glam::{IVec2, UVec2};
use std::collections::HashSet;

/// One layer as the compositor sees it (bottom to top order in the slice).
pub struct LayerView<'a> {
    pub tiles: &'a TileGrid,
    pub visible: bool,
    pub opacity: f32,
}

const TILE_EXTENT: wgpu::Extent3d = wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 };

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct TileDraw {
    origin: [f32; 2],
    opacity: f32,
    _pad: f32,
}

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
    tile_layout: wgpu::BindGroupLayout,
    replace: wgpu::RenderPipeline,
    over: wgpu::RenderPipeline,
    mip_layout: wgpu::BindGroupLayout,
    mip: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    merge: MergePipeline,
    scratch_in: wgpu::Texture,
    scratch_in_view: wgpu::TextureView,
    scratch_out: wgpu::Texture,
    scratch_out_view: wgpu::TextureView,
    blank_view: wgpu::TextureView,
    rendered_last: usize,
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
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let full_view = texture.create_view(&Default::default());
        let mip_views = (0..mip_count)
            .map(|l| texture.create_view(&wgpu::TextureViewDescriptor { base_mip_level: l, mip_level_count: Some(1), ..Default::default() }))
            .collect();

        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/composite.wgsl"));
        let tile_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite tile"),
            entries: &[util::uniform_entry(0, wgpu::ShaderStages::FRAGMENT), util::texture_entry(1, wgpu::TextureViewDimension::D2, false)],
        });
        let replace = util::pipeline(gpu, "composite replace", &module, "vs_full", "fs_tile", &tile_layout, LAYER_FORMAT, None);
        let over = util::pipeline(gpu, "composite over", &module, "vs_full", "fs_tile", &tile_layout, LAYER_FORMAT, Some(OVER));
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
        let blank_view = tile_tex(gpu, "transparent tile", wgpu::TextureUsages::TEXTURE_BINDING).create_view(&Default::default());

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
            tile_layout,
            replace,
            over,
            mip_layout,
            mip,
            sampler: util::linear_sampler(gpu, wgpu::AddressMode::ClampToEdge),
            merge: MergePipeline::new(gpu, LAYER_FORMAT),
            scratch_in,
            scratch_in_view,
            scratch_out,
            scratch_out_view,
            blank_view,
            rendered_last: 0,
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

    fn draw_tile(&self, gpu: &GpuContext, pass: &mut wgpu::RenderPass, pipeline: &wgpu::RenderPipeline, src: &wgpu::TextureView, origin: IVec2, opacity: f32) {
        let u = util::uniform_buffer(gpu, "tile draw", &TileDraw { origin: [origin.x as f32, origin.y as f32], opacity, _pad: 0.0 });
        let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tile draw"),
            layout: &self.tile_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(src) },
            ],
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Rebuilds one cache tile from `layers`; removes it when nothing is there.
    fn rebuild_cache(gpu: &GpuContext, this: &Self, cache: &mut TileGrid, layers: &[LayerView], key: TileKey, enc: &mut wgpu::CommandEncoder) {
        let present: Vec<&LayerView> = layers.iter().filter(|l| l.visible && l.opacity > 0.0 && l.tiles.get(key).is_some()).collect();
        if present.is_empty() {
            cache.remove(key);
            return;
        }
        let view = &cache.get_or_alloc(gpu, key).view;
        let mut pass = util::color_pass(enc, "cache tile", view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        for l in present {
            let src = &l.tiles.get(key).expect("filtered above").view;
            this.draw_tile(gpu, &mut pass, &this.over, src, IVec2::ZERO, l.opacity);
        }
    }

    /// Recomputes dirty tiles (and the live stroke's tiles) and their mips.
    pub fn render(&mut self, gpu: &GpuContext, layers: &[LayerView], live: &[&StrokeRenderer]) {
        let all = TileGrid::new(LAYER_FORMAT, self.canvas);
        let full = all.canvas_rect();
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
        let active = self.active.min(layers.len().saturating_sub(1));

        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let cache_keys: Vec<TileKey> = self.cache_dirty.drain().collect();
        let (below_layers, rest) = layers.split_at(active.min(layers.len()));
        let above_layers = rest.get(1..).unwrap_or(&[]);
        let mut below = std::mem::replace(&mut self.below, TileGrid::new(LAYER_FORMAT, self.canvas));
        let mut above = std::mem::replace(&mut self.above, TileGrid::new(LAYER_FORMAT, self.canvas));
        for &key in &cache_keys {
            Self::rebuild_cache(gpu, self, &mut below, below_layers, key, &mut enc);
            Self::rebuild_cache(gpu, self, &mut above, above_layers, key, &mut enc);
        }
        self.below = below;
        self.above = above;

        let mut keys: Vec<TileKey> = todo.into_iter().collect();
        keys.sort();
        let mut union: Option<IRect> = None;
        for &key in &keys {
            let active_layer = layers.get(active);
            // Active layer merged with each live stroke (committed, then predicted) on this tile.
            let active_tile = active_layer.and_then(|l| l.tiles.get(key));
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

            let origin = key.origin();
            let rect = key.rect().intersect(&full);
            {
                let mut pass = util::load_pass(&mut enc, "composite tile", &self.mip_views[0]);
                pass.set_viewport(origin.x as f32, origin.y as f32, TILE as f32, TILE as f32, 0.0, 1.0);
                pass.set_scissor_rect(rect.min.x as u32, rect.min.y as u32, rect.width() as u32, rect.height() as u32);
                let below_src = self.below.get(key).map_or(&self.blank_view, |t| &t.view);
                self.draw_tile(gpu, &mut pass, &self.replace, below_src, origin, 1.0);
                if let (Some(l), Some(src)) = (active_layer, active_src) {
                    if l.visible && l.opacity > 0.0 {
                        self.draw_tile(gpu, &mut pass, &self.over, src, origin, l.opacity);
                    }
                }
                if let Some(t) = self.above.get(key) {
                    self.draw_tile(gpu, &mut pass, &self.over, &t.view, origin, 1.0);
                }
            }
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
