//! Blocking GPU-to-CPU texture reads (tests, thumbnails, saving, desktop frame copy).

use super::GpuContext;
use crate::geom::IRect;

/// Reads `rect` of mip 0 of an RGBA8 (4 bytes/px) texture as tightly packed rows.
/// `rect` must lie inside the texture.
pub fn read_texture_rgba8(gpu: &GpuContext, texture: &wgpu::Texture, rect: IRect) -> Vec<u8> {
    let (w, h) = (rect.width() as u32, rect.height() as u32);
    if w == 0 || h == 0 {
        return Vec::new();
    }
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded = (w * 4).div_ceil(align) * align;
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (padded * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: rect.min.x as u32, y: rect.min.y as u32, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: None },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    gpu.queue.submit([enc.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
    gpu.wait_idle();
    let mapped = buffer.slice(..).get_mapped_range().expect("mapped readback");
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in 0..h as usize {
        let start = row * padded as usize;
        out.extend_from_slice(&mapped[start..start + w as usize * 4]);
    }
    out
}
