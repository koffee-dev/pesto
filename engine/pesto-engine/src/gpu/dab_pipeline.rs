//! Dab accumulation pass: reads a stroke tile's previous state, writes the new state.

use super::GpuContext;
use bytemuck::{Pod, Zeroable};

/// Dabs per pass; matches `MAX_DABS` in dab.wgsl (256 x 64 B = 16 KB uniform, the GLES minimum).
pub const MAX_DABS_PER_PASS: usize = 256;

/// One dab as the shader sees it (64 bytes).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct DabInstance {
    pub center: [f32; 2],
    pub _pad0: [f32; 2],
    /// diameter, angle, roundness, flow
    pub shape: [f32; 4],
    pub color: [f32; 4],
    /// texture depth, unused x3
    pub extra: [f32; 4],
}

/// Per-pass parameters (tip, grain, batch size, tile position). 64 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct DabUniforms {
    pub tip_kind: u32,
    pub tip_index: u32,
    pub hardness: f32,
    pub grain_enabled: u32,
    pub grain_index: u32,
    pub grain_scale: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub mode: u32,
    pub flip_x: f32,
    pub flip_y: f32,
    pub count: u32,
    pub tile_origin: [f32; 2],
    pub _pad: [f32; 2],
}

pub struct DabPipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub layout: wgpu::BindGroupLayout,
    pub sampler_clamp: wgpu::Sampler,
    pub sampler_repeat: wgpu::Sampler,
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

fn texture_entry(binding: u32, dim: wgpu::TextureViewDimension, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

impl DabPipeline {
    pub fn new(gpu: &GpuContext, target: wgpu::TextureFormat) -> Self {
        let device = &gpu.device;
        let module = device.create_shader_module(wgpu::include_wgsl!("shaders/dab.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dab"),
            entries: &[
                uniform_entry(0),
                uniform_entry(1),
                texture_entry(2, wgpu::TextureViewDimension::D2, false),
                texture_entry(3, wgpu::TextureViewDimension::D2Array, true),
                texture_entry(4, wgpu::TextureViewDimension::D2Array, true),
                sampler_entry(5),
                sampler_entry(6),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dab"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dab"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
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
        let sampler = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        Self {
            pipeline,
            layout,
            sampler_clamp: sampler(wgpu::AddressMode::ClampToEdge),
            sampler_repeat: sampler(wgpu::AddressMode::Repeat),
        }
    }
}
