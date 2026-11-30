//! Selections: a canvas-wide coverage mask (premultiplied white, alpha = how selected) stored in
//! the same sparse tiles as layers. Shapes arrive as polygons (lasso, rectangle, ellipse, polygon
//! are all polygons by the time they reach the engine) and are rasterised here with anti-aliased
//! edges; the outline for the marching ants is traced back out of the mask.

use crate::gpu::TileKey;
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// How a new shape combines with the current selection (Fresco's Touch Shortcut: hold = add, the
/// secondary state = subtract).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelectionMode {
    #[default]
    Replace,
    Add,
    Subtract,
}

const TILE: usize = crate::gpu::TILE as usize;
/// Sub-scanlines per pixel row (vertical anti-aliasing; horizontal coverage is exact).
const SUB: usize = 4;

/// Coverage (0..255 per pixel, row-major 256×256) of the even-odd polygon `points` inside `key`,
/// or `None` when the polygon does not touch the tile.
pub fn rasterize_polygon(points: &[Vec2], key: TileKey) -> Option<Vec<u8>> {
    if points.len() < 3 {
        return None;
    }
    let o = key.origin().as_vec2();
    let (lo, hi) = points.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(a, b), p| (a.min(*p), b.max(*p)));
    if hi.x <= o.x || hi.y <= o.y || lo.x >= o.x + TILE as f32 || lo.y >= o.y + TILE as f32 {
        return None;
    }
    let mut cov = vec![0f32; TILE * TILE];
    let mut xs: Vec<f32> = Vec::with_capacity(16);
    let row0 = ((lo.y - o.y).floor().max(0.0)) as usize;
    let row1 = ((hi.y - o.y).ceil().min(TILE as f32)) as usize;
    for row in row0..row1 {
        for s in 0..SUB {
            let y = o.y + row as f32 + (s as f32 + 0.5) / SUB as f32;
            xs.clear();
            for i in 0..points.len() {
                let (a, b) = (points[i], points[(i + 1) % points.len()]);
                if (a.y <= y) != (b.y <= y) {
                    xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
            xs.sort_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks_exact(2) {
                let (xa, xb) = ((pair[0] - o.x).max(0.0), (pair[1] - o.x).min(TILE as f32));
                if xb <= xa {
                    continue;
                }
                let line = &mut cov[row * TILE..(row + 1) * TILE];
                let (ia, ib) = (xa.floor() as usize, (xb.ceil() as usize).min(TILE));
                for (x, c) in line.iter_mut().enumerate().take(ib).skip(ia) {
                    let left = xa.max(x as f32);
                    let right = xb.min(x as f32 + 1.0);
                    *c += (right - left).max(0.0) / SUB as f32;
                }
            }
        }
    }
    if cov.iter().all(|c| *c <= 0.0) {
        return None;
    }
    Some(cov.into_iter().map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8).collect())
}

/// Premultiplied white RGBA from coverage.
pub fn to_rgba(cov: &[u8]) -> Vec<u8> {
    cov.iter().flat_map(|&a| [a, a, a, a]).collect()
}

/// Coverage (alpha) of RGBA bytes.
pub fn alpha_of(rgba: &[u8]) -> Vec<u8> {
    rgba.chunks_exact(4).map(|p| p[3]).collect()
}

/// Combines a tile's old coverage with a shape's coverage.
pub fn combine(old: Option<&[u8]>, shape: Option<&[u8]>, mode: SelectionMode) -> Vec<u8> {
    let zero = vec![0u8; TILE * TILE];
    let (old, shape) = (old.unwrap_or(&zero), shape.unwrap_or(&zero));
    old.iter()
        .zip(shape)
        .map(|(&o, &s)| match mode {
            SelectionMode::Replace => s,
            SelectionMode::Add => o.max(s),
            SelectionMode::Subtract => ((o as u32 * (255 - s as u32) + 127) / 255) as u8,
        })
        .collect()
}

