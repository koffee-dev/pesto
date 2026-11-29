//! Sparse grid of 256x256 GPU tiles. Layers store premultiplied, sRGB-encoded RGBA8 in plain
//! `Rgba8Unorm` textures (blending happens in gamma space, like Photoshop and Fresco); the stroke
//! buffer uses the same grid with `Rgba16Float`. Tiles exist only where something was drawn.

use super::GpuContext;
use crate::geom::IRect;
use glam::{IVec2, UVec2};
use std::collections::HashMap;

pub const TILE: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct TileKey {
    pub x: i32,
    pub y: i32,
}

impl TileKey {
    pub fn origin(&self) -> IVec2 {
        IVec2::new(self.x, self.y) * TILE as i32
    }

    pub fn rect(&self) -> IRect {
        let o = self.origin();
        IRect { min: o, max: o + IVec2::splat(TILE as i32) }
    }
}

pub struct Tile {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

pub struct TileGrid {
    format: wgpu::TextureFormat,
    canvas: UVec2,
    tiles: HashMap<TileKey, Tile>,
}

fn bytes_per_pixel(format: wgpu::TextureFormat) -> u32 {
    format.block_copy_size(None).expect("uncompressed tile format")
}

impl TileGrid {
    pub fn new(format: wgpu::TextureFormat, canvas: UVec2) -> Self {
        Self { format, canvas, tiles: HashMap::new() }
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    pub fn canvas(&self) -> UVec2 {
        self.canvas
    }

    pub fn canvas_rect(&self) -> IRect {
        IRect { min: IVec2::ZERO, max: self.canvas.as_ivec2() }
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    pub fn keys(&self) -> impl Iterator<Item = &TileKey> {
        self.tiles.keys()
    }

    /// Keys of all tiles overlapping `r`, clipped to the canvas.
    pub fn tiles_for_rect(&self, r: IRect) -> impl Iterator<Item = TileKey> {
        let c = r.intersect(&self.canvas_rect());
        let t = TILE as i32;
        let (x0, y0) = (c.min.x.div_euclid(t), c.min.y.div_euclid(t));
        let (x1, y1) = if c.is_empty() { (x0, y0) } else { ((c.max.x - 1).div_euclid(t) + 1, (c.max.y - 1).div_euclid(t) + 1) };
        (y0..y1).flat_map(move |y| (x0..x1).map(move |x| TileKey { x, y }))
    }

    pub fn contains_key(&self, key: TileKey) -> bool {
        key.x >= 0 && key.y >= 0 && (key.x as u32) * TILE < self.canvas.x && (key.y as u32) * TILE < self.canvas.y
    }

    pub fn get(&self, key: TileKey) -> Option<&Tile> {
        self.tiles.get(&key)
    }

    /// Returns the tile, creating a transparent one if needed.
    pub fn get_or_alloc(&mut self, gpu: &GpuContext, key: TileKey) -> &Tile {
        debug_assert!(self.contains_key(key), "tile {key:?} outside canvas {:?}", self.canvas);
        let format = self.format;
        self.tiles.entry(key).or_insert_with(|| {
            // New textures are zero-initialised by wgpu, i.e. transparent.
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("tile"),
                size: wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            Tile { texture, view }
        })
    }

    pub fn remove(&mut self, key: TileKey) -> Option<Tile> {
        self.tiles.remove(&key)
    }

    pub fn clear(&mut self) {
        self.tiles.clear();
    }

    /// Writes tightly packed pixels covering `rect` (clipped to the canvas).
    pub fn write_rgba8(&mut self, gpu: &GpuContext, rect: IRect, data: &[u8]) {
        let bpp = bytes_per_pixel(self.format) as usize;
        assert_eq!(data.len(), rect.width() as usize * rect.height() as usize * bpp);
        let keys: Vec<TileKey> = self.tiles_for_rect(rect).collect();
        for key in keys {
            let part = rect.intersect(&key.rect());
            if part.is_empty() {
                continue;
            }
            let (pw, ph) = (part.width() as usize, part.height() as usize);
            let mut buf = Vec::with_capacity(pw * ph * bpp);
            for row in 0..ph {
                let sy = (part.min.y - rect.min.y) as usize + row;
                let sx = (part.min.x - rect.min.x) as usize;
                let start = (sy * rect.width() as usize + sx) * bpp;
                buf.extend_from_slice(&data[start..start + pw * bpp]);
            }
            let local = part.min - key.origin();
            let tile = self.get_or_alloc(gpu, key);
            gpu.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tile.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: local.x as u32, y: local.y as u32, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &buf,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((pw * bpp) as u32), rows_per_image: None },
                wgpu::Extent3d { width: pw as u32, height: ph as u32, depth_or_array_layers: 1 },
            );
        }
    }

