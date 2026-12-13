//! Deterministic 2D Vector Canvas & embedded 3D Viewport painter (`VR` / Phase 3).
//!
//! Translates [`VectorCanvasSpec`] (dashed grids, Bezier curves, gradient area fills,
//! phosphor traces) and [`Viewport3dSpec`] (perspective wireframe/resonator projections)
//! into bounded `egui::Painter` geometry reusable under both hardware WGPU and CPU paths.

use crate::compiled_theme::contour::parse_hex_color;
use doofusdock_core::{
    VectorCanvasPrimitive, VectorCanvasSpec, VectorStrokeStyle, Viewport3dScenePreset,
    Viewport3dSpec,
};
use egui::{Color32, Pos2, Rect, Shape, Stroke, epaint::Mesh, pos2};

fn to_canvas_pos(rect: Rect, norm: [f32; 2]) -> Pos2 {
    pos2(
        rect.left() + norm[0] * rect.width(),
        rect.top() + norm[1] * rect.height(),
    )
}

fn color_or(hex: &str, fallback: Color32) -> Color32 {
    parse_hex_color(hex, 1.0).unwrap_or(fallback)
}

fn lerp_color32(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (f32::from(a.r()) * inv + f32::from(b.r()) * t).round() as u8,
        (f32::from(a.g()) * inv + f32::from(b.g()) * t).round() as u8,
        (f32::from(a.b()) * inv + f32::from(b.b()) * t).round() as u8,
        (f32::from(a.a()) * inv + f32::from(b.a()) * t).round() as u8,
    )
}

fn scale_alpha(color: Color32, factor: f32) -> Color32 {
    let [r, g, b, a] = color.to_array();
    let na = (f32::from(a) * factor.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_premultiplied(
        (f32::from(r) * factor.clamp(0.0, 1.0)).round() as u8,
        (f32::from(g) * factor.clamp(0.0, 1.0)).round() as u8,
        (f32::from(b) * factor.clamp(0.0, 1.0)).round() as u8,
        na,
    )
}

fn emit_styled_segments(
    painter: &egui::Painter,
    pts: &[Pos2],
    closed: bool,
    style: &VectorStrokeStyle,
) -> usize {
    if pts.len() < 2 {
        return 0;
    }
    let color = color_or(&style.color, Color32::WHITE);
    let mut shapes = 0usize;

    let mut passes = Vec::new();
    if style.glow_radius_px > 0.0 && style.glow_opacity > 0.0 {
        passes.push((
            style.width_px + style.glow_radius_px * 1.6,
            scale_alpha(color, style.glow_opacity * 0.45),
        ));
        passes.push((
            style.width_px + style.glow_radius_px * 0.8,
            scale_alpha(color, style.glow_opacity * 0.75),
        ));
    }
    passes.push((style.width_px, color));

    let seg_count = if closed { pts.len() } else { pts.len() - 1 };
    for (width_px, pass_color) in passes {
        let stroke = Stroke::new(width_px, pass_color);
        if style.dash_pattern_px.is_empty() {
            let mut ring = pts.to_vec();
            if closed {
                ring.push(pts[0]);
            }
            painter.add(Shape::line(ring, stroke));
            shapes += 1;
        } else {
            let pattern = &style.dash_pattern_px;
            for i in 0..seg_count {
                let a = pts[i];
                let b = pts[(i + 1) % pts.len()];
                let delta = b - a;
                let total_len = delta.length();
                if total_len < 1e-4 {
                    continue;
                }
                let dir = delta / total_len;
                let mut dist = 0.0_f32;
                let mut pat_idx = 0usize;
                let mut draw = true;
                while dist < total_len {
                    let step = pattern[pat_idx % pattern.len()].max(0.5);
                    let next = (dist + step).min(total_len);
                    if draw {
                        painter.line_segment([a + dir * dist, a + dir * next], stroke);
                        shapes += 1;
                    }
                    dist = next;
                    pat_idx += 1;
                    draw = !draw;
                }
            }
        }
    }
    shapes
}

fn emit_area_gradient(
    painter: &egui::Painter,
    rect: Rect,
    pts: &[Pos2],
    top_hex: &str,
    bottom_hex: &str,
) -> usize {
    if pts.len() < 2 {
        return 0;
    }
    let top_color = color_or(top_hex, Color32::WHITE);
    let bot_color = color_or(bottom_hex, Color32::TRANSPARENT);
    let baseline_y = rect.bottom();
    let mut mesh = Mesh::default();
    let h = rect.height().max(1.0);
    for (idx, p) in pts.iter().enumerate() {
        let t = ((p.y - rect.top()) / h).clamp(0.0, 1.0);
        let c_top = lerp_color32(top_color, bot_color, t);
        mesh.colored_vertex(*p, c_top);
        mesh.colored_vertex(pos2(p.x, baseline_y), bot_color);
        if idx > 0 {
            let base = ((idx - 1) * 2) as u32;
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base + 1, base + 3, base + 2);
        }
    }
    painter.add(Shape::mesh(mesh));
    1
}

