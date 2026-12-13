//! Multi-pass Photoshop-Actions effect pipeline evaluator (`EffectActionSpec`).
//!
//! Evaluates ordered `EffectStep` chains into padding-aware RGBA surfaces using
//! analytic/path Signed Distance Fields, perceptual OKLab/OKLCH gradients, all 17
//! W3C/Photoshop blend modes, directional SDF bevel lighting, Dual-Kawase bloom,
//! and backdrop blur/tint compositing.

use crate::compiled_theme::contour::{build_contour_path, min_edge_distance, parse_hex_color};
use doofusdock_core::{
    ColorInterpolationSpace, ContourSpec, EffectActionSpec, EffectBlendMode, EffectParamKind,
    EffectStep, MaskKind,
};
use egui::{Color32, Rect};
use std::collections::BTreeMap;

pub const MAX_EFFECT_SURFACE_DIM: u32 = 1024;

/// Captured diagnostic metrics and optional pixel snapshot after one `EffectStep`.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectStageCapture {
    pub step_index: usize,
    pub op_name: String,
    pub elapsed_us: u64,
    pub non_transparent_pixels: usize,
    pub mean_luma: f32,
    pub pixels: Option<Vec<Color32>>,
}

/// Ordered per-step execution trace from `evaluate_effect_action_with_trace` (`VR-02`).
#[derive(Clone, Debug, PartialEq)]
pub struct EffectStageTrace {
    pub action_id: String,
    pub width: u32,
    pub height: u32,
    pub padding_px: u32,
    pub stages: Vec<EffectStageCapture>,
}

/// Output of evaluating an `EffectActionSpec` over a target contour rectangle.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectEvaluationOutput {
    pub width: u32,
    pub height: u32,
    pub padding_px: u32,
    pub pixels: Vec<Color32>,
    pub steps_executed: usize,
    pub backdrop_used: bool,
}

fn effect_step_op_name(step: &EffectStep) -> &'static str {
    match step {
        EffectStep::FillLinearGradient { .. } => "fill_linear_gradient",
        EffectStep::FillRadialGradient { .. } => "fill_radial_gradient",
        EffectStep::FillConicGradient { .. } => "fill_conic_gradient",
        EffectStep::ProceduralNoise { .. } => "procedural_noise",
        EffectStep::BevelEmboss { .. } => "bevel_emboss",
        EffectStep::InnerGlow { .. } => "inner_glow",
        EffectStep::OuterGlow { .. } => "outer_glow",
        EffectStep::DropShadow { .. } => "drop_shadow",
        EffectStep::DualKawaseBloom { .. } => "dual_kawase_bloom",
        EffectStep::ContourStroke { .. } => "contour_stroke",
        EffectStep::ColorGrade { .. } => "color_grade",
        EffectStep::BackdropBlur { .. } => "backdrop_blur",
        EffectStep::OpticalRefraction { .. } => "optical_refraction",
        EffectStep::MaskLayer { .. } => "mask_layer",
    }
}

fn canvas_to_color32(canvas: &[[f32; 4]]) -> Vec<Color32> {
    canvas
        .iter()
        .map(|[r, g, b, a]| {
            let a_u8 = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
            let r_u8 = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
            let g_u8 = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
            let b_u8 = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
            Color32::from_rgba_premultiplied(r_u8, g_u8, b_u8, a_u8)
        })
        .collect()
}

/// Evaluate an `EffectActionSpec` deterministically into a padding-aware `Color32` buffer.
pub fn evaluate_effect_action(
    action: &EffectActionSpec,
    contour: &ContourSpec,
    rect: Rect,
    params: &BTreeMap<String, f32>,
    backdrop: Option<(&[Color32], u32, u32)>,
) -> Result<EffectEvaluationOutput, String> {
    evaluate_effect_action_inner(action, contour, rect, params, backdrop, None)
}

/// Evaluate an `EffectActionSpec` while capturing ordered intermediate step metrics
/// and optional intermediate pixel buffers without altering the final image (`VR-02`).
pub fn evaluate_effect_action_with_trace(
    action: &EffectActionSpec,
    contour: &ContourSpec,
    rect: Rect,
    params: &BTreeMap<String, f32>,
    backdrop: Option<(&[Color32], u32, u32)>,
    capture_images: bool,
) -> Result<(EffectEvaluationOutput, EffectStageTrace), String> {
    let mut trace = EffectStageTrace {
        action_id: action.id.clone(),
        width: 0,
        height: 0,
        padding_px: 0,
        stages: Vec::with_capacity(action.steps.len()),
    };
    let output = evaluate_effect_action_inner(
        action,
        contour,
        rect,
        params,
        backdrop,
        Some((&mut trace, capture_images)),
    )?;
    Ok((output, trace))
}