    /// Reads whole tiles (tightly packed, TILE x TILE) with a single GPU round trip; `None` for
    /// tiles that don't exist.
    pub fn read_tiles(&self, gpu: &GpuContext, keys: &[TileKey]) -> Vec<Option<Vec<u8>>> {
        let bpp = bytes_per_pixel(self.format) as usize;
        let row = TILE as usize * bpp;
        let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        let tile_bytes = padded * TILE as usize;
        let present: Vec<(usize, &Tile)> = keys.iter().enumerate().filter_map(|(i, k)| self.tiles.get(k).map(|t| (i, t))).collect();
        let mut out = vec![None; keys.len()];
        if present.is_empty() {
            return out;
        }
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tiles readback"),
            size: (tile_bytes * present.len()) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        for (slot, (_, tile)) in present.iter().enumerate() {
            enc.copy_texture_to_buffer(
                tile.texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout { offset: (slot * tile_bytes) as u64, bytes_per_row: Some(padded as u32), rows_per_image: None },
                },
                wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
            );
        }
        gpu.queue.submit([enc.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map tiles readback"));
        gpu.wait_idle();
        let mapped = buffer.slice(..).get_mapped_range().expect("mapped tiles readback");
        for (slot, (i, _)) in present.iter().enumerate() {
            let mut bytes = Vec::with_capacity(row * TILE as usize);
            for y in 0..TILE as usize {
                let start = slot * tile_bytes + y * padded;
                bytes.extend_from_slice(&mapped[start..start + row]);
            }
            out[*i] = Some(bytes);
        }
        out
    }

    /// Replaces a whole tile with tightly packed pixels.
    pub fn write_tile(&mut self, gpu: &GpuContext, key: TileKey, bytes: &[u8]) {
        let bpp = bytes_per_pixel(self.format);
        let tile = self.get_or_alloc(gpu, key);
        gpu.queue.write_texture(
            tile.texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(TILE * bpp), rows_per_image: None },
            wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
        );
    }

    /// Reads back `rect` as tightly packed pixels; missing tiles and off-canvas areas read as zero.
    pub fn read_rgba8(&self, gpu: &GpuContext, rect: IRect) -> Vec<u8> {
        let bpp = bytes_per_pixel(self.format) as usize;
        let (w, h) = (rect.width() as usize, rect.height() as usize);
        let mut out = vec![0u8; w * h * bpp];
        let row_bytes = TILE as usize * bpp;
        let padded = row_bytes.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        for key in self.tiles_for_rect(rect) {
            let Some(tile) = self.tiles.get(&key) else { continue };
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tile readback"),
                size: (padded * TILE as usize) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            let mut enc = gpu.device.create_command_encoder(&Default::default());
            enc.copy_texture_to_buffer(
                tile.texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded as u32), rows_per_image: None },
                },
                wgpu::Extent3d { width: TILE, height: TILE, depth_or_array_layers: 1 },
            );
            gpu.queue.submit([enc.finish()]);
            buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map tile readback"));
            gpu.wait_idle();
            let mapped = buffer.slice(..).get_mapped_range().expect("mapped tile readback");
            let part = rect.intersect(&key.rect());
            for row in 0..part.height() as usize {
                let ty = (part.min.y - key.origin().y) as usize + row;
                let tx = (part.min.x - key.origin().x) as usize;
                let src = ty * padded + tx * bpp;
                let dy = (part.min.y - rect.min.y) as usize + row;
                let dx = (part.min.x - rect.min.x) as usize;
                let dst = (dy * w + dx) * bpp;
                let n = part.width() as usize * bpp;
                out[dst..dst + n].copy_from_slice(&mapped[src..src + n]);
            }
        }
        out
    }
}
