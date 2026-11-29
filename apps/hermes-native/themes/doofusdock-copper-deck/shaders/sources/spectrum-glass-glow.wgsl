@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(idx & 1u) * 2 - 1);
    let y = f32(i32((idx >> 1u) & 1u) * 2 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let d = distance(vec2<f32>(pos.z, pos.w), vec2<f32>(0.5, 0.58));
    let glow = exp(-d * 3.4) * 0.16;
    let glint = pow(clamp(1.0 - (pos.z * 0.7 + pos.w * 0.9), 0.0, 1.0), 3.0) * 0.035;
    let r = clamp(0.035 + glow * 0.14 + glint * 0.6, 0.02, 0.22);
    let g = clamp(0.070 + glow * 0.78 + glint * 0.85, 0.04, 0.42);
    let b = clamp(0.082 + glow * 0.80 + glint * 0.90, 0.05, 0.44);
    return vec4<f32>(r, g, b, 1.0);
}
