//! Renders a stroke's dabs into a per-stroke buffer and merges it into a layer on pen-up.
//!
//! Dabs accumulate in an RGBA16F buffer on touched tiles only (average colour + transmittance, see
//! shaders/dab.wgsl). The
//! stroke's opacity is applied once at merge time, so a stroke never exceeds its opacity and a soft,
//! low-flow brush still reaches it without 8-bit banding.

use crate::brush::{DabBlend, DabParams, TextureMode};
use crate::geom::IRect;
use crate::gpu::dab_pipeline::{DabInstance, DabPipeline, DabUniforms, MAX_DABS_PER_PASS};
use crate::gpu::merge_pipeline::{Clip, MergeMode, MergePipeline, MergeTexture};
use crate::gpu::{GpuContext, TileGrid, TileKey, TILE};
use glam::{IVec2, UVec2};
use std::collections::{BTreeMap, HashMap, HashSet};
use wgpu::util::DeviceExt;

pub const STROKE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const LAYER_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Tip and grain images are square, this many px on a side.
pub const ATLAS_SIZE: u32 = 256;

/// A square 8-bit grayscale image.
#[derive(Clone, Debug, PartialEq)]
pub struct GrayImage {
    pub size: u32,
    pub data: Vec<u8>,
}

/// Which tip a draw uses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TipRef {
    Round { hardness: f32 },
    Bitmap { index: u32, flip_x: bool, flip_y: bool },
}

/// Grain settings for a draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureRef {
    pub index: u32,
    pub scale: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub mode: TextureMode,
    /// True: grain modulates every dab (with each dab's depth). False: grain is applied once to the
    /// accumulated stroke at merge time with `depth`, so overlapping dabs never fill it in.
    pub each_tip: bool,
    pub depth: f32,
}

/// Bitmap tips (mipmapped) and grain textures as GPU texture arrays.
pub struct TipAtlas {
    tips: wgpu::TextureView,
    grains: wgpu::TextureView,
    tip_names: HashMap<String, u32>,
    grain_names: HashMap<String, u32>,
}

fn downsample(img: &[u8], size: u32) -> Vec<u8> {
    let half = size / 2;
    let mut out = vec![0u8; (half * half) as usize];
    for y in 0..half {
        for x in 0..half {
            let at = |dx: u32, dy: u32| img[((2 * y + dy) * size + 2 * x + dx) as usize] as u32;
            out[(y * half + x) as usize] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
        }
    }
    out
}

fn upload_array(gpu: &GpuContext, images: &[GrayImage], mips: bool, label: &str) -> wgpu::TextureView {
    // At least 2 layers: GLES treats a 1-layer array texture as a plain 2D texture.
    let layers = images.len().max(2) as u32;
    let mip_count = if mips { ATLAS_SIZE.ilog2() + 1 } else { 1 };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: ATLAS_SIZE, height: ATLAS_SIZE, depth_or_array_layers: layers },
        mip_level_count: mip_count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, img) in images.iter().enumerate() {
        assert_eq!(img.size, ATLAS_SIZE, "tip/grain images must be {ATLAS_SIZE}px");
        let mut level = img.data.clone();
        let mut size = ATLAS_SIZE;
        for mip in 0..mip_count {
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: mip,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                    aspect: wgpu::TextureAspect::All,
                },
                &level,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size), rows_per_image: Some(size) },
                wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
            );
            if size > 1 {
                level = downsample(&level, size);
                size /= 2;
            }
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl TipAtlas {
    pub fn new(gpu: &GpuContext, tips: &[(String, GrayImage)], grains: &[(String, GrayImage)]) -> Self {
        let imgs = |v: &[(String, GrayImage)]| v.iter().map(|(_, i)| i.clone()).collect::<Vec<_>>();
        let names = |v: &[(String, GrayImage)]| v.iter().enumerate().map(|(i, (n, _))| (n.clone(), i as u32)).collect();
        Self {
            tips: upload_array(gpu, &imgs(tips), true, "tips"),
            grains: upload_array(gpu, &imgs(grains), false, "grains"),
            tip_names: names(tips),
            grain_names: names(grains),
        }
    }

    pub fn empty(gpu: &GpuContext) -> Self {
        Self::new(gpu, &[], &[])
    }

    pub fn tip_index(&self, name: &str) -> Option<u32> {
        self.tip_names.get(name).copied()
    }

    pub fn grain_index(&self, name: &str) -> Option<u32> {
        self.grain_names.get(name).copied()
    }
}

