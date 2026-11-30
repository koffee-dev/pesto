//! Move & transform: resamples a layer's pixels through a 2D affine transform on the GPU.
//!
//! At the start of a transform the layer's used tiles are copied into one [`SourceImage`]; every
//! update re-renders only the destination tiles the transformed area covers, so a live drag costs
//! one textured pass per covered tile.

use super::util::{self, linear_sampler, sampler_entry, texture_entry, uniform_entry};
use super::{GpuContext, TileGrid, TileKey, TILE};
use crate::geom::IRect;
use bytemuck::{Pod, Zeroable};
use glam::{Affine2, IVec2, UVec2, Vec2};

/// A layer's used area as one texture (the source of a transform).
pub struct SourceImage {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// Canvas px of the texture's top-left corner.
    pub origin: IVec2,
    pub size: UVec2,
}

impl SourceImage {
    /// Copies every tile of `grid` into one texture covering their bounding box (`None` if empty).
    pub fn from_grid(gpu: &GpuContext, grid: &TileGrid) -> Option<Self> {
        let keys: Vec<TileKey> = grid.keys().copied().collect();
        let min = keys.iter().fold(IVec2::splat(i32::MAX), |m, k| m.min(IVec2::new(k.x, k.y)));
        let max = keys.iter().fold(IVec2::splat(i32::MIN), |m, k| m.max(IVec2::new(k.x, k.y)));
        if keys.is_empty() {
            return None;
        }
        let tiles = (max - min + IVec2::ONE).as_uvec2();
        let size = tiles * TILE;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("transform source"),
            size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: grid.format(),
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("transform source") });
        for k in &keys {
            let Some(tile) = grid.get(*k) else { continue };
            let at = ((IVec2::new(k.x, k.y) - min) * TILE as i32).as_uvec2();
            enc.copy_texture_to_texture(
                tile.texture.as_image_copy(),
                wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d { x: at.x, y: at.y, z: 0 }, aspect: wgpu::TextureAspect::All },
                wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
            );
        }
        gpu.queue.submit([enc.finish()]);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Some(Self { _texture: texture, view, origin: min * TILE as i32, size })
    }

    /// The source rectangle in canvas px.
    pub fn rect(&self) -> IRect {
        IRect { min: self.origin, max: self.origin + self.size.as_ivec2() }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    inv0: [f32; 4],
    inv1: [f32; 4],
    tile_origin: [f32; 2],
    src_origin: [f32; 2],
    src_size: [f32; 2],
    supersample: u32,
    _pad: u32,
}

