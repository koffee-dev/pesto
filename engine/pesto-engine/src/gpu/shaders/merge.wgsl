// Merges one stroke-buffer tile into a layer tile (or a composite target), Photoshop style:
// the stroke buffer holds accumulated flow; opacity is applied once here, so a stroke never
// exceeds its opacity and soft low-flow brushes still reach it.

struct M {
    mode: u32,        // 0 normal, 1 multiply, 2 erase
    alpha_lock: u32,
    opacity: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> U: M;
@group(0) @binding(1) var layer: texture_2d<f32>;
@group(0) @binding(2) var stroke: texture_2d<f32>;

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
    let sa = 1.0 - st.a;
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
