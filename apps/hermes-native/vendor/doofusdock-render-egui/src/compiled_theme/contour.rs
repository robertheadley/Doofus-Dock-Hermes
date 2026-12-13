//! Contour path flattening, coverage sampling, anchoring, and color/gradient utilities.

use super::ComponentCompositionContext;
use doofusdock_core::{
    AnchorEdge, BlendMode, ContourCoordSpace, ContourPathCommand, ContourSpec,
    CornerOrnamentPolicy, FixedAnchorSpec, LayerTransformSpec, SdfLibrary,
};
use doofusdock_presentation::{Affine2, FlattenedPath2D, Path2D, PathCommand2D};
use egui::{Color32, Rect, pos2};
use std::collections::BTreeMap;

pub(super) fn corner_ornament_allowed(
    edge: AnchorEdge,
    rect: Rect,
    comp_ctx: &ComponentCompositionContext,
    policy: CornerOrnamentPolicy,
) -> bool {
    match policy {
        CornerOrnamentPolicy::AllCorners => true,
        CornerOrnamentPolicy::None => false,
        CornerOrnamentPolicy::PrimaryFrameOnly => {
            !comp_ctx.parent_owns_frame && rect.width() >= 88.0 && rect.height() >= 56.0
        }
        CornerOrnamentPolicy::ExteriorCornersOnly => {
            if comp_ctx.parent_owns_frame || rect.width() < 88.0 || rect.height() < 56.0 {
                return false;
            }
            match edge {
                AnchorEdge::TopLeft => comp_ctx.exposed_corners.top_left,
                AnchorEdge::TopRight => comp_ctx.exposed_corners.top_right,
                AnchorEdge::BottomRight => comp_ctx.exposed_corners.bottom_right,
                AnchorEdge::BottomLeft => comp_ctx.exposed_corners.bottom_left,
                AnchorEdge::Center => true,
            }
        }
    }
}

