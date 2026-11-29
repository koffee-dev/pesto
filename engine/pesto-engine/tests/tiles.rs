use glam::UVec2;
use pesto_engine::geom::IRect;
use pesto_engine::gpu::{TileGrid, TileKey};
use pesto_engine::test_support::gpu;

fn gradient(w: usize, h: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            v.extend_from_slice(&[(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8, 255]);
        }
    }
    v
}

#[test]
fn write_then_read_roundtrip() {
    let g = gpu();
    let mut grid = TileGrid::new(wgpu::TextureFormat::Rgba8Unorm, UVec2::new(1000, 1000));
    let rect = IRect::new(100, 100, 400, 400);
    let data = gradient(300, 300);
    grid.write_rgba8(g, rect, &data);
    assert_eq!(grid.tile_count(), 4);
    assert_eq!(grid.read_rgba8(g, rect), data);
}

#[test]
fn tiles_for_rect_clips_to_canvas() {
    let grid = TileGrid::new(wgpu::TextureFormat::Rgba8Unorm, UVec2::new(1000, 1000));
    let keys: Vec<TileKey> = grid.tiles_for_rect(IRect::new(-500, -500, 3000, 3000)).collect();
    assert_eq!(keys.len(), 16);
    assert!(keys.iter().all(|k| (0..4).contains(&k.x) && (0..4).contains(&k.y)));
}

#[test]
fn untouched_area_reads_transparent() {
    let g = gpu();
    let mut grid = TileGrid::new(wgpu::TextureFormat::Rgba8Unorm, UVec2::new(600, 600));
    grid.write_rgba8(g, IRect::new(0, 0, 10, 10), &vec![255u8; 10 * 10 * 4]);
    let far = grid.read_rgba8(g, IRect::new(500, 500, 520, 520));
    assert!(far.iter().all(|&b| b == 0));
    let partly = grid.read_rgba8(g, IRect::new(5, 5, 15, 15));
    assert_eq!(partly[0..4], [255, 255, 255, 255]);
    assert_eq!(partly[(9 * 10 + 9) * 4..(9 * 10 + 9) * 4 + 4], [0, 0, 0, 0]);
}

#[test]
fn no_tiles_allocated_until_written() {
    let g = gpu();
    let grid = TileGrid::new(wgpu::TextureFormat::Rgba8Unorm, UVec2::new(4096, 4096));
    assert_eq!(grid.tile_count(), 0);
    let _ = grid.read_rgba8(g, IRect::new(0, 0, 300, 300));
    assert_eq!(grid.tile_count(), 0);
}
