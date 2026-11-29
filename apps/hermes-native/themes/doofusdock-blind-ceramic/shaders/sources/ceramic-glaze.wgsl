@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(idx & 1u) * 2 - 1);
    let y = f32(i32((idx >> 1u) & 1u) * 2 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let grain = 0.014 * sin(pos.x * 0.9 + pos.y * 0.7) + 0.01 * cos(pos.y * 1.1);
    let sheen = 0.03 * (1.0 - distance(vec2<f32>(pos.z, pos.w), vec2<f32>(0.35, 0.25)));
    return vec4<f32>(clamp(0.955 + sheen + grain, 0.86, 1.0), clamp(0.935 + sheen + grain, 0.84, 0.99), clamp(0.895 + sheen + grain, 0.80, 0.96), 1.0);
}