pub(crate) fn build_contour_path(
    contour: &ContourSpec,
    rect: Rect,
    transform: Option<&LayerTransformSpec>,
) -> Result<FlattenedPath2D, String> {
    let w = f64::from(rect.width());
    let h = f64::from(rect.height());
    let x0 = f64::from(rect.min.x);
    let y0 = f64::from(rect.min.y);

    let mut commands = Vec::new();
    match contour {
        ContourSpec::Rect { corner_radii_px } => {
            let max_r = (w.min(h) * 0.5).max(0.0);
            let r = corner_radii_px.map(|v| f64::from(v).clamp(0.0, max_r));
            if r.iter().all(|&v| v <= 0.05) {
                commands.extend([
                    PathCommand2D::MoveTo { point: [x0, y0] },
                    PathCommand2D::LineTo {
                        point: [x0 + w, y0],
                    },
                    PathCommand2D::LineTo {
                        point: [x0 + w, y0 + h],
                    },
                    PathCommand2D::LineTo {
                        point: [x0, y0 + h],
                    },
                    PathCommand2D::Close,
                ]);
            } else {
                let k = 0.5522847498_f64;
                let [rtl, rtr, rbr, rbl] = r;
                commands.push(PathCommand2D::MoveTo {
                    point: [x0 + rtl, y0],
                });
                commands.push(PathCommand2D::LineTo {
                    point: [x0 + w - rtr, y0],
                });
                if rtr > 0.0 {
                    commands.push(PathCommand2D::CubicTo {
                        control1: [x0 + w - rtr * (1.0 - k), y0],
                        control2: [x0 + w, y0 + rtr * (1.0 - k)],
                        point: [x0 + w, y0 + rtr],
                    });
                }
                commands.push(PathCommand2D::LineTo {
                    point: [x0 + w, y0 + h - rbr],
                });
                if rbr > 0.0 {
                    commands.push(PathCommand2D::CubicTo {
                        control1: [x0 + w, y0 + h - rbr * (1.0 - k)],
                        control2: [x0 + w - rbr * (1.0 - k), y0 + h],
                        point: [x0 + w - rbr, y0 + h],
                    });
                }
                commands.push(PathCommand2D::LineTo {
                    point: [x0 + rbl, y0 + h],
                });
                if rbl > 0.0 {
                    commands.push(PathCommand2D::CubicTo {
                        control1: [x0 + rbl * (1.0 - k), y0 + h],
                        control2: [x0, y0 + h - rbl * (1.0 - k)],
                        point: [x0, y0 + h - rbl],
                    });
                }
                commands.push(PathCommand2D::LineTo {
                    point: [x0, y0 + rtl],
                });
                if rtl > 0.0 {
                    commands.push(PathCommand2D::CubicTo {
                        control1: [x0, y0 + rtl * (1.0 - k)],
                        control2: [x0 + rtl * (1.0 - k), y0],
                        point: [x0 + rtl, y0],
                    });
                }
                commands.push(PathCommand2D::Close);
            }
        }
        ContourSpec::ChamferedRect { chamfers_px } => {
            let max_c = (w.min(h) * 0.48).max(0.0);
            let c = chamfers_px.map(|v| f64::from(v).clamp(0.0, max_c));
            let pts = [
                [x0 + c[0], y0],
                [x0 + w - c[1], y0],
                [x0 + w, y0 + c[1]],
                [x0 + w, y0 + h - c[2]],
                [x0 + w - c[2], y0 + h],
                [x0 + c[3], y0 + h],
                [x0, y0 + h - c[3]],
                [x0, y0 + c[0]],
            ];
            let mut dedup: Vec<[f64; 2]> = Vec::with_capacity(8);
            for pt in pts {
                if dedup.last().is_none_or(|prev| {
                    (prev[0] - pt[0]).abs() > 1e-4 || (prev[1] - pt[1]).abs() > 1e-4
                }) {
                    dedup.push(pt);
                }
            }
            if let Some(first) = dedup.first().copied() {
                if dedup.last().is_some_and(|last| {
                    (last[0] - first[0]).abs() <= 1e-4 && (last[1] - first[1]).abs() <= 1e-4
                }) {
                    dedup.pop();
                }
                commands.push(PathCommand2D::MoveTo { point: first });
                for pt in dedup.into_iter().skip(1) {
                    commands.push(PathCommand2D::LineTo { point: pt });
                }
                commands.push(PathCommand2D::Close);
            }
        }
        ContourSpec::Polygon { space, points } => {
            let map_pt = |p: [f32; 2]| match space {
                ContourCoordSpace::Normalized => {
                    [x0 + f64::from(p[0]) * w, y0 + f64::from(p[1]) * h]
                }
                ContourCoordSpace::LocalPx => [x0 + f64::from(p[0]), y0 + f64::from(p[1])],
            };
            commands.push(PathCommand2D::MoveTo {
                point: map_pt(points[0]),
            });
            for pt in points.iter().skip(1) {
                commands.push(PathCommand2D::LineTo { point: map_pt(*pt) });
            }
            commands.push(PathCommand2D::Close);
        }
        ContourSpec::Ellipse => {
            let cx = x0 + w * 0.5;
            let cy = y0 + h * 0.5;
            let rx = w * 0.5;
            let ry = h * 0.5;
            let steps = 36usize;
            for i in 0..steps {
                let theta = std::f64::consts::TAU * (i as f64) / (steps as f64);
                let pt = [cx + rx * theta.cos(), cy + ry * theta.sin()];
                if i == 0 {
                    commands.push(PathCommand2D::MoveTo { point: pt });
                } else {
                    commands.push(PathCommand2D::LineTo { point: pt });
                }
            }
            commands.push(PathCommand2D::Close);
        }
        ContourSpec::VectorPath {
            space,
            commands: raw_cmds,
        } => {
            let map_pt = |p: [f32; 2]| match space {
                ContourCoordSpace::Normalized => {
                    [x0 + f64::from(p[0]) * w, y0 + f64::from(p[1]) * h]
                }
                ContourCoordSpace::LocalPx => [x0 + f64::from(p[0]), y0 + f64::from(p[1])],
            };
            for cmd in raw_cmds {
                commands.push(match *cmd {
                    ContourPathCommand::MoveTo { point } => PathCommand2D::MoveTo {
                        point: map_pt(point),
                    },
                    ContourPathCommand::LineTo { point } => PathCommand2D::LineTo {
                        point: map_pt(point),
                    },
                    ContourPathCommand::QuadTo { control, point } => PathCommand2D::QuadraticTo {
                        control: map_pt(control),
                        point: map_pt(point),
                    },
                    ContourPathCommand::CubicTo {
                        control1,
                        control2,
                        point,
                    } => PathCommand2D::CubicTo {
                        control1: map_pt(control1),
                        control2: map_pt(control2),
                        point: map_pt(point),
                    },
                    ContourPathCommand::Close => PathCommand2D::Close,
                });
            }
        }
        ContourSpec::Sdf { tree } => {
            let lib = SdfLibrary::new();
            let cx = x0 + w * 0.5;
            let cy = y0 + h * 0.5;
            let hw = (w * 0.5) as f32;
            let hh = (h * 0.5) as f32;
            let max_r = hw.hypot(hh).max(1.0);
            let steps = 48usize;
            for i in 0..steps {
                let theta = std::f32::consts::TAU * (i as f32) / (steps as f32);
                let dir = [theta.cos(), theta.sin()];
                let mut lo = 0.0_f32;
                let mut hi = max_r * 1.1;
                // Binary-march outward/inward to zero-crossing along radial ray
                if tree.eval_at([0.0, 0.0], &lib) > 0.0 {
                    // Find an interior sample if origin is outside
                    for step in 1..=16 {
                        let r = max_r * (step as f32 / 16.0);
                        if tree.eval_at([dir[0] * r, dir[1] * r], &lib) <= 0.0 {
                            lo = r;
                            break;
                        }
                    }
                }
                for _ in 0..14 {
                    let mid = 0.5 * (lo + hi);
                    if tree.eval_at([dir[0] * mid, dir[1] * mid], &lib) <= 0.0 {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let r = lo.clamp(0.5, max_r);
                let pt = [cx + f64::from(dir[0] * r), cy + f64::from(dir[1] * r)];
                if i == 0 {
                    commands.push(PathCommand2D::MoveTo { point: pt });
                } else {
                    commands.push(PathCommand2D::LineTo { point: pt });
                }
            }
            commands.push(PathCommand2D::Close);
        }
    }

    let mut path = Path2D { commands }
        .flatten(0.5, 4096)
        .map_err(|e| format!("Failed flattening layer contour: {e}"))?;

    if let Some(tr) = transform {
        let px = x0 + w * f64::from(tr.pivot[0]);
        let py = y0 + h * f64::from(tr.pivot[1]);
        let sx = f64::from(tr.scale[0]);
        let sy = f64::from(tr.scale[1]);
        let rad = f64::from(tr.rotate_deg).to_radians();
        let (sin_r, cos_r) = rad.sin_cos();
        let m11 = cos_r * sx;
        let m12 = -sin_r * sy;
        let m21 = sin_r * sx;
        let m22 = cos_r * sy;
        let tx = px + f64::from(tr.translate_px[0]) - (m11 * px + m12 * py);
        let ty = py + f64::from(tr.translate_px[1]) - (m21 * px + m22 * py);
        let affine = Affine2::new(m11, m12, m21, m22, tx, ty)
            .map_err(|e| format!("Invalid layer transform: {e}"))?;
        path = path
            .transformed(affine)
            .map_err(|e| format!("Failed transforming contour: {e}"))?;
    }

    Ok(path)
}

pub(super) fn resolve_layer_base_rect(
    rect: Rect,
    fixed_anchor: Option<&FixedAnchorSpec>,
    anchor_rect: Option<[f32; 4]>,
) -> Rect {
    if let Some(fixed) = fixed_anchor {
        let w = fixed.size_px[0].max(1.0);
        let h = fixed.size_px[1].max(1.0);
        let min = match fixed.edge {
            AnchorEdge::TopLeft => pos2(
                rect.min.x + fixed.offset_px[0],
                rect.min.y + fixed.offset_px[1],
            ),
            AnchorEdge::TopRight => pos2(
                rect.max.x - fixed.offset_px[0] - w,
                rect.min.y + fixed.offset_px[1],
            ),
            AnchorEdge::BottomRight => pos2(
                rect.max.x - fixed.offset_px[0] - w,
                rect.max.y - fixed.offset_px[1] - h,
            ),
            AnchorEdge::BottomLeft => pos2(
                rect.min.x + fixed.offset_px[0],
                rect.max.y - fixed.offset_px[1] - h,
            ),
            AnchorEdge::Center => pos2(
                rect.center().x - w * 0.5 + fixed.offset_px[0],
                rect.center().y - h * 0.5 + fixed.offset_px[1],
            ),
        };
        return Rect::from_min_size(min, egui::vec2(w, h));
    }
    if let Some([ax, ay, aw, ah]) = anchor_rect {
        return Rect::from_min_size(
            pos2(
                rect.min.x + rect.width() * ax,
                rect.min.y + rect.height() * ay,
            ),
            egui::vec2(rect.width() * aw, rect.height() * ah),
        );
    }
    rect
}

pub(super) fn sample_contour_coverage(
    path: &FlattenedPath2D,
    rect: Rect,
    scale_x: f64,
    scale_y: f64,
    px: u32,
    py: u32,
) -> f32 {
    let mut hits = 0u8;
    for sy in [0.25_f64, 0.75] {
        let wy = f64::from(rect.min.y) + (f64::from(py) + sy) / scale_y;
        for sx in [0.25_f64, 0.75] {
            let wx = f64::from(rect.min.x) + (f64::from(px) + sx) / scale_x;
            if path.contains([wx, wy]).unwrap_or(false) {
                hits += 1;
            }
        }
    }
    f32::from(hits) * 0.25
}

pub(crate) fn min_edge_distance(path: &FlattenedPath2D, pt: [f64; 2]) -> f64 {
    let mut best_sq = f64::INFINITY;
    for contour in path.contours() {
        let n = contour.len();
        for i in 0..n {
            let a = contour[i];
            let b = contour[(i + 1) % n];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let len_sq = dx * dx + dy * dy;
            let t = if len_sq <= 1e-12 {
                0.0
            } else {
                (((pt[0] - a[0]) * dx + (pt[1] - a[1]) * dy) / len_sq).clamp(0.0, 1.0)
            };
            let px = a[0] + t * dx;
            let py = a[1] + t * dy;
            let d_sq = (pt[0] - px).powi(2) + (pt[1] - py).powi(2);
            if d_sq < best_sq {
                best_sq = d_sq;
            }
        }
    }
    best_sq.sqrt()
}

pub(super) fn apply_blend_mode(color: Color32, mode: BlendMode) -> Color32 {
    let [r, g, b, a] = color.to_array();
    match mode {
        BlendMode::Normal | BlendMode::Multiply => color,
        BlendMode::Additive => {
            // In premultiplied blending (`src + dst * (1 - src.a)`), alpha=0 with scaled RGB
            // yields pure additive luminosity across both GPU shaders and CPU Rasterizer.
            Color32::from_rgba_premultiplied(r, g, b, 0)
        }
        BlendMode::Screen => Color32::from_rgba_premultiplied(r, g, b, a / 3),
    }
}

pub(super) fn map_nine_slice_coord(
    dst: u32,
    dst_len: u32,
    src_len: u32,
    start: u32,
    end: u32,
) -> u32 {
    if src_len == 0 || dst_len == 0 {
        return 0;
    }
    let s = start.min(src_len.saturating_sub(1));
    let e = end.min(src_len.saturating_sub(s + 1));
    if dst < s && dst_len > s + e {
        return dst;
    }
    if dst >= dst_len.saturating_sub(e) && dst_len > s + e {
        let from_end = dst_len - 1 - dst;
        return src_len.saturating_sub(1 + from_end);
    }
    let dst_mid = dst_len.saturating_sub(s + e).max(1);
    let src_mid = src_len.saturating_sub(s + e).max(1);
    let rel = dst.saturating_sub(s);
    s + ((u64::from(rel) * u64::from(src_mid)) / u64::from(dst_mid)).min(u64::from(src_mid - 1))
        as u32
}

pub(super) fn build_svg_stylesheet(overrides: &BTreeMap<String, String>) -> Option<String> {
    if overrides.is_empty() {
        return None;
    }
    let mut rules = Vec::new();
    for (k, v) in overrides {
        if k.starts_with('.') || k.starts_with('#') || k.contains('{') {
            rules.push(format!("{k} {{ {v} }}"));
        } else {
            rules.push(format!(".glyph-stroke {{ {k}: {v} !important; }}"));
        }
    }
    Some(rules.join("\n"))
}

pub(super) fn parse_stops(stops: &[(f32, String)]) -> Vec<(f32, Color32)> {
    let mut out: Vec<(f32, Color32)> = stops
        .iter()
        .filter_map(|(pos, hex)| parse_hex_color(hex, 1.0).map(|c| (pos.clamp(0.0, 1.0), c)))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

pub(super) fn sample_gradient_stops(stops: &[(f32, Color32)], t: f32) -> Color32 {
    let Some(first) = stops.first() else {
        return Color32::TRANSPARENT;
    };
    if t <= first.0 || stops.len() == 1 {
        return first.1;
    }
    for pair in stops.windows(2) {
        let (p0, c0) = pair[0];
        let (p1, c1) = pair[1];
        if t <= p1 {
            let local = if (p1 - p0).abs() < 1e-5 {
                0.0
            } else {
                (t - p0) / (p1 - p0)
            };
            return lerp_color(c0, c1, local);
        }
    }
    stops.last().map_or(Color32::TRANSPARENT, |s| s.1)
}

pub(crate) fn parse_hex_color(value: &str, opacity: f32) -> Option<Color32> {
    if !value.is_ascii() || !matches!(value.len(), 7 | 9) || !value.starts_with('#') {
        return None;
    }
    let ch = |start| u8::from_str_radix(&value[start..start + 2], 16).ok();
    let c = Color32::from_rgba_unmultiplied(
        ch(1)?,
        ch(3)?,
        ch(5)?,
        if value.len() == 9 { ch(7)? } else { 255 },
    );
    Some(if opacity < 1.0 {
        c.gamma_multiply(opacity.clamp(0.0, 1.0))
    } else {
        c
    })
}

pub(super) fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    let lerp = |x: u8, y: u8| {
        (f32::from(x) + (f32::from(y) - f32::from(x)) * t.clamp(0.0, 1.0))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(lerp(ar, br), lerp(ag, bg), lerp(ab, bb), lerp(aa, ba))
}
