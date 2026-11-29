@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(idx & 1u) * 2 - 1);
    let y = f32(i32((idx >> 1u) & 1u) * 2 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let light = clamp(1.0 - (pos.z * 0.65 + pos.w * 0.55), 0.0, 1.0);
    let key = pow(light, 1.5) * 0.038;
    let y_row = floor(pos.y);
    let h1 = fract(sin(y_row * 12.9898 + floor(pos.x * 0.04) * 78.233) * 43758.5453);
    let h2 = fract(sin(y_row * 39.346 + floor(pos.x * 0.11 + 17.0) * 19.137) * 24634.6345);
    let micro = ((h1 * 0.6 + h2 * 0.4) - 0.5) * 0.014;
    let vig = 0.022 * (1.0 - clamp(distance(vec2<f32>(pos.z, pos.w), vec2<f32>(0.42, 0.36)) * 1.15, 0.0, 1.0));
    let base = clamp(0.105 + key + micro + vig, 0.06, 0.19);
    return vec4<f32>(base, base * 1.02, base * 1.07, 1.0);
}
