//! Draws the canvas composite to the screen with the view transform (pan/zoom/rotate/flip).

use super::composite::Compositor;
use super::util;
use super::GpuContext;
use crate::geom::ViewTransform;
use bytemuck::{Pod, Zeroable};
use glam::UVec2;

/// What shows through transparent canvas areas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Background {
    /// Premultiplied RGBA.
    Color([f32; 4]),
    Checker,
}

/// Side of a transparency checker square, in screen px.
const CHECKER_PX: f32 = 8.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ViewUniforms {
    m0: [f32; 4],
    m1: [f32; 4],
    m2: [f32; 4],
    viewport: [f32; 2],
    canvas: [f32; 2],
    bg: [f32; 4],
    mode: u32,
    checker_px: f32,
    _pad: [f32; 2],
}

pub struct ViewRenderer {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl ViewRenderer {
    /// `target` must be a non-sRGB format: the canvas stores sRGB-encoded values already.
    pub fn new(gpu: &GpuContext, target: wgpu::TextureFormat) -> Self {
        assert!(!target.is_srgb(), "view target must be a non-sRGB format (values are already sRGB-encoded)");
        let module = gpu.device.create_shader_module(wgpu::include_wgsl!("shaders/view.wgsl"));
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("view"),
            entries: &[
                util::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                util::texture_entry(1, wgpu::TextureViewDimension::D2, true),
                util::sampler_entry(2),
            ],
        });
        let pipeline = util::pipeline(gpu, "view", &module, "vs", "fs", &layout, target, None);
        Self { layout, pipeline, sampler: util::linear_sampler(gpu, wgpu::AddressMode::ClampToEdge) }
    }

    /// Clears `target` to `chrome` (premultiplied RGBA) and draws the canvas over it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        gpu: &GpuContext,
        target: &wgpu::TextureView,
        viewport: UVec2,
        composite: &Compositor,
        view: &ViewTransform,
        background: Background,
        chrome: [f32; 4],
    ) {
        let m = view.matrix();
        let ext = |v: glam::Vec3| [v.x, v.y, v.z, 0.0];
        let (bg, mode) = match background {
            Background::Color(c) => (c, 0),
            Background::Checker => ([1.0; 4], 1),
        };
        let u = ViewUniforms {
            m0: ext(m.x_axis),
            m1: ext(m.y_axis),
            m2: ext(m.z_axis),
            viewport: viewport.as_vec2().to_array(),
            canvas: composite.canvas().as_vec2().to_array(),
            bg,
            mode,
            checker_px: CHECKER_PX,
            _pad: [0.0; 2],
        };
        let ubuf = util::uniform_buffer(gpu, "view", &u);
        let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("view"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubuf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(composite.view()) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let clear = wgpu::Color { r: chrome[0] as f64, g: chrome[1] as f64, b: chrome[2] as f64, a: chrome[3] as f64 };
            let mut pass = util::color_pass(&mut enc, "view", target, wgpu::LoadOp::Clear(clear));
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bg, &[]);
            pass.draw(0..6, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
    }
}
