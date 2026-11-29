@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(idx & 1u) * 2 - 1);
    let y = f32(i32((idx >> 1u) & 1u) * 2 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let d = distance(vec2<f32>(pos.z, pos.w), vec2<f32>(0.45, 0.52));
    let glow = exp(-d * 2.5) * 0.42;
    let wave = 0.06 * sin(pos.z * 12.0 + pos.w * 4.0);
    return vec4<f32>(clamp(0.08 + glow * 0.40 + wave, 0.04, 0.55), clamp(0.28 + glow * 0.72 + wave, 0.16, 0.82), clamp(0.56 + glow * 0.85, 0.35, 0.98), 1.0);
}