/// Closed outlines of the region where coverage ≥ 50 %, traced on a grid `step` px apart
/// (marching squares), in canvas px. `alpha(x, y)` reads coverage at a canvas pixel.
pub fn outline(width: u32, height: u32, step: u32, alpha: impl Fn(u32, u32) -> u8) -> Vec<Vec<[f32; 2]>> {
    let step = step.max(1);
    let (gw, gh) = (width.div_ceil(step) + 1, height.div_ceil(step) + 1);
    // Sample points outside the canvas count as unselected, so outlines always close.
    let inside = |gx: i64, gy: i64| -> bool {
        if gx < 0 || gy < 0 || gx >= gw as i64 || gy >= gh as i64 {
            return false;
        }
        let x = ((gx as u32) * step).min(width.saturating_sub(1));
        let y = ((gy as u32) * step).min(height.saturating_sub(1));
        alpha(x, y) >= 128
    };
    // Segments between edge midpoints, keyed by integer half-step coordinates.
    type P = (i64, i64);
    let mut segs: Vec<(P, P)> = Vec::new();
    for gy in -1..gh as i64 {
        for gx in -1..gw as i64 {
            let (a, b, c, d) = (inside(gx, gy), inside(gx + 1, gy), inside(gx + 1, gy + 1), inside(gx, gy + 1));
            let idx = (a as u8) | (b as u8) << 1 | (c as u8) << 2 | (d as u8) << 3;
            let (x2, y2) = (gx * 2, gy * 2);
            let top = (x2 + 1, y2);
            let right = (x2 + 2, y2 + 1);
            let bottom = (x2 + 1, y2 + 2);
            let left = (x2, y2 + 1);
            match idx {
                0 | 15 => {}
                1 | 14 => segs.push((left, top)),
                2 | 13 => segs.push((top, right)),
                3 | 12 => segs.push((left, right)),
                4 | 11 => segs.push((right, bottom)),
                6 | 9 => segs.push((top, bottom)),
                7 | 8 => segs.push((left, bottom)),
                5 => {
                    segs.push((left, top));
                    segs.push((right, bottom));
                }
                10 => {
                    segs.push((top, right));
                    segs.push((left, bottom));
                }
                _ => {}
            }
        }
    }
    // Chain segments into polylines.
    let mut by_point: HashMap<P, Vec<usize>> = HashMap::new();
    for (i, (a, b)) in segs.iter().enumerate() {
        by_point.entry(*a).or_default().push(i);
        by_point.entry(*b).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    let to_canvas = |p: P| [(p.0 as f32 * step as f32 / 2.0).clamp(0.0, width as f32), (p.1 as f32 * step as f32 / 2.0).clamp(0.0, height as f32)];
    for start in 0..segs.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let (first, mut cur) = segs[start];
        let mut line = vec![to_canvas(first), to_canvas(cur)];
        loop {
            let next = by_point.get(&cur).and_then(|ids| ids.iter().copied().find(|&i| !used[i]));
            let Some(i) = next else { break };
            used[i] = true;
            let (a, b) = segs[i];
            cur = if a == cur { b } else { a };
            line.push(to_canvas(cur));
            if cur == first {
                break;
            }
        }
        out.push(line);
    }
    out
}

/// Magic wand: coverage (255 / 0, canvas-sized) of the pixels connected to (`x`, `y`) whose colour
/// is within `tolerance` (0..1 of the full channel range, largest channel difference) of the seed.
/// `rgba` is canvas-sized RGBA8.
pub fn flood(rgba: &[u8], width: u32, height: u32, x: u32, y: u32, tolerance: f32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0u8; w * h];
    if x >= width || y >= height {
        return out;
    }
    let tol = (tolerance.clamp(0.0, 1.0) * 255.0).round() as i32;
    let seed = &rgba[(y as usize * w + x as usize) * 4..][..4];
    let seed = [seed[0] as i32, seed[1] as i32, seed[2] as i32, seed[3] as i32];
    let matches = |i: usize| {
        let p = &rgba[i * 4..i * 4 + 4];
        (0..4).all(|c| (p[c] as i32 - seed[c]).abs() <= tol)
    };
    // Scanline fill: each popped seed fills its whole run, then queues the rows above and below.
    let mut stack = vec![(x as usize, y as usize)];
    while let Some((sx, sy)) = stack.pop() {
        let row = sy * w;
        if out[row + sx] != 0 || !matches(row + sx) {
            continue;
        }
        let mut l = sx;
        while l > 0 && out[row + l - 1] == 0 && matches(row + l - 1) {
            l -= 1;
        }
        let mut r = sx;
        while r + 1 < w && out[row + r + 1] == 0 && matches(row + r + 1) {
            r += 1;
        }
        for i in l..=r {
            out[row + i] = 255;
        }
        for ny in [sy.wrapping_sub(1), sy + 1] {
            if ny >= h {
                continue;
            }
            let nrow = ny * w;
            let mut i = l;
            while i <= r {
                if out[nrow + i] == 0 && matches(nrow + i) {
                    stack.push((i, ny));
                    // Skip the rest of this run; it fills from the pushed seed.
                    while i <= r && matches(nrow + i) {
                        i += 1;
                    }
                } else {
                    i += 1;
                }
            }
        }
    }
    out
}

/// Feathers canvas-sized coverage in place: an approximately Gaussian blur (three box passes per
/// axis) with standard deviation `radius / 2` px.
pub fn feather(alpha: &mut [u8], width: u32, height: u32, radius: f32) {
    if radius < 0.5 {
        return;
    }
    let (w, h) = (width as usize, height as usize);
    let sigma = radius / 2.0;
    // Box width for three passes approximating the Gaussian.
    let bw = ((12.0 * sigma * sigma / 3.0 + 1.0).sqrt().round() as usize).max(1);
    let r = bw / 2;
    let mut buf: Vec<f32> = alpha.iter().map(|&a| a as f32).collect();
    let mut tmp = vec![0f32; buf.len()];
    let pass = |src: &[f32], dst: &mut [f32], len: usize, count: usize, stride: usize, step: usize| {
        for line in 0..count {
            let base = line * stride;
            let at = |i: isize| -> f32 { src[base + (i.clamp(0, len as isize - 1) as usize) * step] };
            let mut sum: f32 = (-(r as isize)..=r as isize).map(at).sum();
            let n = (2 * r + 1) as f32;
            for i in 0..len {
                dst[base + i * step] = sum / n;
                sum += at(i as isize + r as isize + 1) - at(i as isize - r as isize);
            }
        }
    };
    for _ in 0..3 {
        pass(&buf, &mut tmp, w, h, w, 1);
        pass(&tmp, &mut buf, h, w, 1, w);
    }
    for (a, v) in alpha.iter_mut().zip(buf) {
        *a = v.round().clamp(0.0, 255.0) as u8;
    }
}