/// Ping-pong pair of stroke-buffer textures for one tile.
struct StrokeTile {
    views: [wgpu::TextureView; 2],
    /// Index of the view holding the current state; `None` until the first pass (state = blank).
    cur: Option<usize>,
}

pub struct StrokeRenderer {
    dab: DabPipeline,
    merge: MergePipeline,
    atlas: TipAtlas,
    canvas: UVec2,
    tiles: HashMap<TileKey, StrokeTile>,
    /// Stroke-buffer state of an untouched pixel: no colour, transmittance 1.
    blank: wgpu::TextureView,
    mode: DabBlend,
    opacity: f32,
    alpha_lock: bool,
    stroke_texture: Option<TextureRef>,
    scratch: wgpu::Texture,
    scratch_view: wgpu::TextureView,
    /// The selection this stroke is clipped to (a copy taken when the stroke starts).
    clip: Option<std::sync::Arc<HashMap<TileKey, (wgpu::Texture, wgpu::TextureView)>>>,
}

fn merge_mode(b: DabBlend) -> MergeMode {
    match b {
        DabBlend::Normal => MergeMode::Normal,
        DabBlend::Multiply => MergeMode::Multiply,
        DabBlend::Erase => MergeMode::Erase,
    }
}

fn tile_texture(gpu: &GpuContext, format: wgpu::TextureFormat, usage: wgpu::TextureUsages, label: &str) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

impl StrokeRenderer {
    pub fn new(gpu: &GpuContext, atlas: TipAtlas) -> Self {
        let scratch = tile_texture(gpu, LAYER_FORMAT, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, "merge scratch");
        let scratch_view = scratch.create_view(&Default::default());
        let blank = tile_texture(gpu, STROKE_FORMAT, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, "blank stroke");
        let blank_view = blank.create_view(&Default::default());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear blank"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &blank_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        gpu.queue.submit([enc.finish()]);
        Self {
            dab: DabPipeline::new(gpu, STROKE_FORMAT),
            merge: MergePipeline::new(gpu, LAYER_FORMAT),
            atlas,
            canvas: UVec2::ONE,
            tiles: HashMap::new(),
            blank: blank_view,
            mode: DabBlend::Normal,
            opacity: 1.0,
            alpha_lock: false,
            stroke_texture: None,
            scratch,
            scratch_view,
            clip: None,
        }
    }

