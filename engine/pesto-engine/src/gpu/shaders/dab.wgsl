// Accumulates a batch of brush dabs into one 256x256 stroke-buffer tile.
//
// Storage per pixel (RGBA16F): rgb = average (un-premultiplied) stroke colour, a = transmittance
// T = 1 - stroke alpha. Both stay precise in half floats: T shrinks multiplicatively (never stalls
// near full coverage) and the average colour of a single-colour stroke is exactly that colour.
// Each pass reads the previous state and writes the new one (ping-pong), doing the per-dab
// "over" accumulation in fp32 registers.

struct Params {
    tip_kind: u32,      // 0 = computed round, 1 = bitmap
    tip_index: u32,
    hardness: f32,
    grain_enabled: u32,
    grain_index: u32,
    grain_scale: f32,   // canvas px per grain texel
    brightness: f32,
    contrast: f32,
    mode: u32,          // 0 multiply, 1 subtract, 2 height
    flip_x: f32,        // 1 or -1
    flip_y: f32,
    count: u32,         // dabs in this batch
    tile_origin: vec2<f32>,
    _pad: vec2<f32>,
};

struct Dab {
    center: vec2<f32>,
    _pad0: vec2<f32>,
    shape: vec4<f32>,   // diameter, angle, roundness, flow
    color: vec4<f32>,   // sRGB-encoded, straight alpha
    extra: vec4<f32>,   // texture depth, unused x3
};

const MAX_DABS: u32 = 256u;

@group(0) @binding(0) var<uniform> P: Params;
@group(0) @binding(1) var<uniform> D: array<Dab, MAX_DABS>;
@group(0) @binding(2) var prev: texture_2d<f32>;
@group(0) @binding(3) var tips: texture_2d_array<f32>;
@group(0) @binding(4) var grains: texture_2d_array<f32>;
@group(0) @binding(5) var samp_clamp: sampler;
@group(0) @binding(6) var samp_repeat: sampler;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

fn grain_at(canvas: vec2<f32>) -> f32 {
    let gsize = f32(textureDimensions(grains).x);
    let g = textureSampleLevel(grains, samp_repeat, canvas / (gsize * P.grain_scale), P.grain_index, 0.0).r;
    return clamp((g - 0.5) * (1.0 + P.contrast) + 0.5 + P.brightness, 0.0, 1.0);
}

fn dab_alpha(d: Dab, canvas: vec2<f32>, grain: f32) -> f32 {
    let diameter = max(d.shape.x, 1.0);
    let radius = diameter * 0.5;
    let roundness = max(d.shape.z, 0.01);
    let rel = canvas - d.center;
    // Cheap reject outside the dab's bounding circle (+1 px for anti-aliasing).
    if (dot(rel, rel) > (radius + 1.5) * (radius + 1.5)) {
        return 0.0;
    }
    let ca = cos(d.shape.y);
    let sa = sin(d.shape.y);
    let local = vec2(rel.x * ca + rel.y * sa, -rel.x * sa + rel.y * ca);
    let uv = vec2(local.x / radius, local.y / (radius * roundness));
    var cov = 0.0;
    if (P.tip_kind == 0u) {
        let r = length(uv);
        // One-pixel anti-aliased edge centred on the tip radius.
        let aa = 1.0 / radius;
        let edge = 1.0 - smoothstep(1.0 - aa, 1.0 + aa, r);
        var soft = 1.0;
        if (P.hardness < 1.0) {
            soft = 1.0 - smoothstep(P.hardness, 1.0, r);
        }
        cov = edge * soft;
    } else {
        let st = vec2(uv.x * P.flip_x, uv.y * P.flip_y) * 0.5 + 0.5;
        if (all(st >= vec2(0.0)) && all(st <= vec2(1.0))) {
            let lod = max(log2(f32(textureDimensions(tips).x) / diameter), 0.0);
            cov = textureSampleLevel(tips, samp_clamp, st, P.tip_index, lod).r;
        }
    }
    // Dabs under 1 px are drawn at 1 px with alpha scaled by area, so they never vanish.
    let sub = min(d.shape.x, 1.0);
    var a = cov * d.shape.w * sub * sub * d.color.a;
    if (P.grain_enabled == 1u) {
        let depth = d.extra.x;
        if (P.mode == 0u) {
            a = a * mix(1.0, grain, depth);
        } else if (P.mode == 1u) {
            a = max(a - (1.0 - grain) * depth, 0.0);
        } else {
            a = a * smoothstep(grain - depth, grain + 1e-4, a);
        }
    }
    return clamp(a, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let state = textureLoad(prev, vec2<i32>(p.xy), 0);
    var color = state.rgb;
    var t = state.a;
    let canvas = P.tile_origin + p.xy;
    var grain = 1.0;
    if (P.grain_enabled == 1u) {
        grain = grain_at(canvas);
    }
    for (var i = 0u; i < P.count; i = i + 1u) {
        let d = D[i];
        let a = dab_alpha(d, canvas, grain);
        if (a > 0.0) {
            let s_old = 1.0 - t;
            let s_new = a + s_old * (1.0 - a);
            color = (color * s_old * (1.0 - a) + d.color.rgb * a) / max(s_new, 1e-6);
            t = t * (1.0 - a);
        }
    }
    return vec4(color, t);
}
