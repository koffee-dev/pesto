// Tile compositing into the canvas composite texture.

struct TileDraw {
    origin: vec2<f32>,   // tile origin in canvas px (= framebuffer px)
    opacity: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> T: TileDraw;
@group(0) @binding(1) var tile: texture_2d<f32>;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

// Premultiplied tile scaled by layer opacity; blend state decides replace vs "over".
@fragment
fn fs_tile(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let local = vec2<i32>(p.xy - T.origin);
    return textureLoad(tile, local, 0) * T.opacity;
}