/// The 256×256 coverage of `key` cut out of canvas-sized coverage (`None` if all zero).
pub fn tile_from_full(full: &[u8], width: u32, height: u32, key: TileKey) -> Option<Vec<u8>> {
    let mut out = vec![0u8; TILE * TILE];
    let o = key.origin();
    let mut any = false;
    for ty in 0..TILE {
        let y = o.y + ty as i32;
        if y < 0 || y >= height as i32 {
            continue;
        }
        for tx in 0..TILE {
            let x = o.x + tx as i32;
            if x < 0 || x >= width as i32 {
                continue;
            }
            let v = full[y as usize * width as usize + x as usize];
            out[ty * TILE + tx] = v;
            any |= v != 0;
        }
    }
    any.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_covers_its_inside_with_soft_edges() {
        let sq = [Vec2::new(10.0, 10.0), Vec2::new(50.5, 10.0), Vec2::new(50.5, 50.0), Vec2::new(10.0, 50.0)];
        let cov = rasterize_polygon(&sq, TileKey { x: 0, y: 0 }).unwrap();
        assert_eq!(cov[30 * TILE + 30], 255);
        assert_eq!(cov[30 * TILE + 5], 0);
        assert_eq!(cov[5 * TILE + 30], 0);
        // x = 50 is half covered (edge at 50.5).
        assert!((cov[30 * TILE + 50] as i32 - 128).abs() <= 2, "{}", cov[30 * TILE + 50]);
        assert!(rasterize_polygon(&sq, TileKey { x: 1, y: 0 }).is_none());
    }

    #[test]
    fn modes_combine_coverage() {
        let a = vec![200u8; TILE * TILE];
        let b = vec![255u8; TILE * TILE];
        assert_eq!(combine(Some(&a), Some(&b), SelectionMode::Subtract)[0], 0);
        assert_eq!(combine(Some(&a), None, SelectionMode::Add)[0], 200);
        assert_eq!(combine(Some(&a), None, SelectionMode::Replace)[0], 0);
    }

    #[test]
    fn outline_of_a_square_is_one_closed_loop() {
        let lines = outline(100, 100, 2, |x, y| if (20..60).contains(&x) && (30..70).contains(&y) { 255 } else { 0 });
        assert_eq!(lines.len(), 1, "{lines:?}");
        let l = &lines[0];
        assert_eq!(l.first(), l.last(), "closed");
        let xs: Vec<f32> = l.iter().map(|p| p[0]).collect();
        let min = xs.iter().cloned().fold(f32::MAX, f32::min);
        let max = xs.iter().cloned().fold(f32::MIN, f32::max);
        assert!((min - 19.0).abs() <= 2.0 && (max - 59.0).abs() <= 2.0, "{min} {max}");
    }

    #[test]
    fn flood_fills_a_connected_region_only() {
        // 8x4: left half red, right half blue, with a red column at x=7 (not connected).
        let (w, h) = (8u32, 4u32);
        let mut img = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let red = x < 4 || x == 7;
                img[i..i + 4].copy_from_slice(&if red { [255, 0, 0, 255] } else { [0, 0, 255, 255] });
                if x == 7 { img[i..i + 4].copy_from_slice(&[255, 0, 0, 255]); }
                if x >= 4 && x < 7 { img[i..i + 4].copy_from_slice(&[0, 0, 255, 255]); }
            }
        }
        let cov = flood(&img, w, h, 1, 1, 0.1);
        assert!((0..h).all(|y| (0..4).all(|x| cov[(y * w + x) as usize] == 255)));
        assert!((0..h).all(|y| (4..8).all(|x| cov[(y * w + x) as usize] == 0)), "x=7 is red but not connected");
    }

    #[test]
    fn feather_softens_an_edge_symmetrically() {
        let (w, h) = (64u32, 8u32);
        let mut a: Vec<u8> = (0..w * h).map(|i| if i % w < 32 { 255 } else { 0 }).collect();
        feather(&mut a, w, h, 8.0);
        let row = &a[(4 * w) as usize..(5 * w) as usize];
        assert!(row[10] > 245 && row[54] < 10, "far from the edge stays put");
        assert!((row[31] as i32 + row[32] as i32 - 255).abs() < 12, "the edge sits at half");
        assert!(row[28] < 250 && row[35] > 5, "the edge is soft");
    }
}
