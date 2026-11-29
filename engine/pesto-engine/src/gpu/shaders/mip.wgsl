// Mip generation for the canvas composite texture.

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

@vertex
fn vs_full(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    let x = f32((vi << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vi & 2u) * 2.0 - 1.0;
    return vec4(x, y, 0.0, 1.0);
}

// 2x2 box downsample: the bilinear tap at the shared corner averages four texels.
@fragment
fn fs_down(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let dst_size = vec2<f32>(textureDimensions(src)) * 0.5;
    return textureSampleLevel(src, samp, p.xy / max(floor(dst_size), vec2(1.0)), 0.0);
}