fn evaluate_effect_action_inner(
    action: &EffectActionSpec,
    contour: &ContourSpec,
    rect: Rect,
    params: &BTreeMap<String, f32>,
    backdrop: Option<(&[Color32], u32, u32)>,
    mut trace: Option<(&mut EffectStageTrace, bool)>,
) -> Result<EffectEvaluationOutput, String> {
    action.validate()?;
    if !rect.is_positive() {
        return Err("Effect action target rect must have positive width and height.".into());
    }

    let base_w = (rect.width().ceil() as u32).clamp(1, MAX_EFFECT_SURFACE_DIM);
    let base_h = (rect.height().ceil() as u32).clamp(1, MAX_EFFECT_SURFACE_DIM);
    let requested_pad = action.outer_padding_px().ceil().max(0.0) as u32;
    let max_pad_x = MAX_EFFECT_SURFACE_DIM.saturating_sub(base_w) / 2;
    let max_pad_y = MAX_EFFECT_SURFACE_DIM.saturating_sub(base_h) / 2;
    let padding_px = requested_pad.min(max_pad_x).min(max_pad_y);

    let width = base_w + padding_px * 2;
    let height = base_h + padding_px * 2;
    if let Some((ref mut tr, _)) = trace {
        tr.width = width;
        tr.height = height;
        tr.padding_px = padding_px;
    }
    let scale_x = base_w as f32 / rect.width().max(1.0);
    let scale_y = base_h as f32 / rect.height().max(1.0);

    let sdf = compute_sdf_grid(contour, rect, padding_px, width, height, scale_x, scale_y)?;

    // Working buffer stores premultiplied linear-ish sRGB `[r, g, b, a]` in 0..=1+
    // (additive outer luminosity may increase `rgb` while leaving `a` unaffected).
    let mut canvas = vec![[0.0_f32; 4]; (width * height) as usize];
    let mut backdrop_used = false;
    let mut steps_executed = 0usize;

    let param_scale = |name: &str, default_fallback: f32| -> f32 {
        let override_val = params.get(name).copied();
        let declared_default = action.params.iter().find_map(|p| {
            if p.name == name {
                match p.kind {
                    EffectParamKind::Float { default, .. } => Some(default),
                    _ => None,
                }
            } else {
                None
            }
        });
        match (override_val, declared_default) {
            (Some(v), Some(def)) if def > 1e-4 => (v / def).clamp(0.0, 8.0),
            (Some(v), _) => v.clamp(0.0, 8.0),
            (None, _) => default_fallback,
        }
    };

    let glow_scale = param_scale("glow_intensity", 1.0);
    let opacity_scale = params
        .get("opacity_scale")
        .copied()
        .unwrap_or(1.0)
        .clamp(0.0, 2.0);
    let light_angle_override = params
        .get("light_angle_deg")
        .copied()
        .filter(|v| v.is_finite());
    let blur_override = params
        .get("blur_radius_px")
        .copied()
        .filter(|v| v.is_finite() && *v >= 0.0);
    let exposure_override = params.get("exposure").copied().filter(|v| v.is_finite());

    for (step_idx, step) in action.steps.iter().enumerate() {
        let step_start = trace.is_some().then(std::time::Instant::now);
        match step {
            EffectStep::FillLinearGradient {
                angle_deg,
                stops,
                color_space,
                opacity,
                blend_mode,
            } => {
                apply_linear_gradient(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    padding_px,
                    base_w,
                    base_h,
                    *angle_deg,
                    stops,
                    *color_space,
                    (*opacity * opacity_scale).clamp(0.0, 1.0),
                    *blend_mode,
                );
            }
            EffectStep::FillRadialGradient {
                center,
                radius,
                stops,
                color_space,
                opacity,
                blend_mode,
            } => {
                apply_radial_gradient(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    padding_px,
                    base_w,
                    base_h,
                    *center,
                    *radius,
                    stops,
                    *color_space,
                    (*opacity * opacity_scale).clamp(0.0, 1.0),
                    *blend_mode,
                );
            }
            EffectStep::FillConicGradient {
                center,
                start_angle_deg,
                stops,
                color_space,
                opacity,
                blend_mode,
            } => {
                apply_conic_gradient(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    padding_px,
                    base_w,
                    base_h,
                    *center,
                    *start_angle_deg,
                    stops,
                    *color_space,
                    (*opacity * opacity_scale).clamp(0.0, 1.0),
                    *blend_mode,
                );
            }
            EffectStep::ProceduralNoise {
                pattern,
                primary_color,
                secondary_color,
                angle_deg,
                scale_px,
                intensity,
                blend_mode,
            } => {
                apply_procedural_noise(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    pattern,
                    primary_color,
                    secondary_color,
                    *angle_deg,
                    *scale_px,
                    (*intensity * opacity_scale).clamp(0.0, 1.0),
                    *blend_mode,
                );
            }
            EffectStep::BevelEmboss {
                light_angle_deg,
                depth_px,
                softness_px,
                highlight_color,
                shadow_color,
                highlight_opacity,
                shadow_opacity,
                inset,
            } => {
                apply_bevel_emboss(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    light_angle_override.unwrap_or(*light_angle_deg),
                    *depth_px,
                    *softness_px,
                    highlight_color,
                    shadow_color,
                    (*highlight_opacity * opacity_scale).clamp(0.0, 1.0),
                    (*shadow_opacity * opacity_scale).clamp(0.0, 1.0),
                    *inset,
                );
            }
            EffectStep::InnerGlow {
                color,
                radius_px,
                choke,
                opacity,
                blend_mode,
            } => {
                apply_inner_glow(
                    &mut canvas,
                    &sdf,
                    color,
                    *radius_px,
                    *choke,
                    (*opacity * opacity_scale).clamp(0.0, 1.0),
                    *blend_mode,
                );
            }
            EffectStep::OuterGlow {
                color,
                radius_px,
                spread_px,
                intensity,
                opacity,
                blend_mode,
            } => {
                apply_outer_glow(
                    &mut canvas,
                    &sdf,
                    color,
                    *radius_px,
                    *spread_px,
                    (*intensity * glow_scale).clamp(0.0, 8.0),
                    (*opacity * opacity_scale).clamp(0.0, 1.0),
                    *blend_mode,
                );
            }
            EffectStep::DropShadow {
                offset_px,
                blur_px,
                spread_px,
                color,
                opacity,
                inset,
            } => {
                apply_drop_shadow(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    *offset_px,
                    *blur_px,
                    *spread_px,
                    color,
                    (*opacity * opacity_scale).clamp(0.0, 1.0),
                    *inset,
                );
            }
            EffectStep::DualKawaseBloom {
                threshold,
                radius_px,
                passes,
                intensity,
                tint,
                blend_mode,
            } => {
                apply_dual_kawase_bloom(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    *threshold,
                    *radius_px,
                    *passes,
                    (*intensity * glow_scale).clamp(0.0, 8.0),
                    tint.as_deref(),
                    *blend_mode,
                );
            }
            EffectStep::ContourStroke {
                color,
                width_px,
                gradient_stops,
                gradient_angle_deg,
                inset_px,
                opacity,
                blend_mode,
            } => {
                apply_contour_stroke(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    padding_px,
                    base_w,
                    base_h,
                    color,
                    *width_px,
                    gradient_stops,
                    *gradient_angle_deg,
                    *inset_px,
                    (*opacity * opacity_scale).clamp(0.0, 1.0),
                    *blend_mode,
                );
            }
            EffectStep::ColorGrade {
                exposure,
                contrast,
                saturation,
                vignette,
            } => {
                apply_color_grade(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    exposure_override.unwrap_or(*exposure),
                    *contrast,
                    *saturation,
                    *vignette,
                );
            }
            EffectStep::BackdropBlur {
                radius_px,
                saturation,
                brightness,
                tint,
                tint_opacity,
            } => {
                let used = apply_backdrop_blur(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    backdrop,
                    blur_override.unwrap_or(*radius_px),
                    *saturation,
                    *brightness,
                    tint.as_deref(),
                    (*tint_opacity * opacity_scale).clamp(0.0, 1.0),
                );
                if used {
                    backdrop_used = true;
                }
            }
            EffectStep::OpticalRefraction {
                ior,
                distortion_px,
                dispersion,
                fresnel_strength,
                tint,
                tint_opacity,
                blur_radius_px,
            } => {
                let used = apply_optical_refraction(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    backdrop,
                    *ior,
                    *distortion_px,
                    *dispersion,
                    *fresnel_strength,
                    tint.as_deref(),
                    (*tint_opacity * opacity_scale).clamp(0.0, 1.0),
                    blur_override.unwrap_or(*blur_radius_px),
                );
                if used {
                    backdrop_used = true;
                }
            }
            EffectStep::MaskLayer {
                kind,
                invert,
                feather_px,
            } => {
                apply_mask_layer(
                    &mut canvas,
                    &sdf,
                    width,
                    height,
                    *kind,
                    *invert,
                    *feather_px,
                );
            }
        }
        steps_executed += 1;
        if let Some((ref mut tr, capture_images)) = trace {
            let elapsed_us = step_start
                .map(|t| t.elapsed().as_micros().min(u128::from(u64::MAX)) as u64)
                .unwrap_or(0);
            let mut non_transparent_pixels = 0usize;
            let mut luma_sum = 0.0_f64;
            for &[r, g, b, a] in &canvas {
                if a > 1e-4 || r > 1e-4 || g > 1e-4 || b > 1e-4 {
                    non_transparent_pixels += 1;
                    luma_sum += f64::from(0.2126 * r + 0.7152 * g + 0.0722 * b);
                }
            }
            let mean_luma = if non_transparent_pixels > 0 {
                (luma_sum / non_transparent_pixels as f64) as f32
            } else {
                0.0
            };
            tr.stages.push(EffectStageCapture {
                step_index: step_idx,
                op_name: effect_step_op_name(step).to_owned(),
                elapsed_us,
                non_transparent_pixels,
                mean_luma,
                pixels: capture_images.then(|| canvas_to_color32(&canvas)),
            });
        }
    }

    let pixels = canvas_to_color32(&canvas);

    Ok(EffectEvaluationOutput {
        width,
        height,
        padding_px,
        pixels,
        steps_executed,
        backdrop_used,
    })
}

