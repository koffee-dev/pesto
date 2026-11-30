// Move & transform: renders one destination tile of a layer mapped through a 2D affine transform.
// The source is the layer's used area copied into one texture; `inv` maps destination canvas px back
// to source canvas px. Premultiplied pixels filter correctly with plain bilinear sampling.

struct T {
    inv0: vec4<f32>,       // a, b, c (x' = a x + b y + c)
    inv1: vec4<f32>,       // d, e, f (y' = d x + e y + f)
    tile_origin: vec2<f32>,
    src_origin: vec2<f32>,
    src_size: vec2<f32>,
    supersample: u32,      // 1 when shrinking: average 4 taps across the source footprint
    _pad: u32,
};

@group(0) @binding(0) var<uniform> U: T;
@group(0) @binding(1) var src: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

fn to_src(p: vec2<f32>) -> vec2<f32> {
    return vec2(dot(U.inv0.xy, p) + U.inv0.z, dot(U.inv1.xy, p) + U.inv1.z) - U.src_origin;
}

// One bilinear tap; outside the source area is transparent (faded over half a texel, so edges stay
// anti-aliased instead of smearing the border pixels outward).
fn tap(s: vec2<f32>) -> vec4<f32> {
    let inside = min(min(s.x, s.y), min(U.src_size.x - s.x, U.src_size.y - s.y));
    let fade = clamp(inside + 0.5, 0.0, 1.0);
    if (fade <= 0.0) {
        return vec4(0.0);
    }
    return textureSampleLevel(src, samp, s / U.src_size, 0.0) * fade;
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let canvas = U.tile_origin + p.xy;
    if (U.supersample == 0u) {
        return tap(to_src(canvas));
    }
    // Rotated-grid 4 taps a quarter pixel apart in destination space.
    var sum = vec4(0.0);
    sum += tap(to_src(canvas + vec2(-0.375, -0.125)));
    sum += tap(to_src(canvas + vec2(0.125, -0.375)));
    sum += tap(to_src(canvas + vec2(0.375, 0.125)));
    sum += tap(to_src(canvas + vec2(-0.125, 0.375)));
    return sum * 0.25;
}
