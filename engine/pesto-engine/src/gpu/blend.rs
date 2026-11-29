//! Layer blend modes: the CPU reference and the per-tile GPU pass (`shaders/blend.wgsl`).
//!
//! Colours are premultiplied, sRGB-encoded and blended in gamma space, like Photoshop. The result of
//! blending source `S` (already scaled by layer opacity) onto destination `D` is the W3C
//! Compositing and Blending formula `(1 - Sa)·D + (1 - Da)·S + Sa·Da·B(Cs, Cd)` with alpha
//! `Sa + Da - Sa·Da`, where `B` works on straight colours.

use super::{util, GpuContext};
use crate::doc::BlendMode;
use bytemuck::{Pod, Zeroable};

fn unpremul(c: [f32; 4]) -> [f32; 3] {
    if c[3] <= 0.0 {
        [0.0; 3]
    } else {
        [c[0] / c[3], c[1] / c[3], c[2] / c[3]].map(|v| v.clamp(0.0, 1.0))
    }
}

fn screen(s: f32, d: f32) -> f32 {
    s + d - s * d
}

fn color_dodge(s: f32, d: f32) -> f32 {
    if d <= 0.0 {
        0.0
    } else if s >= 1.0 {
        1.0
    } else {
        (d / (1.0 - s)).min(1.0)
    }
}

fn color_burn(s: f32, d: f32) -> f32 {
    if d >= 1.0 {
        1.0
    } else if s <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - d) / s).min(1.0)
    }
}

fn hard_light(s: f32, d: f32) -> f32 {
    if s <= 0.5 {
        d * 2.0 * s
    } else {
        screen(2.0 * s - 1.0, d)
    }
}

fn soft_light(s: f32, d: f32) -> f32 {
    if s <= 0.5 {
        d - (1.0 - 2.0 * s) * d * (1.0 - d)
    } else {
        let dd = if d <= 0.25 { ((16.0 * d - 12.0) * d + 4.0) * d } else { d.sqrt() };
        d + (2.0 * s - 1.0) * (dd - d)
    }
}

fn vivid_light(s: f32, d: f32) -> f32 {
    if s <= 0.5 {
        color_burn(2.0 * s, d)
    } else {
        color_dodge(2.0 * (s - 0.5), d)
    }
}