pub struct TransformPipeline {
    pipeline: wgpu::RenderPipeline,
    /// Same pass blended "over" what is already in the tile (a transformed selection over the rest
    /// of its layer).
    pipeline_over: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// The corners of `r` mapped by `m`.
pub fn quad(m: Affine2, r: IRect) -> [Vec2; 4] {
    let (a, b) = (r.min.as_vec2(), r.max.as_vec2());
    [m.transform_point2(a), m.transform_point2(Vec2::new(b.x, a.y)), m.transform_point2(b), m.transform_point2(Vec2::new(a.x, b.y))]
}

/// Whether the convex quad `q` overlaps the axis-aligned rectangle `r` (separating axes).
fn quad_overlaps(q: &[Vec2; 4], r: IRect) -> bool {
    let (rmin, rmax) = (r.min.as_vec2(), r.max.as_vec2());
    let qmin = q.iter().fold(Vec2::splat(f32::MAX), |m, p| m.min(*p));
    let qmax = q.iter().fold(Vec2::splat(f32::MIN), |m, p| m.max(*p));
    if qmax.x <= rmin.x || qmax.y <= rmin.y || qmin.x >= rmax.x || qmin.y >= rmax.y {
        return false;
    }
    let corners = [rmin, Vec2::new(rmax.x, rmin.y), rmax, Vec2::new(rmin.x, rmax.y)];
    for i in 0..4 {
        let edge = q[(i + 1) % 4] - q[i];
        let axis = Vec2::new(-edge.y, edge.x);
        let project = |p: Vec2| axis.dot(p - q[i]);
        let qs: Vec<f32> = q.iter().map(|p| project(*p)).collect();
        let (qlo, qhi) = (qs.iter().cloned().fold(f32::MAX, f32::min), qs.iter().cloned().fold(f32::MIN, f32::max));
        let rs: Vec<f32> = corners.iter().map(|p| project(*p)).collect();
        let (rlo, rhi) = (rs.iter().cloned().fold(f32::MAX, f32::min), rs.iter().cloned().fold(f32::MIN, f32::max));
        if rhi <= qlo || rlo >= qhi {
            return false;
        }
    }
    true
}

impl TransformPipeline {
    pub fn new(gpu: &GpuContext, format: wgpu::TextureFormat) -> Self {
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("transform"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/transform.wgsl").into()),
        });
        let layout = gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("transform"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::FRAGMENT), texture_entry(1, wgpu::TextureViewDimension::D2, true), sampler_entry(2)],
        });
        let pipeline = util::pipeline(gpu, "transform", &module, "vs", "fs", &layout, format, None);
        let pipeline_over = util::pipeline(gpu, "transform over", &module, "vs", "fs", &layout, format, Some(util::OVER));
        Self { pipeline, pipeline_over, layout, sampler: linear_sampler(gpu, wgpu::AddressMode::ClampToEdge) }
    }

    /// Replaces `dst`'s contents with `src` mapped by `m` (destination = `m` × source, canvas px).
    /// Returns the tiles written.
    pub fn render(&self, gpu: &GpuContext, src: &SourceImage, m: Affine2, dst: &mut TileGrid) -> Vec<TileKey> {
        self.render_onto(gpu, src, m, dst, None)
    }

    /// As [`Self::render`], over a copy of `base` (the part of the layer that stays put).
    pub fn render_onto(&self, gpu: &GpuContext, src: &SourceImage, m: Affine2, dst: &mut TileGrid, base: Option<&TileGrid>) -> Vec<TileKey> {
        dst.clear();
        let mut written: Vec<TileKey> = Vec::new();
        if let Some(base) = base {
            let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("transform base") });
            for k in base.keys() {
                let Some(from) = base.get(*k) else { continue };
                let to = dst.get_or_alloc(gpu, *k);
                enc.copy_texture_to_texture(from.texture.as_image_copy(), to.texture.as_image_copy(), wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 });
                written.push(*k);
            }
            gpu.queue.submit([enc.finish()]);
        }
        let q = quad(m, src.rect());
        let lo = q.iter().fold(Vec2::splat(f32::MAX), |a, p| a.min(*p)).floor().as_ivec2();
        let hi = q.iter().fold(Vec2::splat(f32::MIN), |a, p| a.max(*p)).ceil().as_ivec2();
        let area = IRect { min: lo, max: hi };
        if area.is_empty() || !m.matrix2.determinant().is_finite() || m.matrix2.determinant().abs() < 1e-6 {
            return written;
        }
        let keys: Vec<TileKey> = dst.tiles_for_rect(area).filter(|k| quad_overlaps(&q, k.rect())).collect();
        let inv = m.inverse();
        // Shrinking (either axis below 1:1) averages several taps to avoid sparkly aliasing.
        let shrink = m.matrix2.x_axis.length() < 0.95 || m.matrix2.y_axis.length() < 0.95;
        let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("transform") });
        for k in &keys {
            let o = k.origin().as_vec2();
            let u = Uniforms {
                inv0: [inv.matrix2.x_axis.x, inv.matrix2.y_axis.x, inv.translation.x, 0.0],
                inv1: [inv.matrix2.x_axis.y, inv.matrix2.y_axis.y, inv.translation.y, 0.0],
                tile_origin: [o.x, o.y],
                src_origin: [src.origin.x as f32, src.origin.y as f32],
                src_size: [src.size.x as f32, src.size.y as f32],
                supersample: shrink as u32,
                _pad: 0,
            };
            let buf = util::uniform_buffer(gpu, "transform", &u);
            let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("transform"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&src.view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            let over = base.is_some_and(|b| b.get(*k).is_some());
            let tile = dst.get_or_alloc(gpu, *k);
            let load = if over { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT) };
            let mut pass = util::color_pass(&mut enc, "transform", &tile.view, load);
            pass.set_pipeline(if over { &self.pipeline_over } else { &self.pipeline });
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
        written.extend(keys);
        written.sort();
        written.dedup();
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_overlap_rejects_tiles_off_a_rotated_quad() {
        let r = IRect::new(0, 0, 100, 100);
        let rot = Affine2::from_angle_translation(std::f32::consts::FRAC_PI_4, Vec2::new(300.0, 0.0));
        let q = quad(rot, r);
        // The diamond's bounding box includes (230..300, 0..70) but the diamond does not.
        assert!(!quad_overlaps(&q, IRect::new(230, 0, 240, 10)));
        assert!(quad_overlaps(&q, IRect::new(290, 60, 310, 80)));
    }
}
