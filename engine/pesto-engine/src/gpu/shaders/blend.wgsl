// Per-tile layer blend; mirrors `blend_reference` in gpu/blend.rs (keep the two in sync).

struct BlendUniform {
    mode: u32,
    opacity: f32,
    has_mask: u32,
    has_clip: u32,
};

@group(0) @binding(0) var<uniform> U: BlendUniform;
@group(0) @binding(1) var dst_tex: texture_2d<f32>;
@group(0) @binding(2) var src_tex: texture_2d<f32>;
@group(0) @binding(3) var mask_tex: texture_2d<f32>;
@group(0) @binding(4) var clip_tex: texture_2d<f32>;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

fn unpremul(c: vec4<f32>) -> vec3<f32> {
    if (c.a <= 0.0) { return vec3(0.0); }
    return clamp(c.rgb / c.a, vec3(0.0), vec3(1.0));
}

fn screen1(s: f32, d: f32) -> f32 { return s + d - s * d; }

fn dodge1(s: f32, d: f32) -> f32 {
    if (d <= 0.0) { return 0.0; }
    if (s >= 1.0) { return 1.0; }
    return min(1.0, d / (1.0 - s));
}

fn burn1(s: f32, d: f32) -> f32 {
    if (d >= 1.0) { return 1.0; }
    if (s <= 0.0) { return 0.0; }
    return 1.0 - min(1.0, (1.0 - d) / s);
}

fn hard1(s: f32, d: f32) -> f32 {
    if (s <= 0.5) { return d * 2.0 * s; }
    return screen1(2.0 * s - 1.0, d);
}

fn soft1(s: f32, d: f32) -> f32 {
    if (s <= 0.5) { return d - (1.0 - 2.0 * s) * d * (1.0 - d); }
    var dd = sqrt(d);
    if (d <= 0.25) { dd = ((16.0 * d - 12.0) * d + 4.0) * d; }
    return d + (2.0 * s - 1.0) * (dd - d);
}

fn vivid1(s: f32, d: f32) -> f32 {
    if (s <= 0.5) { return burn1(2.0 * s, d); }
    return dodge1(2.0 * (s - 0.5), d);
}

fn sep(m: u32, s: f32, d: f32) -> f32 {
    switch (m) {
        case 0u: { return s; }
        case 1u: { return s * d; }
        case 2u: { return min(s, d); }
        case 3u: { return burn1(s, d); }
        case 4u: { return max(0.0, s + d - 1.0); }
        case 5u: { return max(s, d); }
        case 6u: { return screen1(s, d); }
        case 7u: { return dodge1(s, d); }
        case 8u: { return min(1.0, s + d); }
        case 9u: { return hard1(d, s); }
        case 10u: { return soft1(s, d); }
        case 11u: { return hard1(s, d); }
        case 12u: { return vivid1(s, d); }
        case 13u: { return clamp(d + 2.0 * s - 1.0, 0.0, 1.0); }
        case 14u: {
            if (s <= 0.5) { return min(d, 2.0 * s); }
            return max(d, 2.0 * s - 1.0);
        }
        case 15u: { return select(0.0, 1.0, s + d >= 1.0); }
        case 16u: { return abs(d - s); }
        case 17u: { return s + d - 2.0 * s * d; }
        case 18u: { return max(0.0, d - s); }
        case 19u: {
            if (s <= 0.0) { return 1.0; }
            return min(1.0, d / s);
        }
        default: { return s; }
    }
}

fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3(0.3, 0.59, 0.11)); }

fn clip_color(c: vec3<f32>) -> vec3<f32> {
    let l = lum(c);
    let n = min(c.r, min(c.g, c.b));
    let x = max(c.r, max(c.g, c.b));
    var o = c;
    if (n < 0.0) { o = l + (o - l) * l / (l - n); }
    if (x > 1.0) { o = l + (o - l) * (1.0 - l) / (x - l); }
    return o;
}

fn set_lum(c: vec3<f32>, l: f32) -> vec3<f32> { return clip_color(c + (l - lum(c))); }

fn sat(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); }

fn set_sat(c: vec3<f32>, s: f32) -> vec3<f32> {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    if (mx <= mn) { return vec3(0.0); }
    return (c - mn) * s / (mx - mn);
}

fn blend_fn(m: u32, cs: vec3<f32>, cd: vec3<f32>) -> vec3<f32> {
    switch (m) {
        case 20u: { return set_lum(set_sat(cs, sat(cd)), lum(cd)); }
        case 21u: { return set_lum(set_sat(cd, sat(cs)), lum(cd)); }
        case 22u: { return set_lum(cs, lum(cd)); }
        case 23u: { return set_lum(cd, lum(cs)); }
        default: { return vec3(sep(m, cs.r, cd.r), sep(m, cs.g, cd.g), sep(m, cs.b, cd.b)); }
    }
}

@fragment
fn fs_blend(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let xy = vec2<i32>(p.xy);
    let d = textureLoad(dst_tex, xy, 0);
    var k = U.opacity;
    if (U.has_mask != 0u) { k = k * (1.0 - textureLoad(mask_tex, xy, 0).a); }
    if (U.has_clip != 0u) { k = k * textureLoad(clip_tex, xy, 0).a; }
    let s = textureLoad(src_tex, xy, 0) * k;
    let b = blend_fn(U.mode, unpremul(s), unpremul(d));
    let rgb = (1.0 - s.a) * d.rgb + (1.0 - d.a) * s.rgb + s.a * d.a * b;
    return clamp(vec4(rgb, s.a + d.a - s.a * d.a), vec4(0.0), vec4(1.0));
}
