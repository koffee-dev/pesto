//! Stroke buffer -> layer merge (also used by the compositor to show a live stroke).

use super::GpuContext;
use crate::brush::TextureMode;
use crate::stroke_render::TextureRef;
use bytemuck::{Pod, Zeroable};
use glam::IVec2;
use wgpu::util::DeviceExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum MergeMode {
    Normal = 0,
    Multiply = 1,
    Erase = 2,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    mode: u32,
    alpha_lock: u32,
    opacity: f32,
    grain_enabled: u32,
    tile_origin: [f32; 2],
    grain_index: u32,
    grain_mode: u32,
    grain_scale: f32,
    brightness: f32,
    contrast: f32,
    depth: f32,
    clip: u32,
    _pad: [u32; 3],
}

/// Where a stroke may land: everywhere, or inside a selection tile (`Outside` = this tile has no
/// selected pixels, so nothing lands).
#[derive(Clone, Copy)]
pub enum Clip<'a> {
    None,
    Tile(&'a wgpu::TextureView),
    Outside,
}

/// Grain applied to the whole stroke at merge time.
pub struct MergeTexture<'a> {
    pub grains: &'a wgpu::TextureView,
    pub texture: TextureRef,
    pub tile_origin: IVec2,
}

pub struct MergePipeline {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler_repeat: wgpu::Sampler,
    /// Bound when the stroke has no stroke-level texture.
    no_grains: wgpu::TextureView,
    /// Transparent 1×1 bound when there is no selection tile.
    no_selection: wgpu::TextureView,
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl MergePipeline {
    pub fn new(gpu: &GpuContext, target: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/merge.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("merge"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(1),
                tex_entry(2),
                super::util::texture_entry(3, wgpu::TextureViewDimension::D2Array, true),
                super::util::sampler_entry(4),
                tex_entry(5),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("merge"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("merge"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: target, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let no_grains = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("no grains"),
                // 2 layers: GLES treats a 1-layer array texture as a plain 2D texture.
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 2 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let no_selection = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("no selection"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        Self { pipeline, layout, sampler_repeat: super::util::linear_sampler(gpu, wgpu::AddressMode::Repeat), no_grains, no_selection }
    }

    /// Records `out = merge(layer, stroke)` for one 256x256 tile. `layer` and `out` must differ.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        layer: &wgpu::TextureView,
        stroke: &wgpu::TextureView,
        out: &wgpu::TextureView,
        mode: MergeMode,
        opacity: f32,
        alpha_lock: bool,
        texture: Option<MergeTexture>,
        clip: Clip,
    ) {
        let (grain_enabled, tile_origin, t) = match &texture {
            Some(m) => (1, m.tile_origin.as_vec2().to_array(), m.texture),
            None => (0, [0.0; 2], TextureRef { index: 0, scale: 1.0, brightness: 0.0, contrast: 0.0, mode: TextureMode::Multiply, each_tip: false, depth: 0.0 }),
        };
        let u = Uniforms {
            mode: mode as u32,
            alpha_lock: alpha_lock as u32,
            opacity,
            grain_enabled,
            tile_origin,
            grain_index: t.index,
            grain_mode: match t.mode {
                TextureMode::Multiply => 0,
                TextureMode::Subtract => 1,
                TextureMode::Height => 2,
            },
            grain_scale: t.scale.max(0.01),
            brightness: t.brightness,
            contrast: t.contrast,
            depth: t.depth,
            clip: !matches!(clip, Clip::None) as u32,
            _pad: [0; 3],
        };
        let selection = match clip {
            Clip::Tile(v) => v,
            _ => &self.no_selection,
        };
        let grains = texture.as_ref().map_or(&self.no_grains, |m| m.grains);
        let ubuf = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("merge uniforms"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("merge"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(layer) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(stroke) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(grains) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&self.sampler_repeat) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(selection) },
            ],
        });
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("merge"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: out,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }
}