#[allow(clippy::too_many_arguments)]
fn compute_sdf_grid(
    contour: &ContourSpec,
    rect: Rect,
    padding_px: u32,
    width: u32,
    height: u32,
    scale_x: f32,
    scale_y: f32,
) -> Result<Vec<f32>, String> {
    let mut sdf = Vec::with_capacity((width * height) as usize);
    let pad = padding_px as f32;

    match contour {
        ContourSpec::Rect { corner_radii_px } => {
            let bw = rect.width().max(1.0);
            let bh = rect.height().max(1.0);
            let max_r = (bw.min(bh) * 0.5).max(0.0);
            let r = corner_radii_px.map(|v| v.clamp(0.0, max_r));
            let hx = bw * 0.5;
            let hy = bh * 0.5;
            for y in 0..height {
                let ly = ((y as f32 + 0.5 - pad) / scale_y) - hy;
                for x in 0..width {
                    let lx = ((x as f32 + 0.5 - pad) / scale_x) - hx;
                    let rad = match (lx >= 0.0, ly >= 0.0) {
                        (false, false) => r[0], // TL
                        (true, false) => r[1],  // TR
                        (true, true) => r[2],   // BR
                        (false, true) => r[3],  // BL
                    };
                    let qx = lx.abs() - hx + rad;
                    let qy = ly.abs() - hy + rad;
                    let d = qx.max(qy).min(0.0)
                        + (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt()
                        - rad;
                    sdf.push(d);
                }
            }
        }
        ContourSpec::Ellipse => {
            let rx = (rect.width() * 0.5).max(0.5);
            let ry = (rect.height() * 0.5).max(0.5);
            for y in 0..height {
                let ly = ((y as f32 + 0.5 - pad) / scale_y) - ry;
                for x in 0..width {
                    let lx = ((x as f32 + 0.5 - pad) / scale_x) - rx;
                    if lx.abs() < 1e-4 && ly.abs() < 1e-4 {
                        sdf.push(-rx.min(ry));
                    } else {
                        let nx = lx / rx;
                        let ny = ly / ry;
                        let f = nx * nx + ny * ny;
                        let gx = 2.0 * lx / (rx * rx);
                        let gy = 2.0 * ly / (ry * ry);
                        let grad = (gx * gx + gy * gy).sqrt().max(1e-5);
                        sdf.push((f - 1.0) / grad);
                    }
                }
            }
        }
        ContourSpec::Sdf { tree } => {
            let lib = doofusdock_core::SdfLibrary::new();
            let hx = (rect.width() * 0.5).max(0.5);
            let hy = (rect.height() * 0.5).max(0.5);
            for y in 0..height {
                let ly = ((y as f32 + 0.5 - pad) / scale_y) - hy;
                for x in 0..width {
                    let lx = ((x as f32 + 0.5 - pad) / scale_x) - hx;
                    sdf.push(tree.eval_at([lx, ly], &lib));
                }
            }
        }
        _ => {
            let path = build_contour_path(contour, rect, None)?;
            for y in 0..height {
                let wy =
                    f64::from(rect.min.y) + f64::from(y as f32 + 0.5 - pad) / f64::from(scale_y);
                for x in 0..width {
                    let wx = f64::from(rect.min.x)
                        + f64::from(x as f32 + 0.5 - pad) / f64::from(scale_x);
                    let dist = min_edge_distance(&path, [wx, wy]) as f32;
                    let inside = path.contains([wx, wy]).unwrap_or(false);
                    sdf.push(if inside { -dist } else { dist });
                }
            }
        }
    }
    Ok(sdf)
}

#[inline]
fn aa_coverage(sdf: f32) -> f32 {
    smoothstep(0.6, -0.6, sdf)
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let denom = edge1 - edge0;
    if denom.abs() < 1e-6 {
        return if x >= edge1 { 1.0 } else { 0.0 };
    }
    let t = ((x - edge0) / denom).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hex_to_rgba_f32(hex: &str, opacity: f32) -> [f32; 4] {
    let c = parse_hex_color(hex, 1.0).unwrap_or(Color32::TRANSPARENT);
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    [
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        (f32::from(a) / 255.0) * opacity.clamp(0.0, 1.0),
    ]
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn srgb_to_oklab(rgb: [f32; 3]) -> [f32; 3] {
    let r = f64::from(srgb_to_linear(rgb[0]));
    let g = f64::from(srgb_to_linear(rgb[1]));
    let b = f64::from(srgb_to_linear(rgb[2]));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s) as f32,
        (1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s) as f32,
        (0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s) as f32,
    ]
}

fn oklab_to_srgb(lab: [f32; 3]) -> [f32; 3] {
    let l0 = f64::from(lab[0]);
    let a0 = f64::from(lab[1]);
    let b0 = f64::from(lab[2]);
    let l_ = l0 + 0.3963377774 * a0 + 0.2158037573 * b0;
    let m_ = l0 - 0.1055613458 * a0 - 0.0638541728 * b0;
    let s_ = l0 - 0.0894841775 * a0 - 1.2914855480 * b0;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let r = (4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s) as f32;
    let g = (-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s) as f32;
    let b = (-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s) as f32;
    [linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(b)]
}

fn lerp_rgba_in_space(
    a: [f32; 4],
    b: [f32; 4],
    t: f32,
    space: ColorInterpolationSpace,
) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    let alpha = a[3] + (b[3] - a[3]) * t;
    let rgb = match space {
        ColorInterpolationSpace::Srgb => [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ],
        ColorInterpolationSpace::OkLab => {
            let la = srgb_to_oklab([a[0], a[1], a[2]]);
            let lb = srgb_to_oklab([b[0], b[1], b[2]]);
            oklab_to_srgb([
                la[0] + (lb[0] - la[0]) * t,
                la[1] + (lb[1] - la[1]) * t,
                la[2] + (lb[2] - la[2]) * t,
            ])
        }
        ColorInterpolationSpace::OkLch => {
            let la = srgb_to_oklab([a[0], a[1], a[2]]);
            let lb = srgb_to_oklab([b[0], b[1], b[2]]);
            let ca = (la[1] * la[1] + la[2] * la[2]).sqrt();
            let cb = (lb[1] * lb[1] + lb[2] * lb[2]).sqrt();
            let ha = la[2].atan2(la[1]);
            let hb = lb[2].atan2(lb[1]);
            let mut dh = hb - ha;
            if dh > std::f32::consts::PI {
                dh -= std::f32::consts::TAU;
            } else if dh < -std::f32::consts::PI {
                dh += std::f32::consts::TAU;
            }
            let l = la[0] + (lb[0] - la[0]) * t;
            let c = ca + (cb - ca) * t;
            let h = if ca < 1e-4 {
                hb
            } else if cb < 1e-4 {
                ha
            } else {
                ha + dh * t
            };
            oklab_to_srgb([l, c * h.cos(), c * h.sin()])
        }
    };
    [rgb[0], rgb[1], rgb[2], alpha]
}

fn parse_effect_stops(stops: &[(f32, String)]) -> Vec<(f32, [f32; 4])> {
    let mut out: Vec<(f32, [f32; 4])> = stops
        .iter()
        .map(|(p, h)| (p.clamp(0.0, 1.0), hex_to_rgba_f32(h, 1.0)))
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn sample_effect_stops(
    stops: &[(f32, [f32; 4])],
    t: f32,
    space: ColorInterpolationSpace,
) -> [f32; 4] {
    let Some(first) = stops.first() else {
        return [0.0; 4];
    };
    if t <= first.0 || stops.len() == 1 {
        return first.1;
    }
    for pair in stops.windows(2) {
        if t <= pair[1].0 {
            let span = (pair[1].0 - pair[0].0).max(1e-5);
            return lerp_rgba_in_space(pair[0].1, pair[1].1, (t - pair[0].0) / span, space);
        }
    }
    stops.last().map_or([0.0; 4], |s| s.1)
}

#[inline]
fn rgb_lum(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - rgb_lum(c);
    let mut r = c[0] + d;
    let mut g = c[1] + d;
    let mut b = c[2] + d;
    let l_new = rgb_lum([r, g, b]);
    let n = r.min(g).min(b);
    let x = r.max(g).max(b);
    if n < 0.0 && (l_new - n).abs() > 1e-6 {
        let s = l_new / (l_new - n);
        r = l_new + (r - l_new) * s;
        g = l_new + (g - l_new) * s;
        b = l_new + (b - l_new) * s;
    }
    if x > 1.0 && (x - l_new).abs() > 1e-6 {
        let s = (1.0 - l_new) / (x - l_new);
        r = l_new + (r - l_new) * s;
        g = l_new + (g - l_new) * s;
        b = l_new + (b - l_new) * s;
    }
    [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)]
}

#[inline]
fn rgb_sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let mut idx = [0usize, 1, 2];
    idx.sort_by(|&a, &b| c[a].total_cmp(&c[b]));
    let mut out = c;
    let span = c[idx[2]] - c[idx[0]];
    if span > 1e-6 {
        out[idx[1]] = ((c[idx[1]] - c[idx[0]]) * s) / span;
        out[idx[2]] = s;
    } else {
        out[idx[1]] = 0.0;
        out[idx[2]] = 0.0;
    }
    out[idx[0]] = 0.0;
    out
}