/// Paint a validated [`VectorCanvasSpec`] into `rect`. Returns count of emitted shapes.
pub fn paint_vector_canvas(
    painter: &egui::Painter,
    rect: Rect,
    spec: &VectorCanvasSpec,
) -> Result<usize, String> {
    spec.validate()?;
    if !rect.is_positive() {
        return Err("VectorCanvas rect must have positive width and height.".into());
    }
    let mut emitted = 0usize;
    let clip_painter = painter.with_clip_rect(rect);

    if let Some(ref bg) = spec.background_color {
        clip_painter.rect_filled(rect, 0.0, color_or(bg, Color32::BLACK));
        emitted += 1;
    }

    for prim in &spec.primitives {
        match prim {
            VectorCanvasPrimitive::DashedGrid { cols, rows, stroke } => {
                for c in 1..*cols {
                    let u = c as f32 / *cols as f32;
                    let line = [
                        pos2(rect.left() + u * rect.width(), rect.top()),
                        pos2(rect.left() + u * rect.width(), rect.bottom()),
                    ];
                    emitted += emit_styled_segments(&clip_painter, &line, false, stroke);
                }
                for r in 1..*rows {
                    let v = r as f32 / *rows as f32;
                    let line = [
                        pos2(rect.left(), rect.top() + v * rect.height()),
                        pos2(rect.right(), rect.top() + v * rect.height()),
                    ];
                    emitted += emit_styled_segments(&clip_painter, &line, false, stroke);
                }
            }
            VectorCanvasPrimitive::Polyline {
                points_norm,
                closed,
                stroke,
                fill_gradient_top,
                fill_gradient_bottom,
            } => {
                let pts: Vec<Pos2> = points_norm
                    .iter()
                    .map(|&p| to_canvas_pos(rect, p))
                    .collect();
                if let (Some(top), Some(bot)) = (fill_gradient_top, fill_gradient_bottom) {
                    emitted += emit_area_gradient(&clip_painter, rect, &pts, top, bot);
                }
                emitted += emit_styled_segments(&clip_painter, &pts, *closed, stroke);
            }
            VectorCanvasPrimitive::CubicCurve {
                p0,
                c1,
                c2,
                p3,
                subdivisions,
                stroke,
            } => {
                let n = (*subdivisions).max(2);
                let mut pts = Vec::with_capacity(usize::from(n) + 1);
                for i in 0..=n {
                    let t = f32::from(i) / f32::from(n);
                    let u = 1.0 - t;
                    let uu = u * u;
                    let tt = t * t;
                    let px = uu * u * p0[0]
                        + 3.0 * uu * t * c1[0]
                        + 3.0 * u * tt * c2[0]
                        + tt * t * p3[0];
                    let py = uu * u * p0[1]
                        + 3.0 * uu * t * c1[1]
                        + 3.0 * u * tt * c2[1]
                        + tt * t * p3[1];
                    pts.push(to_canvas_pos(rect, [px, py]));
                }
                emitted += emit_styled_segments(&clip_painter, &pts, false, stroke);
            }
            VectorCanvasPrimitive::PhosphorTrace {
                samples_norm,
                core_color,
                halo_color,
                core_width_px,
                halo_width_px,
                persistence_alpha,
            } => {
                let pts: Vec<Pos2> = samples_norm
                    .iter()
                    .map(|&p| to_canvas_pos(rect, p))
                    .collect();
                let halo = scale_alpha(
                    color_or(halo_color, Color32::GOLD),
                    *persistence_alpha * 0.45,
                );
                let core = scale_alpha(color_or(core_color, Color32::WHITE), *persistence_alpha);
                clip_painter.add(Shape::line(pts.clone(), Stroke::new(*halo_width_px, halo)));
                clip_painter.add(Shape::line(pts, Stroke::new(*core_width_px, core)));
                emitted += 2;
            }
        }
    }

    Ok(emitted)
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = dot3(v, v).sqrt().max(1e-6);
    [v[0] / len, v[1] / len, v[2] / len]
}