    /// Clips the stroke to `selection` (a GPU copy of its tiles, so the document can change while
    /// the stroke is drawn); `None` = no clipping. Call after [`Self::begin`].
    pub fn set_clip(&mut self, gpu: &GpuContext, selection: Option<&TileGrid>) {
        self.clip = selection.map(|grid| {
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            let mut out = HashMap::new();
            for k in grid.keys() {
                let Some(tile) = grid.get(*k) else { continue };
                let tex = tile_texture(gpu, grid.format(), wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, "stroke clip");
                enc.copy_texture_to_texture(tile.texture.as_image_copy(), tex.as_image_copy(), wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 });
                let view = tex.create_view(&Default::default());
                out.insert(*k, (tex, view));
            }
            gpu.queue.submit([enc.finish()]);
            std::sync::Arc::new(out)
        });
    }

    /// Uses `other`'s clip (the predicted tail shares the stroke's selection copy).
    pub fn share_clip(&mut self, other: &StrokeRenderer) {
        self.clip = other.clip.clone();
    }

    /// The clip for one tile.
    pub fn clip_for(&self, key: TileKey) -> Clip<'_> {
        match &self.clip {
            None => Clip::None,
            Some(tiles) => tiles.get(&key).map_or(Clip::Outside, |(_, v)| Clip::Tile(v)),
        }
    }

    pub fn atlas(&self) -> &TipAtlas {
        &self.atlas
    }

    pub fn merge_pipeline(&self) -> &MergePipeline {
        &self.merge
    }

    /// Starts a new stroke, discarding any previous stroke buffer.
    pub fn begin(&mut self, _gpu: &GpuContext, canvas: UVec2, mode: DabBlend, opacity: f32, alpha_lock: bool) {
        self.canvas = canvas;
        self.tiles.clear();
        self.mode = mode;
        self.opacity = opacity.clamp(0.0, 1.0);
        self.alpha_lock = alpha_lock;
        self.stroke_texture = None;
        self.clip = None;
    }

    /// Grain for the merge pass, when the brush textures the whole stroke.
    pub fn merge_texture(&self, key: TileKey) -> Option<MergeTexture<'_>> {
        self.stroke_texture.map(|texture| MergeTexture { grains: &self.atlas.grains, texture, tile_origin: key.origin() })
    }

    pub fn mode(&self) -> DabBlend {
        self.mode
    }

    pub fn opacity(&self) -> f32 {
        self.opacity
    }

    pub fn alpha_lock(&self) -> bool {
        self.alpha_lock
    }

    pub fn touched_tiles(&self) -> HashSet<TileKey> {
        self.tiles.keys().copied().collect()
    }

    /// Current stroke-buffer state of a tile: rgb = average colour, a = transmittance.
    pub fn stroke_view(&self, key: TileKey) -> Option<&wgpu::TextureView> {
        let t = self.tiles.get(&key)?;
        Some(t.cur.map_or(&self.blank, |i| &t.views[i]))
    }

    /// Accumulates dabs into the stroke buffer, allocating only tiles they touch inside the canvas.
    pub fn add_dabs(&mut self, gpu: &GpuContext, dabs: &[DabParams], tip: TipRef, texture: Option<TextureRef>) {
        if dabs.is_empty() {
            return;
        }
        let bounds = TileGrid::new(LAYER_FORMAT, self.canvas);
        // Group dabs by tile, keeping dab order within each tile.
        let mut per_tile: BTreeMap<TileKey, Vec<DabInstance>> = BTreeMap::new();
        for d in dabs {
            let ext = d.diameter.max(1.0) * 0.5 + 2.0;
            let r = IRect {
                min: IVec2::new((d.pos.x - ext).floor() as i32, (d.pos.y - ext).floor() as i32),
                max: IVec2::new((d.pos.x + ext).ceil() as i32, (d.pos.y + ext).ceil() as i32),
            };
            for key in bounds.tiles_for_rect(r) {
                per_tile.entry(key).or_default().push(DabInstance {
                    center: d.pos.to_array(),
                    _pad0: [0.0; 2],
                    shape: [d.diameter, d.angle, d.roundness, (d.flow * d.opacity_scale).clamp(0.0, 1.0)],
                    color: d.color,
                    extra: [d.texture_depth, 0.0, 0.0, 0.0],
                });
            }
        }
        let (tip_kind, tip_index, hardness, flip_x, flip_y) = match tip {
            TipRef::Round { hardness } => (0, 0, hardness.clamp(0.0, 1.0), 1.0, 1.0),
            TipRef::Bitmap { index, flip_x, flip_y } => {
                (1, index, 1.0, if flip_x { -1.0 } else { 1.0 }, if flip_y { -1.0 } else { 1.0 })
            }
        };
        if let Some(t) = texture.filter(|t| !t.each_tip) {
            self.stroke_texture = Some(t);
        }
        let texture = texture.filter(|t| t.each_tip);
        let tex = texture.unwrap_or(TextureRef { index: 0, scale: 1.0, brightness: 0.0, contrast: 0.0, mode: TextureMode::Multiply, each_tip: true, depth: 0.0 });
        let base = DabUniforms {
            tip_kind,
            tip_index,
            hardness,
            grain_enabled: texture.is_some() as u32,
            grain_index: tex.index,
            grain_scale: tex.scale.max(0.01),
            brightness: tex.brightness,
            contrast: tex.contrast,
            mode: match tex.mode {
                TextureMode::Multiply => 0,
                TextureMode::Subtract => 1,
                TextureMode::Height => 2,
            },
            flip_x,
            flip_y,
            count: 0,
            tile_origin: [0.0; 2],
            _pad: [0.0; 2],
        };
        let device = &gpu.device;
        let mut enc = device.create_command_encoder(&Default::default());
        for (key, insts) in per_tile {
            if !self.tiles.contains_key(&key) {
                let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT;
                let views = [0, 1].map(|_| tile_texture(gpu, STROKE_FORMAT, usage, "stroke tile").create_view(&Default::default()));
                self.tiles.insert(key, StrokeTile { views, cur: None });
            }
            let o = key.origin();
            for chunk in insts.chunks(MAX_DABS_PER_PASS) {
                let u = DabUniforms { count: chunk.len() as u32, tile_origin: [o.x as f32, o.y as f32], ..base };
                let mut dab_data = vec![DabInstance::default(); MAX_DABS_PER_PASS];
                dab_data[..chunk.len()].copy_from_slice(chunk);
                let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("dab params"),
                    contents: bytemuck::bytes_of(&u),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                let dbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("dabs"),
                    contents: bytemuck::cast_slice(&dab_data),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
                let tile = self.tiles.get_mut(&key).expect("tile allocated above");
                let src = tile.cur.map_or(&self.blank, |i| &tile.views[i]);
                let dst_index = tile.cur.map_or(0, |i| 1 - i);
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("dab"),
                    layout: &self.dab.layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: dbuf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(src) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&self.atlas.tips) },
                        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&self.atlas.grains) },
                        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.dab.sampler_clamp) },
                        wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(&self.dab.sampler_repeat) },
                    ],
                });
                {
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("dabs"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &tile.views[dst_index],
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    pass.set_pipeline(&self.dab.pipeline);
                    pass.set_bind_group(0, &bg, &[]);
                    pass.draw(0..3, 0..1);
                }
                tile.cur = Some(dst_index);
            }
        }
        gpu.queue.submit([enc.finish()]);
    }

    /// Merges the stroke buffer into `layer` (one pass per touched tile) and clears the stroke.
    pub fn merge_into(&mut self, gpu: &GpuContext, layer: &mut TileGrid) {
        let mut keys: Vec<TileKey> = self.tiles.keys().copied().collect();
        keys.sort();
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        for key in keys {
            if self.mode == DabBlend::Erase && layer.get(key).is_none() {
                continue;
            }
            let Some(stroke_view) = self.stroke_view(key) else { continue };
            // Outside the selection nothing lands (and no empty tile is created).
            if matches!(self.clip_for(key), Clip::Outside) {
                continue;
            }
            let layer_tile = layer.get_or_alloc(gpu, key);
            enc.copy_texture_to_texture(
                layer_tile.texture.as_image_copy(),
                self.scratch.as_image_copy(),
                wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
            );
            let tex = self.merge_texture(key);
            let clip = self.clip_for(key);
            self.merge.encode(gpu, &mut enc, &self.scratch_view, stroke_view, &layer_tile.view, merge_mode(self.mode), self.opacity, self.alpha_lock, tex, clip);
        }
        gpu.queue.submit([enc.finish()]);
        self.cancel();
    }

    /// Drops the stroke buffer without merging.
    pub fn cancel(&mut self) {
        self.tiles.clear();
    }
}
