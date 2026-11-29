@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(idx & 1u) * 2 - 1);
    let y = f32(i32((idx >> 1u) & 1u) * 2 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let diag = clamp(pos.z * 0.58 + pos.w * 0.42, 0.0, 1.0);
    let spec = exp(-pow((diag - 0.24) * 3.4, 2.0)) * 0.14;
    let grain = (fract(sin(floor(pos.x * 0.25 + pos.y * 0.75) * 19.31) * 43758.5453) - 0.5) * 0.014;
    let shadow_edge = smoothstep(0.45, 1.0, diag) * 0.18;
    let r = clamp(0.70 + spec + grain - shadow_edge * 0.85, 0.22, 0.92);
    let g = clamp(0.45 + spec * 0.82 + grain * 0.7 - shadow_edge * 0.92, 0.13, 0.72);
    let b = clamp(0.28 + spec * 0.65 + grain * 0.5 - shadow_edge * 0.95, 0.07, 0.52);
    return vec4<f32>(r, g, b, 1.0);
}
