// Draws the canvas composite onto the screen with the view transform.

struct View {
    m0: vec4<f32>,          // canvas->screen matrix columns (xyz used)
    m1: vec4<f32>,
    m2: vec4<f32>,
    viewport: vec2<f32>,
    canvas: vec2<f32>,
    bg: vec4<f32>,          // background colour (premultiplied), used when mode == 0
    mode: u32,              // 0 colour, 1 checkerboard
    checker_px: f32,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> V: View;
@group(0) @binding(1) var composite: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) canvas: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
        vec2(0.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0),
    );
    let c = corners[vi] * V.canvas;
    let m = mat3x3<f32>(V.m0.xyz, V.m1.xyz, V.m2.xyz);
    let s = (m * vec3(c, 1.0)).xy;
    var out: VOut;
    out.pos = vec4(s.x / V.viewport.x * 2.0 - 1.0, 1.0 - s.y / V.viewport.y * 2.0, 0.0, 1.0);
    out.canvas = c;
    return out;
}

@fragment
fn fs(in: VOut) -> @location(0) vec4<f32> {
    let c = textureSample(composite, samp, in.canvas / V.canvas);
    var bg = V.bg;
    if (V.mode == 1u) {
        let cell = vec2<i32>(floor(in.pos.xy / V.checker_px));
        let odd = ((cell.x + cell.y) & 1) == 1;
        bg = select(vec4(1.0), vec4(0.85, 0.85, 0.85, 1.0), odd);
    }
    return vec4(c.rgb + bg.rgb * (1.0 - c.a), 1.0);
}