fn project_point(pt: [f32; 3], spec: &Viewport3dSpec, rect: Rect) -> Option<(Pos2, f32)> {
    let angle = spec.turntable_angle_deg.to_radians();
    let (sa, ca) = angle.sin_cos();
    let rotated = [pt[0] * ca - pt[2] * sa, pt[1], pt[0] * sa + pt[2] * ca];

    let forward = normalize3(sub3(spec.camera.target, spec.camera.eye));
    let right = normalize3(cross3(forward, spec.camera.up));
    let up = cross3(right, forward);

    let rel = sub3(rotated, spec.camera.eye);
    let cam_x = dot3(rel, right);
    let cam_y = dot3(rel, up);
    let cam_z = dot3(rel, forward);
    if cam_z <= spec.camera.near_plane || cam_z >= spec.camera.far_plane {
        return None;
    }

    let tan_half_fov = (0.5 * spec.camera.fov_y_deg.to_radians()).tan().max(1e-4);
    let aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
    let ndc_x = cam_x / (cam_z * tan_half_fov * aspect);
    let ndc_y = cam_y / (cam_z * tan_half_fov);
    let sx = rect.center().x + ndc_x * (rect.width() * 0.5);
    let sy = rect.center().y - ndc_y * (rect.height() * 0.5);
    Some((pos2(sx, sy), cam_z))
}

/// Paint a deterministic perspective 3D scene for [`Viewport3dSpec`].
pub fn paint_viewport_3d_frame(
    painter: &egui::Painter,
    rect: Rect,
    spec: &Viewport3dSpec,
) -> Result<usize, String> {
    spec.validate()?;
    if !rect.is_positive() {
        return Err("Viewport3d rect must have positive width and height.".into());
    }
    let clip_painter = painter.with_clip_rect(rect);
    let bg = color_or(&spec.background_hex, Color32::BLACK);
    let accent = color_or(&spec.accent_hex, Color32::GOLD);
    let grid_color = lerp_color32(bg, accent, 0.32);

    clip_painter.rect_filled(rect, 0.0, bg);
    let mut emitted = 1usize;

    // Perspective floor reference grid (skip heavy floor grid on BrassResonator so bore stands out cleanly).
    if spec.preset != Viewport3dScenePreset::BrassResonator {
        for i in -3..=3 {
            let f = i as f32 * 0.45;
            if let (Some((a, _)), Some((b, _))) = (
                project_point([f, -0.65, -1.35], spec, rect),
                project_point([f, -0.65, 1.35], spec, rect),
            ) {
                clip_painter.line_segment([a, b], Stroke::new(1.0, grid_color));
                emitted += 1;
            }
            if let (Some((a, _)), Some((b, _))) = (
                project_point([-1.35, -0.65, f], spec, rect),
                project_point([1.35, -0.65, f], spec, rect),
            ) {
                clip_painter.line_segment([a, b], Stroke::new(1.0, grid_color));
                emitted += 1;
            }
        }
    } else {
        // Subtle acoustic axis baseline and vertical reference ticks
        let axis_col = lerp_color32(bg, accent, 0.22);
        let mid_y = rect.center().y;
        clip_painter.line_segment(
            [
                pos2(rect.left() + 8.0, mid_y),
                pos2(rect.right() - 8.0, mid_y),
            ],
            Stroke::new(0.8, axis_col),
        );
        emitted += 1;
    }

    if spec.preset == Viewport3dScenePreset::BrassResonator {
        emitted += paint_brass_resonator_wireframe(&clip_painter, rect, spec, accent);
    } else if spec.preset != Viewport3dScenePreset::WireframeGrid {
        let s = 0.48_f32;
        let verts = [
            [-s, -s, -s],
            [s, -s, -s],
            [s, s, -s],
            [-s, s, -s],
            [-s, -s, s],
            [s, -s, s],
            [s, s, s],
            [-s, s, s],
        ];
        let edges = [
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 0),
            (4, 5),
            (5, 6),
            (6, 7),
            (7, 4),
            (0, 4),
            (1, 5),
            (2, 6),
            (3, 7),
        ];
        let mut depth_edges = Vec::new();
        for (ia, ib) in edges {
            if let (Some((pa, za)), Some((pb, zb))) = (
                project_point(verts[ia], spec, rect),
                project_point(verts[ib], spec, rect),
            ) {
                depth_edges.push((0.5 * (za + zb), pa, pb));
            }
        }
        // Painter's order: farthest edges first.
        depth_edges.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_z, pa, pb) in depth_edges {
            clip_painter.line_segment([pa, pb], Stroke::new(2.0, accent));
            emitted += 1;
        }
    }

    Ok(emitted)
}