fn separable(mode: BlendMode, s: f32, d: f32) -> f32 {
    match mode {
        BlendMode::Normal => s,
        BlendMode::Multiply => s * d,
        BlendMode::Darken => s.min(d),
        BlendMode::ColorBurn => color_burn(s, d),
        BlendMode::LinearBurn => (s + d - 1.0).max(0.0),
        BlendMode::Lighten => s.max(d),
        BlendMode::Screen => screen(s, d),
        BlendMode::ColorDodge => color_dodge(s, d),
        BlendMode::LinearDodge => (s + d).min(1.0),
        BlendMode::Overlay => hard_light(d, s),
        BlendMode::SoftLight => soft_light(s, d),
        BlendMode::HardLight => hard_light(s, d),
        BlendMode::VividLight => vivid_light(s, d),
        BlendMode::LinearLight => (d + 2.0 * s - 1.0).clamp(0.0, 1.0),
        BlendMode::PinLight => {
            if s <= 0.5 {
                d.min(2.0 * s)
            } else {
                d.max(2.0 * s - 1.0)
            }
        }
        BlendMode::HardMix => {
            if s + d >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        BlendMode::Difference => (d - s).abs(),
        BlendMode::Exclusion => s + d - 2.0 * s * d,
        BlendMode::Subtract => (d - s).max(0.0),
        BlendMode::Divide => {
            if s <= 0.0 {
                1.0
            } else {
                (d / s).min(1.0)
            }
        }
        _ => unreachable!("non-separable"),
    }
}

fn lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: [f32; 3]) -> [f32; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut out = c;
    if n < 0.0 {
        out = out.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 {
        out = out.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    out
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - lum(c);
    clip_color(c.map(|v| v + d))
}

fn sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let mx = c[0].max(c[1]).max(c[2]);
    let mn = c[0].min(c[1]).min(c[2]);
    if mx <= mn {
        return [0.0; 3];
    }
    c.map(|v| (v - mn) * s / (mx - mn))
}

/// `B(Cs, Cd)` on straight colours.
fn blend_fn(mode: BlendMode, cs: [f32; 3], cd: [f32; 3]) -> [f32; 3] {
    match mode {
        BlendMode::Hue => set_lum(set_sat(cs, sat(cd)), lum(cd)),
        BlendMode::Saturation => set_lum(set_sat(cd, sat(cs)), lum(cd)),
        BlendMode::Color => set_lum(cs, lum(cd)),
        BlendMode::Luminosity => set_lum(cd, lum(cs)),
        m => [0, 1, 2].map(|i| separable(m, cs[i], cd[i])),
    }
}

/// Blends premultiplied `src` (scaled by `opacity`) onto premultiplied `dst`.
pub fn blend_reference(mode: BlendMode, dst: [f32; 4], src: [f32; 4], opacity: f32) -> [f32; 4] {
    let s = src.map(|v| v * opacity);
    let (sa, da) = (s[3], dst[3]);
    let b = blend_fn(mode, unpremul(s), unpremul(dst));
    let mut out = [0.0; 4];
    for i in 0..3 {
        out[i] = (1.0 - sa) * dst[i] + (1.0 - da) * s[i] + sa * da * b[i];
    }
    out[3] = sa + da - sa * da;
    out.map(|v| v.clamp(0.0, 1.0))
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BlendUniform {
    mode: u32,
    opacity: f32,
    has_mask: u32,
    has_clip: u32,
}

/// One tile-sized blend pass: `out = blend(mode, dst, src · opacity · (1 - mask.a) · clip.a)`.
pub struct BlendPipeline {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    blank: wgpu::TextureView,
}

impl BlendPipeline {
    pub fn new(gpu: &GpuContext, format: wgpu::TextureFormat) -> Self {
        let module = gpu.device.create_shader_module(wgpu::include_wgsl!("shaders/blend.wgsl"));
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blend"),
            entries: &[
                util::uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                util::texture_entry(1, wgpu::TextureViewDimension::D2, false),
                util::texture_entry(2, wgpu::TextureViewDimension::D2, false),
                util::texture_entry(3, wgpu::TextureViewDimension::D2, false),
                util::texture_entry(4, wgpu::TextureViewDimension::D2, false),
            ],
        });
        let pipeline = util::pipeline(gpu, "blend", &module, "vs_full", "fs_blend", &layout, format, None);
        let blank = gpu
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("blend blank"),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        Self { layout, pipeline, blank }
    }

    /// Encodes one blend over a whole tile. `mask`: hidden amount in alpha (layer masks);
    /// `clip`: base alpha for clipping masks.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &self,
        gpu: &GpuContext,
        enc: &mut wgpu::CommandEncoder,
        dst: &wgpu::TextureView,
        src: &wgpu::TextureView,
        mask: Option<&wgpu::TextureView>,
        clip: Option<&wgpu::TextureView>,
        out: &wgpu::TextureView,
        mode: BlendMode,
        opacity: f32,
    ) {
        let u = util::uniform_buffer(
            gpu,
            "blend",
            &BlendUniform { mode: mode.shader_id(), opacity, has_mask: mask.is_some() as u32, has_clip: clip.is_some() as u32 },
        );
        let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blend"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(dst) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(src) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(mask.unwrap_or(&self.blank)) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(clip.unwrap_or(&self.blank)) },
            ],
        });
        let mut pass = util::color_pass(enc, "blend", out, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT));
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bg, &[]);
        pass.draw(0..3, 0..1);
    }
}
