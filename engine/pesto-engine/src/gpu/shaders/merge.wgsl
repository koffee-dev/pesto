// Merges one stroke-buffer tile into a layer tile (or a composite target), Photoshop style:
// the stroke buffer holds accumulated flow; opacity is applied once here, so a stroke never
// exceeds its opacity and soft low-flow brushes still reach it.

struct M {
    mode: u32,          // 0 normal, 1 multiply, 2 erase
    alpha_lock: u32,
    opacity: f32,
    grain_enabled: u32, // stroke-level texture ("texture each tip" off)
    tile_origin: vec2<f32>,
    grain_index: u32,
    grain_mode: u32,    // 0 multiply, 1 subtract, 2 height
    grain_scale: f32,
    brightness: f32,
    contrast: f32,
    depth: f32,
    clip: u32,          // 1: the stroke only lands inside the selection (binding 5's alpha)
};

@group(0) @binding(0) var<uniform> U: M;
@group(0) @binding(1) var layer: texture_2d<f32>;
@group(0) @binding(2) var stroke: texture_2d<f32>;
@group(0) @binding(3) var grains: texture_2d_array<f32>;
@group(0) @binding(4) var samp_repeat: sampler;
@group(0) @binding(5) var selection: texture_2d<f32>;

fn textured(a: f32, canvas: vec2<f32>) -> f32 {
    let gsize = f32(textureDimensions(grains).x);
    var g = textureSampleLevel(grains, samp_repeat, canvas / (gsize * U.grain_scale), U.grain_index, 0.0).r;
    g = clamp((g - 0.5) * (1.0 + U.contrast) + 0.5 + U.brightness, 0.0, 1.0);
    if (U.grain_mode == 0u) {
        return a * mix(1.0, g, U.depth);
    } else if (U.grain_mode == 1u) {
        return max(a - (1.0 - g) * U.depth, 0.0);
    }
    return a * smoothstep(g - U.depth, g + 1e-4, a);
}

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(p.xy);
    let l = textureLoad(layer, ip, 0);
    // Stroke buffer stores (average colour, transmittance); convert to premultiplied.
    let st = textureLoad(stroke, ip, 0);
    var sa = 1.0 - st.a;
    if (U.grain_enabled == 1u) {
        sa = textured(sa, U.tile_origin + p.xy);
    }
    if (U.clip == 1u) {
        sa = sa * textureLoad(selection, ip, 0).a;
    }
    let s = vec4(st.rgb * sa, sa) * U.opacity;
    var o: vec4<f32>;
    if (U.mode == 0u) {
        o = s + l * (1.0 - s.a);
    } else if (U.mode == 2u) {
        o = l * (1.0 - s.a);
    } else {
        o = vec4(s.rgb * (1.0 - l.a) + l.rgb * (1.0 - s.a) + s.rgb * l.rgb, s.a + l.a - s.a * l.a);
    }
    if (U.alpha_lock == 1u && U.mode != 2u) {
        if (o.a > 0.0) {
            o = vec4(o.rgb * (l.a / o.a), l.a);
        } else {
            o = vec4(0.0);
        }
    }
    return o;
}