fn horn_bore_radius(x: f32) -> f32 {
    if x < -2.65 {
        // Mouthpiece rim/cup
        let t = ((x + 2.95) / 0.30).clamp(0.0, 1.0);
        0.24 * (1.0 - t) + 0.068 * t
    } else if x < -2.20 {
        // Mouthpiece shank
        let t = ((x + 2.65) / 0.45).clamp(0.0, 1.0);
        0.068 + 0.036 * t
    } else if x < -0.92 {
        // Leadpipe
        let t = ((x + 2.20) / 1.28).clamp(0.0, 1.0);
        0.104 + 0.028 * t
    } else if x < -0.08 {
        // Valve block bore
        0.132
    } else if x < 1.15 {
        // Conical branch expansion
        let t = ((x + 0.08) / 1.23).clamp(0.0, 1.0);
        0.132 + 0.185 * t.powf(1.25)
    } else {
        // Exponential flaring bell
        let t = ((x - 1.15) / 1.65).clamp(0.0, 1.0);
        0.317 + 0.72 * t.powf(2.65)
    }
}

fn paint_brass_resonator_wireframe(
    painter: &egui::Painter,
    rect: Rect,
    spec: &Viewport3dSpec,
    accent: Color32,
) -> usize {
    let warm_gold = Color32::from_rgb(248, 206, 104);
    let emerald_mid = Color32::from_rgb(112, 224, 166);
    let bright_cyan = lerp_color32(accent, Color32::from_rgb(210, 248, 255), 0.42);
    let mut depth_edges: Vec<(f32, Pos2, Pos2, Color32, f32)> = Vec::with_capacity(1100);
    let mut depth_quads: Vec<(f32, [Pos2; 4], Color32, Color32)> = Vec::with_capacity(640);

    let push_edge = |edges: &mut Vec<(f32, Pos2, Pos2, Color32, f32)>,
                     a: [f32; 3],
                     b: [f32; 3],
                     col: Color32,
                     width: f32| {
        if let (Some((pa, za)), Some((pb, zb))) =
            (project_point(a, spec, rect), project_point(b, spec, rect))
        {
            edges.push((0.5 * (za + zb), pa, pb, col, width));
        }
    };

    let color_along_x = |x: f32| -> Color32 {
        let t = ((x + 2.95) / 5.75).clamp(0.0, 1.0);
        if t < 0.36 {
            lerp_color32(warm_gold, emerald_mid, t / 0.36)
        } else {
            lerp_color32(emerald_mid, bright_cyan, (t - 0.36) / 0.64)
        }
    };

    // Main horn bore rings + translucent Lambertian/Fresnel shaded surface quads.
    let stations: [f32; 28] = [
        -2.95, -2.80, -2.65, -2.40, -2.10, -1.75, -1.40, -1.05, -0.82, -0.58, -0.34, -0.10, 0.16,
        0.42, 0.70, 0.98, 1.24, 1.48, 1.70, 1.92, 2.12, 2.30, 2.46, 2.60, 2.70, 2.76, 2.79, 2.80,
    ];
    let segs = 20usize;
    let mut rings: Vec<Vec<([f32; 3], [f32; 3])>> = Vec::with_capacity(stations.len());
    for &x in &stations {
        let r = horn_bore_radius(x);
        let mut ring = Vec::with_capacity(segs);
        for s in 0..segs {
            let ang = (s as f32 / segs as f32) * std::f32::consts::TAU;
            let ny = ang.sin();
            let nz = ang.cos();
            ring.push(([x, r * ny, r * nz], [0.0, ny, nz]));
        }
        rings.push(ring);
    }

    let light_dir = [0.28_f32, 0.72, 0.63];
    for ri in 0..rings.len() {
        let x = stations[ri];
        let col = color_along_x(x);
        let ring = &rings[ri];
        let ring_w = if ri == 0 || ri >= stations.len() - 2 {
            1.25
        } else {
            0.70
        };
        let is_major_ring = ri == 0 || ri % 2 == 0 || ri >= stations.len() - 3;
        for s in 0..segs {
            let ns = (s + 1) % segs;
            if is_major_ring {
                push_edge(
                    &mut depth_edges,
                    ring[s].0,
                    ring[ns].0,
                    scale_alpha(col, 0.62),
                    ring_w,
                );
            }
            if ri + 1 < rings.len() {
                let next_ring = &rings[ri + 1];
                let mid_x = 0.5 * (x + stations[ri + 1]);
                let base_col = color_along_x(mid_x);
                if let (Some((p0, z0)), Some((p1, z1)), Some((p2, z2)), Some((p3, z3))) = (
                    project_point(ring[s].0, spec, rect),
                    project_point(ring[ns].0, spec, rect),
                    project_point(next_ring[ns].0, spec, rect),
                    project_point(next_ring[s].0, spec, rect),
                ) {
                    let n = [
                        0.0,
                        0.5 * (ring[s].1[1] + ring[ns].1[1]),
                        0.5 * (ring[s].1[2] + ring[ns].1[2]),
                    ];
                    let ndotl = (n[1] * light_dir[1] + n[2] * light_dir[2]).clamp(0.0, 1.0);
                    let fresnel = (1.0 - n[2].abs()).powf(1.8);
                    let alpha = (0.07 + 0.14 * ndotl + 0.22 * fresnel).clamp(0.06, 0.42);
                    let shaded =
                        lerp_color32(base_col, Color32::WHITE, 0.28 * ndotl + 0.35 * fresnel);
                    let z_avg = 0.25 * (z0 + z1 + z2 + z3);
                    let stroke_col = scale_alpha(shaded, 0.18 + 0.24 * fresnel);
                    depth_quads.push((
                        z_avg,
                        [p0, p1, p2, p3],
                        scale_alpha(shaded, alpha),
                        stroke_col,
                    ));
                }
                if s % 4 == 0 {
                    push_edge(
                        &mut depth_edges,
                        ring[s].0,
                        next_ring[s].0,
                        scale_alpha(base_col, 0.52),
                        0.68,
                    );
                }
            }
        }
    }

    // Three vertical piston valve casings + top caps with metallic shading.
    for vx in [-0.74_f32, -0.51, -0.28] {
        let vr = 0.092_f32;
        let y_levels = [-0.46_f32, -0.16, 0.18, 0.48, 0.60];
        let v_segs = 12usize;
        let mut v_rings: Vec<Vec<[f32; 3]>> = Vec::with_capacity(y_levels.len());
        for (yi, &y) in y_levels.iter().enumerate() {
            let rad = if yi == y_levels.len() - 1 {
                vr * 0.65
            } else {
                vr
            };
            let mut ring = Vec::with_capacity(v_segs);
            for s in 0..v_segs {
                let ang = (s as f32 / v_segs as f32) * std::f32::consts::TAU;
                ring.push([vx + rad * ang.cos(), y, rad * ang.sin()]);
            }
            v_rings.push(ring);
        }
        let vcol = emerald_mid;
        for (yi, ring) in v_rings.iter().enumerate() {
            for s in 0..v_segs {
                let ns = (s + 1) % v_segs;
                push_edge(
                    &mut depth_edges,
                    ring[s],
                    ring[ns],
                    scale_alpha(vcol, 0.58),
                    0.72,
                );
                if yi + 1 < v_rings.len()
                    && let (Some((p0, z0)), Some((p1, z1)), Some((p2, z2)), Some((p3, z3))) = (
                        project_point(ring[s], spec, rect),
                        project_point(ring[ns], spec, rect),
                        project_point(v_rings[yi + 1][ns], spec, rect),
                        project_point(v_rings[yi + 1][s], spec, rect),
                    )
                {
                    let fill_col = lerp_color32(vcol, Color32::WHITE, 0.20);
                    depth_quads.push((
                        0.25 * (z0 + z1 + z2 + z3),
                        [p0, p1, p2, p3],
                        scale_alpha(fill_col, 0.14),
                        scale_alpha(fill_col, 0.20),
                    ));
                }
            }
        }
    }

    // Tuning slide U-loop underneath the leadpipe/valve cluster.
    let loop_pts = [
        [-0.90, -0.24, 0.12],
        [-1.50, -0.32, 0.14],
        [-1.72, -0.18, 0.14],
        [-1.72, 0.08, 0.12],
        [-1.50, 0.20, 0.12],
        [-0.78, 0.16, 0.09],
    ];
    for w in loop_pts.windows(2) {
        push_edge(&mut depth_edges, w[0], w[1], warm_gold, 1.05);
    }

    // Smooth standing-wave acoustic pressure ribbon inside bore.
    let wave_n = 56usize;
    let mut wave_a = Vec::with_capacity(wave_n);
    let mut wave_b = Vec::with_capacity(wave_n);
    for i in 0..wave_n {
        let t = i as f32 / (wave_n - 1) as f32;
        let x = -2.75 + t * 5.45;
        let amp = (horn_bore_radius(x) * 0.54).min(0.40);
        let phase = t * std::f32::consts::TAU * 3.5;
        wave_a.push([x, amp * phase.sin(), 0.0]);
        wave_b.push([x, -amp * phase.sin(), 0.0]);
    }
    for w in wave_a.windows(2) {
        let c = lerp_color32(
            color_along_x(0.5 * (w[0][0] + w[1][0])),
            Color32::WHITE,
            0.25,
        );
        push_edge(&mut depth_edges, w[0], w[1], c, 1.15);
    }
    for w in wave_b.windows(2) {
        let c = color_along_x(0.5 * (w[0][0] + w[1][0]));
        push_edge(&mut depth_edges, w[0], w[1], scale_alpha(c, 0.72), 0.90);
    }

    let mut emitted = 0usize;
    // Paint translucent shaded surface quads back-to-front first.
    depth_quads.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_z, pts, fill, outline) in depth_quads {
        painter.add(Shape::convex_polygon(
            pts.to_vec(),
            fill,
            Stroke::new(0.45, outline),
        ));
        emitted += 1;
    }

    // Overlay depth-attenuated specular meridian & ring highlights.
    depth_edges.sort_by(|a, b| b.0.total_cmp(&a.0));
    let min_z = depth_edges.last().map_or(1.5, |e| e.0);
    let max_z = depth_edges.first().map_or(4.5, |e| e.0);
    let z_span = (max_z - min_z).max(0.05);
    for (z, pa, pb, col, width) in depth_edges {
        let depth_norm = 1.0 - ((z - min_z) / z_span).clamp(0.0, 1.0);
        let alpha = 0.24 + 0.68 * depth_norm;
        if depth_norm > 0.56 {
            painter.line_segment(
                [pa, pb],
                Stroke::new(width + 2.2, scale_alpha(col, 0.14 * alpha)),
            );
            emitted += 1;
        }
        painter.line_segment([pa, pb], Stroke::new(width, scale_alpha(col, alpha)));
        emitted += 1;
    }
    emitted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::Rasterizer;
    use doofusdock_core::{
        VECTOR_CANVAS_SCHEMA_VERSION, VectorCanvasPrimitive, Viewport3dCameraSpec,
    };

    fn render_to_pixels(w: usize, h: usize, paint: impl FnOnce(&egui::Painter, Rect)) -> Vec<u32> {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
        let mut paint_opt = Some(paint);
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| {
                if let Some(f) = paint_opt.take() {
                    f(ui.painter(), rect);
                }
            },
        );
        let mut raster = Rasterizer::default();
        raster.update(&out.textures_delta).unwrap();
        let jobs = ctx.tessellate(std::mem::take(&mut out.shapes), 1.0);
        let mut pixels = vec![0u32; w * h];
        raster.paint(&jobs, 1.0, [w, h], &mut pixels).unwrap();
        raster.free(&out.textures_delta);
        out.textures_delta.clear();
        pixels
    }

    #[test]
    fn paints_vector_canvas_grid_bezier_and_phosphor_trace_to_cpu_rasterizer() {
        let spec = VectorCanvasSpec {
            schema_version: VECTOR_CANVAS_SCHEMA_VERSION,
            id: "test-scope".into(),
            background_color: Some("#101216".into()),
            effect_action_id: None,
            primitives: vec![
                VectorCanvasPrimitive::DashedGrid {
                    cols: 4,
                    rows: 4,
                    stroke: VectorStrokeStyle {
                        color: "#3A4252".into(),
                        width_px: 1.0,
                        dash_pattern_px: vec![4.0, 3.0],
                        ..Default::default()
                    },
                },
                VectorCanvasPrimitive::CubicCurve {
                    p0: [0.05, 0.85],
                    c1: [0.35, 0.1],
                    c2: [0.65, 0.9],
                    p3: [0.95, 0.2],
                    subdivisions: 24,
                    stroke: VectorStrokeStyle {
                        color: "#F59E28".into(),
                        width_px: 2.0,
                        glow_radius_px: 3.0,
                        glow_opacity: 0.6,
                        ..Default::default()
                    },
                },
                VectorCanvasPrimitive::PhosphorTrace {
                    samples_norm: vec![[0.05, 0.5], [0.5, 0.3], [0.95, 0.5]],
                    core_color: "#FFE7B8".into(),
                    halo_color: "#F59E28".into(),
                    core_width_px: 1.5,
                    halo_width_px: 5.0,
                    persistence_alpha: 0.85,
                },
            ],
        };

        let pixels = render_to_pixels(128, 64, |painter, rect| {
            let emitted = paint_vector_canvas(painter, rect, &spec).unwrap();
            assert!(emitted >= 6);
        });
        let bg_pixel = pixels[0];
        let lit_pixels = pixels.iter().filter(|&&p| p != bg_pixel).count();
        assert!(
            lit_pixels > 150,
            "expected drawn trace pixels, got {lit_pixels}"
        );
    }

    #[test]
    fn paints_viewport_3d_projection_and_changes_pixels_on_turntable_rotation() {
        let mut spec = Viewport3dSpec {
            schema_version: VECTOR_CANVAS_SCHEMA_VERSION,
            id: "vp3d-test".into(),
            camera: Viewport3dCameraSpec::default(),
            preset: Viewport3dScenePreset::BrassResonator,
            background_hex: "#101216".into(),
            accent_hex: "#F59E28".into(),
            effect_action_id: None,
            turntable_angle_deg: 0.0,
        };
        let p0 = render_to_pixels(96, 64, |painter, rect| {
            assert!(paint_viewport_3d_frame(painter, rect, &spec).unwrap() > 10);
        });
        spec.turntable_angle_deg = 37.5;
        let p1 = render_to_pixels(96, 64, |painter, rect| {
            assert!(paint_viewport_3d_frame(painter, rect, &spec).unwrap() > 10);
        });
        assert_ne!(p0, p1, "turntable rotation must change projected 3D frame");
    }
}