/// Evaluate any of the 17 W3C/Photoshop blend modes in `[0..1]` RGB space.
pub fn blend_rgb(dst: [f32; 3], src: [f32; 3], mode: EffectBlendMode) -> [f32; 3] {
    let d = dst.map(|v| v.clamp(0.0, 1.0));
    let s = src.map(|v| v.clamp(0.0, 1.0));
    let per_ch = |f: fn(f32, f32) -> f32| [f(d[0], s[0]), f(d[1], s[1]), f(d[2], s[2])];
    match mode {
        EffectBlendMode::Normal => s,
        EffectBlendMode::Multiply => per_ch(|a, b| a * b),
        EffectBlendMode::Screen => per_ch(|a, b| a + b - a * b),
        EffectBlendMode::Overlay => per_ch(|a, b| {
            if a < 0.5 {
                2.0 * a * b
            } else {
                1.0 - 2.0 * (1.0 - a) * (1.0 - b)
            }
        }),
        EffectBlendMode::Darken => per_ch(|a, b| a.min(b)),
        EffectBlendMode::Lighten => per_ch(|a, b| a.max(b)),
        EffectBlendMode::ColorDodge => per_ch(|a, b| {
            if a <= 0.0 {
                0.0
            } else if b >= 1.0 {
                1.0
            } else {
                (a / (1.0 - b)).min(1.0)
            }
        }),
        EffectBlendMode::ColorBurn => per_ch(|a, b| {
            if a >= 1.0 {
                1.0
            } else if b <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - a) / b).min(1.0)
            }
        }),
        EffectBlendMode::HardLight => per_ch(|a, b| {
            if b <= 0.5 {
                2.0 * a * b
            } else {
                1.0 - 2.0 * (1.0 - a) * (1.0 - b)
            }
        }),
        EffectBlendMode::SoftLight => per_ch(|a, b| {
            if b <= 0.5 {
                a - (1.0 - 2.0 * b) * a * (1.0 - a)
            } else {
                let da = if a <= 0.25 {
                    ((16.0 * a - 12.0) * a + 4.0) * a
                } else {
                    a.sqrt()
                };
                a + (2.0 * b - 1.0) * (da - a)
            }
        }),
        EffectBlendMode::Difference => per_ch(|a, b| (a - b).abs()),
        EffectBlendMode::Exclusion => per_ch(|a, b| a + b - 2.0 * a * b),
        EffectBlendMode::Hue => set_lum(set_sat(s, rgb_sat(d)), rgb_lum(d)),
        EffectBlendMode::Saturation => set_lum(set_sat(d, rgb_sat(s)), rgb_lum(d)),
        EffectBlendMode::Color => set_lum(s, rgb_lum(d)),
        EffectBlendMode::Luminosity => set_lum(d, rgb_lum(s)),
        EffectBlendMode::Additive => [
            (dst[0] + src[0]).clamp(0.0, 1.0),
            (dst[1] + src[1]).clamp(0.0, 1.0),
            (dst[2] + src[2]).clamp(0.0, 1.0),
        ],
    }
}

/// Composite an unmultiplied `src` RGBA pixel over a premultiplied `dst` RGBA pixel.
#[inline]
fn composite_pixel(dst: [f32; 4], src: [f32; 4], mode: EffectBlendMode) -> [f32; 4] {
    let sa = src[3].clamp(0.0, 1.0);
    if sa <= 1e-5 {
        return dst;
    }
    if mode == EffectBlendMode::Additive {
        return [
            (dst[0] + src[0] * sa).clamp(0.0, 1.0),
            (dst[1] + src[1] * sa).clamp(0.0, 1.0),
            (dst[2] + src[2] * sa).clamp(0.0, 1.0),
            dst[3],
        ];
    }
    let da = dst[3].clamp(0.0, 1.0);
    let dst_unmult = if da > 1e-5 {
        [dst[0] / da, dst[1] / da, dst[2] / da]
    } else {
        [0.0; 3]
    };
    let blended = if da > 1e-5 {
        blend_rgb(dst_unmult, [src[0], src[1], src[2]], mode)
    } else {
        [src[0], src[1], src[2]]
    };
    let out_a = sa + da * (1.0 - sa);
    let out_rgb = [
        (1.0 - da) * sa * src[0] + (1.0 - sa) * dst[0] + da * sa * blended[0],
        (1.0 - da) * sa * src[1] + (1.0 - sa) * dst[1] + da * sa * blended[1],
        (1.0 - da) * sa * src[2] + (1.0 - sa) * dst[2] + da * sa * blended[2],
    ];
    [
        out_rgb[0].clamp(0.0, 1.0),
        out_rgb[1].clamp(0.0, 1.0),
        out_rgb[2].clamp(0.0, 1.0),
        out_a.clamp(0.0, 1.0),
    ]
}

#[allow(clippy::too_many_arguments)]
fn apply_linear_gradient(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    pad: u32,
    base_w: u32,
    base_h: u32,
    angle_deg: f32,
    stops: &[(f32, String)],
    space: ColorInterpolationSpace,
    opacity: f32,
    mode: EffectBlendMode,
) {
    let parsed = parse_effect_stops(stops);
    let rad = angle_deg.to_radians();
    let dir_x = rad.sin();
    let dir_y = -rad.cos();
    let mut min_p = f32::INFINITY;
    let mut max_p = f32::NEG_INFINITY;
    for [cx, cy] in [[0.0_f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]] {
        let p = (cx - 0.5) * dir_x + (cy - 0.5) * dir_y;
        min_p = min_p.min(p);
        max_p = max_p.max(p);
    }
    let span = (max_p - min_p).max(1e-5);
    let pad_f = pad as f32;
    let bw = base_w.max(1) as f32;
    let bh = base_h.max(1) as f32;

    for y in 0..height {
        let ny = (y as f32 + 0.5 - pad_f) / bh;
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let cov = aa_coverage(sdf[idx]);
            if cov <= 1e-4 {
                continue;
            }
            let nx = (x as f32 + 0.5 - pad_f) / bw;
            let proj = (nx - 0.5) * dir_x + (ny - 0.5) * dir_y;
            let t = ((proj - min_p) / span).clamp(0.0, 1.0);
            let mut col = sample_effect_stops(&parsed, t, space);
            col[3] *= opacity * cov;
            canvas[idx] = composite_pixel(canvas[idx], col, mode);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_radial_gradient(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    pad: u32,
    base_w: u32,
    base_h: u32,
    center: [f32; 2],
    radius: f32,
    stops: &[(f32, String)],
    space: ColorInterpolationSpace,
    opacity: f32,
    mode: EffectBlendMode,
) {
    let parsed = parse_effect_stops(stops);
    let rad = radius.max(1e-4);
    let pad_f = pad as f32;
    let bw = base_w.max(1) as f32;
    let bh = base_h.max(1) as f32;

    for y in 0..height {
        let ny = (y as f32 + 0.5 - pad_f) / bh;
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let cov = aa_coverage(sdf[idx]);
            if cov <= 1e-4 {
                continue;
            }
            let nx = (x as f32 + 0.5 - pad_f) / bw;
            let dx = nx - center[0];
            let dy = ny - center[1];
            let t = ((dx * dx + dy * dy).sqrt() / rad).clamp(0.0, 1.0);
            let mut col = sample_effect_stops(&parsed, t, space);
            col[3] *= opacity * cov;
            canvas[idx] = composite_pixel(canvas[idx], col, mode);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_conic_gradient(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    pad: u32,
    base_w: u32,
    base_h: u32,
    center: [f32; 2],
    start_angle_deg: f32,
    stops: &[(f32, String)],
    space: ColorInterpolationSpace,
    opacity: f32,
    mode: EffectBlendMode,
) {
    let parsed = parse_effect_stops(stops);
    let start_rad = start_angle_deg.to_radians();
    let pad_f = pad as f32;
    let bw = base_w.max(1) as f32;
    let bh = base_h.max(1) as f32;

    for y in 0..height {
        let ny = (y as f32 + 0.5 - pad_f) / bh;
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let cov = aa_coverage(sdf[idx]);
            if cov <= 1e-4 {
                continue;
            }
            let nx = (x as f32 + 0.5 - pad_f) / bw;
            let dx = nx - center[0];
            let dy = ny - center[1];
            // 0deg points up (-Y), increasing clockwise.
            let angle = dx.atan2(-dy) - start_rad;
            let t = (angle.rem_euclid(std::f32::consts::TAU)) / std::f32::consts::TAU;
            let mut col = sample_effect_stops(&parsed, t, space);
            col[3] *= opacity * cov;
            canvas[idx] = composite_pixel(canvas[idx], col, mode);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_procedural_noise(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    pattern: &str,
    primary_color: &str,
    secondary_color: &str,
    angle_deg: f32,
    scale_px: f32,
    intensity: f32,
    mode: EffectBlendMode,
) {
    let c0 = hex_to_rgba_f32(primary_color, 1.0);
    let c1 = hex_to_rgba_f32(secondary_color, 1.0);
    let (sin_a, cos_a) = angle_deg.to_radians().sin_cos();
    let scale = scale_px.max(1.0);

    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let cov = aa_coverage(sdf[idx]);
            if cov <= 1e-4 {
                continue;
            }
            let factor = match pattern {
                "brushed_metal" => {
                    let along =
                        ((x as f32 * cos_a + y as f32 * sin_a) / scale).floor() as i32 as u32;
                    let across = (-(x as f32) * sin_a + y as f32 * cos_a).floor() as i32 as u32;
                    let h = across.wrapping_mul(73856093) ^ along.wrapping_mul(19349663);
                    (h & 0xFF) as f32 / 255.0
                }
                "fine_grain" => {
                    let h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263);
                    let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
                    (h & 0xFF) as f32 / 255.0
                }
                "scanlines" => {
                    let period = scale.round().max(1.0) as u32;
                    if (y / period) % 2 == 1 { 1.0 } else { 0.0 }
                }
                "knurled_ridges" => {
                    let u = ((x as f32 * cos_a + y as f32 * sin_a) / scale).sin();
                    let v = ((-(x as f32) * sin_a + y as f32 * cos_a) / scale).sin();
                    ((u * v) * 0.5 + 0.5).clamp(0.0, 1.0)
                }
                _ => 0.0,
            };
            let mut col = lerp_rgba_in_space(c0, c1, factor, ColorInterpolationSpace::Srgb);
            col[3] *= intensity * cov;
            canvas[idx] = composite_pixel(canvas[idx], col, mode);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_bevel_emboss(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    light_angle_deg: f32,
    depth_px: f32,
    softness_px: f32,
    highlight_color: &str,
    shadow_color: &str,
    highlight_opacity: f32,
    shadow_opacity: f32,
    inset: bool,
) {
    if depth_px <= 0.0 || width < 2 || height < 2 {
        return;
    }
    let hi = hex_to_rgba_f32(highlight_color, 1.0);
    let sh = hex_to_rgba_f32(shadow_color, 1.0);
    let rad = light_angle_deg.to_radians();
    // Light vector from angle (e.g., 115 deg -> upper-left highlight)
    let lx = -rad.cos();
    let ly = -rad.sin();
    let band = (depth_px + softness_px).max(0.75);

    for y in 0..height {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(height - 1);
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let d = sdf[idx];
            let cov = aa_coverage(d);
            if cov <= 1e-4 || -d > band {
                continue;
            }
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(width - 1);
            let gx = sdf[(y * width + xp) as usize] - sdf[(y * width + xm) as usize];
            let gy = sdf[(yp * width + x) as usize] - sdf[(ym * width + x) as usize];
            let len = (gx * gx + gy * gy).sqrt();
            if len <= 1e-5 {
                continue;
            }
            let mut nx = gx / len;
            let mut ny = gy / len;
            if inset {
                nx = -nx;
                ny = -ny;
            }
            // Outward normal points away from interior (towards light if dot > 0).
            let rim = 1.0 - ((-d).max(0.0) / band).clamp(0.0, 1.0);
            let dot = nx * lx + ny * ly;
            if dot > 0.0 {
                let mut col = hi;
                col[3] *= dot * rim * highlight_opacity * cov;
                canvas[idx] = composite_pixel(canvas[idx], col, EffectBlendMode::Screen);
            } else if dot < 0.0 {
                let mut col = sh;
                col[3] *= (-dot) * rim * shadow_opacity * cov;
                canvas[idx] = composite_pixel(canvas[idx], col, EffectBlendMode::Multiply);
            }
        }
    }
}

fn apply_inner_glow(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    color: &str,
    radius_px: f32,
    choke: f32,
    opacity: f32,
    mode: EffectBlendMode,
) {
    if radius_px <= 0.0 {
        return;
    }
    let base = hex_to_rgba_f32(color, 1.0);
    let exp = 1.6 - choke.clamp(0.0, 1.0) * 1.1;
    for (idx, &d) in sdf.iter().enumerate() {
        let cov = aa_coverage(d);
        if cov <= 1e-4 || d > 0.5 {
            continue;
        }
        let depth = (-d).max(0.0);
        if depth >= radius_px {
            continue;
        }
        let falloff = ((radius_px - depth) / radius_px).clamp(0.0, 1.0).powf(exp);
        let mut col = base;
        col[3] *= falloff * opacity * cov;
        canvas[idx] = composite_pixel(canvas[idx], col, mode);
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_outer_glow(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    color: &str,
    radius_px: f32,
    spread_px: f32,
    intensity: f32,
    opacity: f32,
    mode: EffectBlendMode,
) {
    if radius_px <= 0.0 {
        return;
    }
    let base = hex_to_rgba_f32(color, 1.0);
    for (idx, &d) in sdf.iter().enumerate() {
        if d <= 0.0 {
            continue;
        }
        let eff = (d - spread_px.max(0.0)).max(0.0);
        if eff >= radius_px {
            continue;
        }
        let falloff = ((radius_px - eff) / radius_px).clamp(0.0, 1.0).powf(1.8);
        let mut col = base;
        col[3] *= (falloff * intensity * opacity).clamp(0.0, 1.0);
        canvas[idx] = composite_pixel(canvas[idx], col, mode);
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_drop_shadow(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    offset_px: [f32; 2],
    blur_px: f32,
    spread_px: f32,
    color: &str,
    opacity: f32,
    inset: bool,
) {
    let base = hex_to_rgba_f32(color, 1.0);
    let blur = blur_px.max(1.0);
    let ox = offset_px[0].round() as i32;
    let oy = offset_px[1].round() as i32;

    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let sx = (x as i32 - ox).clamp(0, width as i32 - 1) as u32;
            let sy = (y as i32 - oy).clamp(0, height as i32 - 1) as u32;
            let sd = sdf[(sy * width + sx) as usize];

            let strength = if inset {
                let cov = aa_coverage(sdf[idx]);
                if cov <= 1e-4 {
                    0.0
                } else {
                    let eff = (-sd - spread_px.max(0.0)).max(0.0);
                    ((blur - eff).max(0.0) / blur).powf(1.6) * cov
                }
            } else if sdf[idx] <= -0.5 {
                0.0
            } else {
                let eff = (sd - spread_px.max(0.0)).max(0.0);
                if eff >= blur {
                    0.0
                } else {
                    ((blur - eff) / blur).powf(1.6) * (1.0 - aa_coverage(sdf[idx]))
                }
            };
            if strength > 1e-4 {
                let mut col = base;
                col[3] *= strength * opacity;
                canvas[idx] = composite_pixel(canvas[idx], col, EffectBlendMode::Normal);
            }
        }
    }
}

fn downsample_kawase(src: &[[f32; 3]], w: u32, h: u32, offset: f32) -> (Vec<[f32; 3]>, u32, u32) {
    let dw = (w / 2).max(1);
    let dh = (h / 2).max(1);
    let mut dst = vec![[0.0_f32; 3]; (dw * dh) as usize];
    let sample = |fx: f32, fy: f32| -> [f32; 3] {
        let sx = (fx.round() as i32).clamp(0, w as i32 - 1) as u32;
        let sy = (fy.round() as i32).clamp(0, h as i32 - 1) as u32;
        src[(sy * w + sx) as usize]
    };
    for y in 0..dh {
        let cy = y as f32 * 2.0 + 0.5;
        for x in 0..dw {
            let cx = x as f32 * 2.0 + 0.5;
            let c = sample(cx, cy);
            let tl = sample(cx - offset, cy - offset);
            let tr = sample(cx + offset, cy - offset);
            let bl = sample(cx - offset, cy + offset);
            let br = sample(cx + offset, cy + offset);
            dst[(y * dw + x) as usize] = [
                c[0] * 0.5 + (tl[0] + tr[0] + bl[0] + br[0]) * 0.125,
                c[1] * 0.5 + (tl[1] + tr[1] + bl[1] + br[1]) * 0.125,
                c[2] * 0.5 + (tl[2] + tr[2] + bl[2] + br[2]) * 0.125,
            ];
        }
    }
    (dst, dw, dh)
}

fn upsample_kawase(
    src: &[[f32; 3]],
    sw: u32,
    sh: u32,
    dw: u32,
    dh: u32,
    offset: f32,
) -> Vec<[f32; 3]> {
    let mut dst = vec![[0.0_f32; 3]; (dw * dh) as usize];
    let sx_ratio = sw as f32 / dw.max(1) as f32;
    let sy_ratio = sh as f32 / dh.max(1) as f32;
    let sample = |fx: f32, fy: f32| -> [f32; 3] {
        let ix = (fx.round() as i32).clamp(0, sw as i32 - 1) as u32;
        let iy = (fy.round() as i32).clamp(0, sh as i32 - 1) as u32;
        src[(iy * sw + ix) as usize]
    };
    for y in 0..dh {
        let sy = (y as f32 + 0.5) * sy_ratio;
        for x in 0..dw {
            let sx = (x as f32 + 0.5) * sx_ratio;
            let a = sample(sx - offset, sy);
            let b = sample(sx + offset, sy);
            let c = sample(sx, sy - offset);
            let d = sample(sx, sy + offset);
            let e = sample(sx - offset * 0.5, sy - offset * 0.5);
            let f = sample(sx + offset * 0.5, sy - offset * 0.5);
            let g = sample(sx - offset * 0.5, sy + offset * 0.5);
            let h = sample(sx + offset * 0.5, sy + offset * 0.5);
            dst[(y * dw + x) as usize] = [
                (a[0] + b[0] + c[0] + d[0]) * 0.125 + (e[0] + f[0] + g[0] + h[0]) * 0.125,
                (a[1] + b[1] + c[1] + d[1]) * 0.125 + (e[1] + f[1] + g[1] + h[1]) * 0.125,
                (a[2] + b[2] + c[2] + d[2]) * 0.125 + (e[2] + f[2] + g[2] + h[2]) * 0.125,
            ];
        }
    }
    dst
}

#[allow(clippy::too_many_arguments)]
fn apply_dual_kawase_bloom(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    threshold: f32,
    radius_px: f32,
    passes: u8,
    intensity: f32,
    tint: Option<&str>,
    mode: EffectBlendMode,
) {
    if intensity <= 1e-4 || radius_px <= 0.0 {
        return;
    }
    let tint_rgb = tint.map_or([1.0, 1.0, 1.0], |h| {
        let c = hex_to_rgba_f32(h, 1.0);
        [c[0], c[1], c[2]]
    });

    let mut level0 = Vec::with_capacity((width * height) as usize);
    for (idx, px) in canvas.iter().enumerate() {
        let lum = rgb_lum([px[0], px[1], px[2]]);
        let soft = smoothstep(threshold - 0.1, threshold + 0.15, lum);
        let mask = aa_coverage(sdf[idx]);
        let weight = soft * mask;
        level0.push([
            px[0] * weight * tint_rgb[0],
            px[1] * weight * tint_rgb[1],
            px[2] * weight * tint_rgb[2],
        ]);
    }

    let step_offset = (radius_px / f32::from(passes.max(1)) * 0.5).clamp(0.5, 4.0);
    let mut mip_chain = vec![(level0, width, height)];
    for _ in 0..passes.clamp(1, 6) {
        let (prev, pw, ph) = mip_chain.last().expect("nonempty mip chain");
        if *pw <= 2 && *ph <= 2 {
            break;
        }
        let next = downsample_kawase(prev, *pw, *ph, step_offset);
        mip_chain.push(next);
    }
    let mut current = mip_chain.pop().expect("nonempty mip chain").0;
    while let Some((target_buf, tw, th)) = mip_chain.pop() {
        let sw = (tw / 2).max(1);
        let sh = (th / 2).max(1);
        let up = upsample_kawase(&current, sw, sh, tw, th, step_offset);
        current = up
            .into_iter()
            .zip(target_buf)
            .map(|(u, b)| {
                [
                    u[0] * 0.65 + b[0] * 0.35,
                    u[1] * 0.65 + b[1] * 0.35,
                    u[2] * 0.65 + b[2] * 0.35,
                ]
            })
            .collect();
    }

    for (idx, bloom_rgb) in current.into_iter().enumerate() {
        let b_max = bloom_rgb[0].max(bloom_rgb[1]).max(bloom_rgb[2]);
        if b_max <= 1e-4 {
            continue;
        }
        let src = [
            (bloom_rgb[0] * intensity).clamp(0.0, 1.0),
            (bloom_rgb[1] * intensity).clamp(0.0, 1.0),
            (bloom_rgb[2] * intensity).clamp(0.0, 1.0),
            1.0,
        ];
        canvas[idx] = composite_pixel(canvas[idx], src, mode);
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_contour_stroke(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    pad: u32,
    base_w: u32,
    base_h: u32,
    color: &str,
    stroke_width_px: f32,
    gradient_stops: &[(f32, String)],
    gradient_angle_deg: f32,
    inset_px: f32,
    opacity: f32,
    mode: EffectBlendMode,
) {
    if stroke_width_px <= 0.0 {
        return;
    }
    let half_w = stroke_width_px * 0.5;
    let solid = hex_to_rgba_f32(color, 1.0);
    let parsed_stops = if gradient_stops.len() >= 2 {
        Some(parse_effect_stops(gradient_stops))
    } else {
        None
    };
    let rad = gradient_angle_deg.to_radians();
    let dir_x = rad.sin();
    let dir_y = -rad.cos();
    let pad_f = pad as f32;
    let bw = base_w.max(1) as f32;
    let bh = base_h.max(1) as f32;

    for y in 0..height {
        let ny = (y as f32 + 0.5 - pad_f) / bh;
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let ring_dist = (sdf[idx] + inset_px).abs() - half_w;
            let cov = aa_coverage(ring_dist);
            if cov <= 1e-4 {
                continue;
            }
            let mut col = if let Some(ref stops) = parsed_stops {
                let nx = (x as f32 + 0.5 - pad_f) / bw;
                let t = ((nx - 0.5) * dir_x + (ny - 0.5) * dir_y + 0.5).clamp(0.0, 1.0);
                sample_effect_stops(stops, t, ColorInterpolationSpace::Srgb)
            } else {
                solid
            };
            col[3] *= opacity * cov;
            canvas[idx] = composite_pixel(canvas[idx], col, mode);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_color_grade(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    exposure: f32,
    contrast: f32,
    saturation: f32,
    vignette: f32,
) {
    let exp_mult = 2.0_f32.powf(exposure);
    let cx = width as f32 * 0.5;
    let cy = height as f32 * 0.5;
    let max_r = (cx * cx + cy * cy).sqrt().max(1.0);

    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize;
            if sdf[idx] > 0.5 || canvas[idx][3] <= 1e-5 {
                continue;
            }
            let a = canvas[idx][3];
            let mut rgb = [canvas[idx][0] / a, canvas[idx][1] / a, canvas[idx][2] / a];
            for ch in &mut rgb {
                *ch = ((*ch * exp_mult - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
            }
            let lum = rgb_lum(rgb);
            for ch in &mut rgb {
                *ch = (lum + (*ch - lum) * saturation).clamp(0.0, 1.0);
            }
            if vignette > 0.0 {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                let r_norm = ((dx * dx + dy * dy).sqrt() / max_r).clamp(0.0, 1.0);
                let vig = 1.0 - vignette * r_norm * r_norm;
                for ch in &mut rgb {
                    *ch *= vig;
                }
            }
            canvas[idx] = [rgb[0] * a, rgb[1] * a, rgb[2] * a, a];
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_backdrop_blur(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    backdrop: Option<(&[Color32], u32, u32)>,
    radius_px: f32,
    saturation: f32,
    brightness: f32,
    tint: Option<&str>,
    tint_opacity: f32,
) -> bool {
    let tint_rgba = tint.map_or([0.09, 0.12, 0.16, 1.0], |h| hex_to_rgba_f32(h, 1.0));
    if let Some((bd_px, bw, bh)) = backdrop
        && bw > 0
        && bh > 0
        && bd_px.len() >= (bw * bh) as usize
    {
        let mut bd_rgb = vec![[0.0_f32; 3]; (width * height) as usize];
        for y in 0..height {
            let sy =
                ((y as u64 * bh as u64) / u64::from(height.max(1))).min(u64::from(bh - 1)) as u32;
            for x in 0..width {
                let sx = ((x as u64 * bw as u64) / u64::from(width.max(1))).min(u64::from(bw - 1))
                    as u32;
                let c = bd_px[(sy * bw + sx) as usize].to_srgba_unmultiplied();
                bd_rgb[(y * width + x) as usize] = [
                    f32::from(c[0]) / 255.0,
                    f32::from(c[1]) / 255.0,
                    f32::from(c[2]) / 255.0,
                ];
            }
        }
        let passes = ((radius_px / 4.0).ceil() as u8).clamp(1, 4);
        let mut chain = vec![(bd_rgb, width, height)];
        let off = (radius_px / f32::from(passes) * 0.45).clamp(0.5, 3.0);
        for _ in 0..passes {
            let (prev, pw, ph) = chain.last().unwrap();
            if *pw <= 2 && *ph <= 2 {
                break;
            }
            let next = downsample_kawase(prev, *pw, *ph, off);
            chain.push(next);
        }
        let mut blurred = chain.pop().unwrap().0;
        while let Some((_, tw, th)) = chain.pop() {
            let sw = (tw / 2).max(1);
            let sh = (th / 2).max(1);
            blurred = upsample_kawase(&blurred, sw, sh, tw, th, off);
        }

        for (idx, rgb) in blurred.into_iter().enumerate() {
            let cov = aa_coverage(sdf[idx]);
            if cov <= 1e-4 {
                continue;
            }
            let lum = rgb_lum(rgb);
            let graded = [
                ((lum + (rgb[0] - lum) * saturation) * brightness).clamp(0.0, 1.0),
                ((lum + (rgb[1] - lum) * saturation) * brightness).clamp(0.0, 1.0),
                ((lum + (rgb[2] - lum) * saturation) * brightness).clamp(0.0, 1.0),
            ];
            let mixed = [
                graded[0] * (1.0 - tint_opacity) + tint_rgba[0] * tint_opacity,
                graded[1] * (1.0 - tint_opacity) + tint_rgba[1] * tint_opacity,
                graded[2] * (1.0 - tint_opacity) + tint_rgba[2] * tint_opacity,
                cov,
            ];
            canvas[idx] = composite_pixel(canvas[idx], mixed, EffectBlendMode::Normal);
        }
        return true;
    }

    // Fallback when no live backdrop buffer was supplied: translucent tinted surface.
    for (idx, &d) in sdf.iter().enumerate() {
        let cov = aa_coverage(d);
        if cov <= 1e-4 {
            continue;
        }
        let src = [
            tint_rgba[0],
            tint_rgba[1],
            tint_rgba[2],
            (tint_opacity.max(0.45) * cov).clamp(0.0, 1.0),
        ];
        canvas[idx] = composite_pixel(canvas[idx], src, EffectBlendMode::Normal);
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn apply_optical_refraction(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    backdrop: Option<(&[Color32], u32, u32)>,
    ior: f32,
    distortion_px: f32,
    dispersion: f32,
    fresnel_strength: f32,
    tint: Option<&str>,
    tint_opacity: f32,
    blur_radius_px: f32,
) -> bool {
    let tint_rgba = tint
        .and_then(|t| parse_hex_color(t, tint_opacity))
        .map(|c| {
            let [r, g, b, a] = c.to_srgba_unmultiplied();
            [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                f32::from(a) / 255.0,
            ]
        })
        .unwrap_or([0.85, 0.94, 1.0, tint_opacity.clamp(0.0, 1.0)]);

    let mut used = false;
    let shift = (ior - 1.0) * distortion_px;
    let w_i = width as i32;
    let h_i = height as i32;
    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let d = sdf[idx];
            let cov = aa_coverage(d);
            if cov <= 1e-4 {
                continue;
            }
            let x0 = x.saturating_sub(1);
            let x1 = (x + 1).min(width - 1);
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(height - 1);
            let gx = (sdf[(y * width + x1) as usize] - sdf[(y * width + x0) as usize]) * 0.5;
            let gy = (sdf[(y1 * width + x) as usize] - sdf[(y0 * width + x) as usize]) * 0.5;
            let fres =
                (0.04 + 0.96 * (1.0 - (-d / 12.0).clamp(0.0, 1.0)).powi(3)) * fresnel_strength;

            let mut refr = [tint_rgba[0], tint_rgba[1], tint_rgba[2]];
            if let Some((bd, bw, bh)) = backdrop
                && !bd.is_empty()
                && bw > 0
                && bh > 0
            {
                used = true;
                let sample_bd = |sx: f32, sy: f32| -> [f32; 3] {
                    let px = ((sx / width.max(1) as f32) * bw as f32)
                        .round()
                        .clamp(0.0, (bw - 1) as f32) as u32;
                    let py = ((sy / height.max(1) as f32) * bh as f32)
                        .round()
                        .clamp(0.0, (bh - 1) as f32) as u32;
                    let [r, g, b, _] = bd[(py * bw + px) as usize].to_srgba_unmultiplied();
                    [
                        f32::from(r) / 255.0,
                        f32::from(g) / 255.0,
                        f32::from(b) / 255.0,
                    ]
                };
                let bx = (x as f32 - gx * shift).clamp(0.0, (w_i - 1) as f32);
                let by = (y as f32 - gy * shift).clamp(0.0, (h_i - 1) as f32);
                let disp = dispersion * 0.5 * shift;
                let sr = sample_bd(bx + gx * disp, by + gy * disp)[0];
                let sg = sample_bd(bx, by)[1];
                let sb = sample_bd(bx - gx * disp, by - gy * disp)[2];
                if blur_radius_px > 0.5 {
                    let b1 = sample_bd(bx + blur_radius_px * 0.5, by);
                    let b2 = sample_bd(bx, by + blur_radius_px * 0.5);
                    refr = [
                        (sr + b1[0] + b2[0]) / 3.0,
                        (sg + b1[1] + b2[1]) / 3.0,
                        (sb + b1[2] + b2[2]) / 3.0,
                    ];
                } else {
                    refr = [sr, sg, sb];
                }
            }
            let out_rgb = [
                (refr[0] * (1.0 - tint_rgba[3]) + tint_rgba[0] * tint_rgba[3] + fres * 0.35)
                    .clamp(0.0, 1.0),
                (refr[1] * (1.0 - tint_rgba[3]) + tint_rgba[1] * tint_rgba[3] + fres * 0.38)
                    .clamp(0.0, 1.0),
                (refr[2] * (1.0 - tint_rgba[3]) + tint_rgba[2] * tint_rgba[3] + fres * 0.42)
                    .clamp(0.0, 1.0),
            ];
            let alpha = ((0.45 + tint_rgba[3] * 0.4 + fres * 0.2) * cov).clamp(0.0, 1.0);
            canvas[idx] = composite_pixel(
                canvas[idx],
                [out_rgb[0], out_rgb[1], out_rgb[2], alpha],
                EffectBlendMode::Normal,
            );
        }
    }
    used
}

fn apply_mask_layer(
    canvas: &mut [[f32; 4]],
    sdf: &[f32],
    width: u32,
    height: u32,
    kind: MaskKind,
    invert: bool,
    feather_px: f32,
) {
    let feather = feather_px.max(0.75);
    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize;
            let d = sdf[idx];
            let sdf_mask = if d <= -feather {
                1.0
            } else if d >= feather {
                0.0
            } else {
                0.5 - d / (2.0 * feather)
            };
            let px = canvas[idx];
            let mut m = match kind {
                MaskKind::Alpha => sdf_mask * px[3].clamp(0.0, 1.0),
                MaskKind::Luminance => {
                    let luma = (0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2]).clamp(0.0, 1.0);
                    sdf_mask * luma
                }
            };
            if invert {
                m = 1.0 - m;
            }
            canvas[idx] = [px[0] * m, px[1] * m, px[2] * m, px[3] * m];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::find_builtin_effect_action;
    use egui::pos2;

    #[test]
    fn all_17_blend_modes_produce_valid_composited_rgb() {
        let modes = [
            EffectBlendMode::Normal,
            EffectBlendMode::Multiply,
            EffectBlendMode::Screen,
            EffectBlendMode::Overlay,
            EffectBlendMode::Darken,
            EffectBlendMode::Lighten,
            EffectBlendMode::ColorDodge,
            EffectBlendMode::ColorBurn,
            EffectBlendMode::HardLight,
            EffectBlendMode::SoftLight,
            EffectBlendMode::Difference,
            EffectBlendMode::Exclusion,
            EffectBlendMode::Hue,
            EffectBlendMode::Saturation,
            EffectBlendMode::Color,
            EffectBlendMode::Luminosity,
            EffectBlendMode::Additive,
        ];
        let dst = [0.25, 0.5, 0.75];
        let src = [0.8, 0.4, 0.2];
        for mode in modes {
            let out = blend_rgb(dst, src, mode);
            for ch in out {
                assert!(
                    ch.is_finite() && (0.0..=1.0).contains(&ch),
                    "mode={mode:?} out={out:?}"
                );
            }
        }
        assert_eq!(
            blend_rgb(dst, src, EffectBlendMode::Multiply),
            [0.2, 0.2, 0.15]
        );
        assert!((blend_rgb(dst, src, EffectBlendMode::Additive)[0] - 1.0).abs() < 1e-5);
        assert!(
            (blend_rgb(
                [0.5, 0.5, 0.5],
                [0.5, 0.5, 0.5],
                EffectBlendMode::Difference
            )[0])
                .abs()
                < 1e-5
        );
    }

    #[test]
    fn oklab_round_trip_and_conic_gradient_evaluate_cleanly() {
        let orig = [0.85, 0.52, 0.18];
        let lab = srgb_to_oklab(orig);
        let back = oklab_to_srgb(lab);
        for i in 0..3 {
            assert!(
                (orig[i] - back[i]).abs() < 1e-4,
                "orig={orig:?} back={back:?}"
            );
        }

        let conic = EffectActionSpec {
            schema_version: 1,
            id: "action.test.conic".into(),
            name: "Conic".into(),
            description: String::new(),
            params: vec![],
            steps: vec![EffectStep::FillConicGradient {
                center: [0.5, 0.5],
                start_angle_deg: 0.0,
                stops: vec![
                    (0.0, "#FF0000".into()),
                    (0.5, "#00FF00".into()),
                    (1.0, "#0000FF".into()),
                ],
                color_space: ColorInterpolationSpace::OkLab,
                opacity: 1.0,
                blend_mode: EffectBlendMode::Normal,
            }],
            required_capabilities: vec![],
        };
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(48.0, 48.0));
        let out =
            evaluate_effect_action(&conic, &ContourSpec::Ellipse, rect, &BTreeMap::new(), None)
                .expect("conic gradient evaluates");
        assert_eq!(out.width, 48);
        assert_eq!(out.height, 48);
        let top_mid = out.pixels[(4 * 48 + 24) as usize];
        let bottom_mid = out.pixels[(42 * 48 + 24) as usize];
        assert_ne!(top_mid, bottom_mid);
    }

    #[test]
    fn bevel_emboss_lights_top_left_brighter_than_bottom_right() {
        let card = find_builtin_effect_action("action.cuivre.obsidian_card").unwrap();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(80.0, 40.0));
        let contour = ContourSpec::Rect {
            corner_radii_px: [6.0; 4],
        };
        let out = evaluate_effect_action(&card, &contour, rect, &BTreeMap::new(), None).unwrap();
        let pad = out.padding_px;
        let top_edge = out.pixels[((pad + 1) * out.width + pad + 40) as usize];
        let bot_edge = out.pixels[((pad + 38) * out.width + pad + 40) as usize];
        let lum = |c: Color32| f32::from(c.r()) + f32::from(c.g()) + f32::from(c.b());
        assert!(
            lum(top_edge) > lum(bot_edge),
            "expected top rim brighter than bottom rim: top={top_edge:?} bot={bot_edge:?}"
        );
    }

    #[test]
    fn amber_metal_expands_padding_and_emits_luminous_halo() {
        let amber = find_builtin_effect_action("action.cuivre.amber_metal_active").unwrap();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(96.0, 32.0));
        let contour = ContourSpec::Rect {
            corner_radii_px: [5.0; 4],
        };
        let out = evaluate_effect_action(&amber, &contour, rect, &BTreeMap::new(), None).unwrap();
        assert_eq!(out.padding_px, 13);
        assert_eq!(out.width, 96 + 26);
        assert_eq!(out.height, 32 + 26);
        // Sample just outside the top edge inside the glow halo.
        let halo_px = out.pixels[((out.padding_px - 3) * out.width + out.width / 2) as usize];
        assert!(
            halo_px.r() > halo_px.b() && halo_px.r() > 20,
            "expected warm amber outer halo, got {halo_px:?}"
        );
    }

    #[test]
    fn backdrop_blur_samples_backdrop_when_supplied_and_falls_back_cleanly() {
        let glass = find_builtin_effect_action("action.glass.frosted_surface").unwrap();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(32.0, 32.0));
        let contour = ContourSpec::Rect {
            corner_radii_px: [6.0; 4],
        };
        let fallback =
            evaluate_effect_action(&glass, &contour, rect, &BTreeMap::new(), None).unwrap();
        assert!(!fallback.backdrop_used);

        let red_bd = vec![Color32::from_rgb(240, 40, 40); 32 * 32];
        let live = evaluate_effect_action(
            &glass,
            &contour,
            rect,
            &BTreeMap::new(),
            Some((&red_bd, 32, 32)),
        )
        .unwrap();
        assert!(live.backdrop_used);
        let center = live.pixels[(16 * live.width + 16) as usize];
        assert!(
            center.r() > center.b(),
            "expected blurred red backdrop tint, got {center:?}"
        );
    }

    #[test]
    fn stage_trace_captures_intermediate_steps_without_pixel_drift() {
        let amber = find_builtin_effect_action("action.cuivre.amber_metal_active").unwrap();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(64.0, 28.0));
        let contour = ContourSpec::Rect {
            corner_radii_px: [5.0; 4],
        };
        let untraced = evaluate_effect_action(&amber, &contour, rect, &BTreeMap::new(), None)
            .expect("untraced effect evaluation");
        let (traced, trace) =
            evaluate_effect_action_with_trace(&amber, &contour, rect, &BTreeMap::new(), None, true)
                .expect("traced effect evaluation");

        assert_eq!(
            untraced, traced,
            "diagnostic trace must cause zero pixel drift"
        );
        assert_eq!(trace.action_id, amber.id);
        assert_eq!(trace.stages.len(), amber.steps.len());
        assert_eq!(trace.stages[0].step_index, 0);
        for stage in &trace.stages {
            let buf = stage.pixels.as_ref().expect("captured intermediate image");
            assert_eq!(buf.len(), (trace.width * trace.height) as usize);
            assert!(stage.non_transparent_pixels > 0);
        }
        assert_eq!(
            trace.stages.last().unwrap().pixels.as_ref().unwrap(),
            &untraced.pixels
        );
    }
}
