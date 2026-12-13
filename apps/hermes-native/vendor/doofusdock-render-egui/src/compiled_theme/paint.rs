//! Layer painting passes for compiled theme materials, assets, shadows, strokes, bevels, and text.

use super::LazyLayerPath;
use super::contour::{
    apply_blend_mode, build_svg_stylesheet, lerp_color, map_nine_slice_coord, min_edge_distance,
    parse_hex_color, parse_stops, sample_contour_coverage, sample_gradient_stops,
};
use super::resources::{
    CompiledThemeResources, MAX_SURFACE_DIM, RenderExecutionReport, ShaderExecutionBackend,
    hash_effect_action, hash_shadow_spec,
};
use crate::effect_pipeline::evaluate_effect_action;
use crate::naga_eval::CompiledWgslFragment;
use crate::svg::{SvgRenderOptions, rasterize_svg};
use crate::vector_path;
use doofusdock_core::{
    BevelKind, BevelSpec, BlendMode, ContourSpec, ContourStrokeSpec, EdgeBorderSpec,
    GraphicalLayer, LightingContext, MaterialKind, MaterialUpdatePolicy, RenderingMethod,
    ShadowSpec, StrokeAlignment, TextSlotSpec, VisualEmphasis,
};
use doofusdock_presentation::FlattenedPath2D;
use egui::{Align2, Color32, ColorImage, FontId, Pos2, Rect, Stroke, pos2};
use std::hash::{Hash, Hasher};

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_material_in_contour(
    painter: &egui::Painter,
    resources: &mut CompiledThemeResources,
    component_id: &str,
    state_key: &str,
    layer_id: &str,
    rect: Rect,
    lazy_path: &mut LazyLayerPath<'_>,
    contour: &ContourSpec,
    contour_hash: u64,
    material: &MaterialKind,
    material_hash: u64,
    update_policy: MaterialUpdatePolicy,
    corner_radius: f32,
    opacity: f32,
    blend_mode: BlendMode,
    simple_rect_eligible: bool,
    mut report: Option<&mut RenderExecutionReport>,
) -> Result<(), String> {
    // Fast path for flat color fills (uses rect_filled for uniform-radius unclipped rects,
    // or exact tessellated polygon mesh for chamfers/polygons/ellipses/bezier paths!).
    if let MaterialKind::Flat { color } = material {
        if let Some(c) = parse_hex_color(color, opacity) {
            let c = apply_blend_mode(c, blend_mode);
            if simple_rect_eligible
                && matches!(contour, ContourSpec::Rect { corner_radii_px } if corner_radii_px.iter().all(|&r| (r - corner_radii_px[0]).abs() < 0.05))
                && blend_mode == BlendMode::Normal
            {
                let r = match contour {
                    ContourSpec::Rect { corner_radii_px } => corner_radii_px[0].max(corner_radius),
                    _ => corner_radius,
                };
                painter.rect_filled(rect, r, c);
            } else if let Some(path) = lazy_path.get_or_build()? {
                let _ = vector_path::paint_path_fill(painter, path, c);
            }
        }
        return Ok(());
    }

    // All non-flat materials (angled multistop gradients, radial gradients, procedural textures,
    // tiled/nine-slice PNGs, WGSL shaders) rasterize into a contour-clipped sRGBA surface cached by size + key.
    let target_w = (rect.width().ceil() as u32).clamp(1, MAX_SURFACE_DIM);
    let target_h = (rect.height().ceil() as u32).clamp(1, MAX_SURFACE_DIM);
    let scale_x = f64::from(target_w) / f64::from(rect.width()).max(1.0);
    let scale_y = f64::from(target_h) / f64::from(rect.height()).max(1.0);

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    component_id.hash(&mut hasher);
    state_key.hash(&mut hasher);
    layer_id.hash(&mut hasher);
    target_w.hash(&mut hasher);
    target_h.hash(&mut hasher);
    (opacity.to_bits(), blend_mode as u8).hash(&mut hasher);
    contour_hash.hash(&mut hasher);
    material_hash.hash(&mut hasher);
    resources.shaders_enabled.hash(&mut hasher);
    let cache_key = hasher.finish();

    let nearest_tex = matches!(
        material,
        MaterialKind::Texture {
            nearest_neighbor: true,
            ..
        }
    );
    let cached_handle = match update_policy {
        MaterialUpdatePolicy::Static => resources.texture_cache.get(&cache_key).cloned(),
        MaterialUpdatePolicy::OnAnimationTick => {
            resources.get_animated_slot(cache_key, resources.animation_tick)
        }
        MaterialUpdatePolicy::Continuous => None,
    };

    // Always record honest backend execution telemetry when report collection is enabled.
    if let Some(rep) = report.as_deref_mut() {
        match material {
            MaterialKind::Flat { .. } => {}
            MaterialKind::LinearGradient { .. } => rep.linear_gradients_painted += 1,
            MaterialKind::RadialGradient { .. } => rep.radial_gradients_painted += 1,
            MaterialKind::ProceduralPattern { .. } => rep.procedural_patterns_painted += 1,
            MaterialKind::Texture {
                asset_id,
                nine_slice,
                ..
            } => {
                rep.consumed_assets.insert(asset_id.clone());
                rep.texture_layers_painted += 1;
                if nine_slice.is_some() {
                    rep.nine_slice_layers_painted += 1;
                }
            }
            MaterialKind::Shader {
                shader_id,
                wgsl_source,
                ..
            } => {
                let has_src = wgsl_source.is_some() || resources.shaders.contains_key(shader_id);
                if resources.shaders_enabled && has_src {
                    rep.consumed_shaders.insert(shader_id.clone());
                    rep.shader_layers_executed += 1;
                } else {
                    rep.shader_fallbacks += 1;
                }
            }
            MaterialKind::ProceduralSurface { .. } => {
                rep.procedural_patterns_painted += 1;
            }
        }
    }

    let handle = if let Some(existing) = cached_handle {
        if let Some(rep) = report.as_deref_mut() {
            rep.texture_cache_hits += 1;
        }
        existing
    } else {
        if let Some(rep) = report.as_deref_mut() {
            rep.texture_cache_misses += 1;
        }
        let mut pixels = vec![Color32::TRANSPARENT; (target_w * target_h) as usize];

        match material {
            MaterialKind::LinearGradient { angle_deg, stops } => {
                let parsed_stops = parse_stops(stops);
                let rad = (*angle_deg).to_radians();
                // CSS gradient direction: 0deg = bottom-to-top, 90deg = left-to-right, 180deg = top-to-bottom.
                let dir_x = rad.sin();
                let dir_y = -rad.cos();
                let corners = [[0.0_f32, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
                let mut min_p = f32::INFINITY;
                let mut max_p = f32::NEG_INFINITY;
                for [cx, cy] in corners {
                    let proj = (cx - 0.5) * dir_x + (cy - 0.5) * dir_y;
                    min_p = min_p.min(proj);
                    max_p = max_p.max(proj);
                }
                let span = (max_p - min_p).max(1e-5);
                for y in 0..target_h {
                    let ny = (y as f32 + 0.5) / target_h as f32;
                    for x in 0..target_w {
                        let nx = (x as f32 + 0.5) / target_w as f32;
                        let proj = (nx - 0.5) * dir_x + (ny - 0.5) * dir_y;
                        let t = ((proj - min_p) / span).clamp(0.0, 1.0);
                        let col = sample_gradient_stops(&parsed_stops, t);
                        pixels[(y * target_w + x) as usize] = col;
                    }
                }
            }
            MaterialKind::RadialGradient {
                center,
                radius,
                stops,
            } => {
                let parsed_stops = parse_stops(stops);
                let rad = (*radius).max(1e-4);
                for y in 0..target_h {
                    let ny = (y as f32 + 0.5) / target_h as f32;
                    for x in 0..target_w {
                        let nx = (x as f32 + 0.5) / target_w as f32;
                        let dx = nx - center[0];
                        let dy = ny - center[1];
                        let t = ((dx * dx + dy * dy).sqrt() / rad).clamp(0.0, 1.0);
                        pixels[(y * target_w + x) as usize] =
                            sample_gradient_stops(&parsed_stops, t);
                    }
                }
            }
            MaterialKind::ProceduralPattern {
                pattern,
                primary_color,
                secondary_color,
                cell_size_px,
                angle_deg,
                intensity,
            } => {
                let c0 = parse_hex_color(primary_color, 1.0).unwrap_or(Color32::DARK_GRAY);
                let c1 = parse_hex_color(secondary_color, 1.0).unwrap_or(c0);
                let cell = (*cell_size_px).clamp(1, 32) as i32;
                let (sin_a, cos_a) = angle_deg.to_radians().sin_cos();
                let amp = intensity.clamp(0.0, 1.0);
                for y in 0..target_h {
                    for x in 0..target_w {
                        let c = match pattern.as_str() {
                            "checkerboard" => {
                                if ((x as i32 / cell) + (y as i32 / cell)) % 2 == 1 {
                                    c1
                                } else {
                                    c0
                                }
                            }
                            "dot_grid" => {
                                if (x as i32 % (cell * 2)) == 0 && (y as i32 % (cell * 2)) == 0 {
                                    c1
                                } else {
                                    c0
                                }
                            }
                            "scanlines" => {
                                if (y as i32 / cell) % 2 == 1 {
                                    c1
                                } else {
                                    c0
                                }
                            }
                            "crosshatch" => {
                                if (x as i32 % (cell * 2)) == 0 || (y as i32 % (cell * 2)) == 0 {
                                    c1
                                } else {
                                    c0
                                }
                            }
                            "diagonal_stripes" => {
                                if (((x as i32 + y as i32) / cell) & 1) == 0 {
                                    c1
                                } else {
                                    c0
                                }
                            }
                            "brushed_metal" => {
                                let along =
                                    (x as f32 * cos_a + y as f32 * sin_a).floor() as i32 as u32;
                                let across =
                                    (-(x as f32) * sin_a + y as f32 * cos_a).floor() as i32 as u32;
                                let hash = across.wrapping_mul(73856093)
                                    ^ (along / cell.max(2) as u32).wrapping_mul(19349663);
                                let grain = ((hash & 0xFF) as f32 / 255.0) * amp;
                                lerp_color(c0, c1, grain)
                            }
                            _ => c0,
                        };
                        pixels[(y * target_w + x) as usize] = c;
                    }
                }
            }
            MaterialKind::Texture {
                asset_id,
                tiled,
                nine_slice,
                ..
            } => {
                if let Ok(img) = resources.decode_png_asset(asset_id) {
                    let (sw, sh) = img.dimensions();
                    for y in 0..target_h {
                        for x in 0..target_w {
                            let (sx, sy) = if let Some([l, t, r, b]) = *nine_slice {
                                (
                                    map_nine_slice_coord(x, target_w, sw, l, r),
                                    map_nine_slice_coord(y, target_h, sh, t, b),
                                )
                            } else if *tiled {
                                (x % sw.max(1), y % sh.max(1))
                            } else {
                                (
                                    ((x as u64 * sw as u64) / u64::from(target_w.max(1)))
                                        .min(u64::from(sw.saturating_sub(1)))
                                        as u32,
                                    ((y as u64 * sh as u64) / u64::from(target_h.max(1)))
                                        .min(u64::from(sh.saturating_sub(1)))
                                        as u32,
                                )
                            };
                            let p = img.get_pixel(sx, sy).0;
                            pixels[(y * target_w + x) as usize] =
                                Color32::from_rgba_unmultiplied(p[0], p[1], p[2], p[3]);
                        }
                    }
                }
            }
            MaterialKind::Shader {
                shader_id,
                uniforms,
                fallback_color,
                wgsl_source,
            } => {
                let src_opt = wgsl_source
                    .as_deref()
                    .or_else(|| resources.shaders.get(shader_id).map(String::as_str))
                    .map(str::to_owned);
                let mut evaluated = None;
                if resources.shaders_enabled
                    && let Some(src) = src_opt
                {
                    #[cfg(feature = "wgpu-shaders")]
                    if uniforms.is_empty()
                        && let Some(ref backend) = resources.wgpu_backend
                        && let Ok(raw_px) =
                            backend.render_procedural_surface(&src, target_w, target_h)
                    {
                        if let Some(rep) = report.as_deref_mut() {
                            rep.shader_backend_used = ShaderExecutionBackend::WgpuOffscreen;
                        }
                        evaluated = Some(
                            raw_px
                                .into_iter()
                                .map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
                                .collect(),
                        );
                    }

                    if evaluated.is_none() {
                        let mut sh_hasher = std::collections::hash_map::DefaultHasher::new();
                        src.hash(&mut sh_hasher);
                        let sh_key = sh_hasher.finish();
                        let compiled_res = if let Some(cached) = resources.shader_cache.get(&sh_key)
                        {
                            if let Some(rep) = report.as_deref_mut() {
                                rep.shader_module_cache_hits += 1;
                            }
                            Ok(cached.clone())
                        } else {
                            if let Some(rep) = report.as_deref_mut() {
                                rep.shader_module_cache_misses += 1;
                            }
                            let compiled = CompiledWgslFragment::compile(&src);
                            if let Ok(ref mod_ok) = compiled {
                                resources.shader_cache.insert(sh_key, mod_ok.clone());
                            }
                            compiled
                        };
                        if let Ok(compiled) = compiled_res
                            && let Ok(shader_pixels) =
                                compiled.evaluate(target_w, target_h, uniforms)
                        {
                            if let Some(rep) = report.as_deref_mut()
                                && rep.shader_backend_used == ShaderExecutionBackend::Unavailable
                            {
                                rep.shader_backend_used = ShaderExecutionBackend::CpuNagaFallback;
                            }
                            evaluated = Some(shader_pixels);
                        }
                    }
                }
                if let Some(shader_pixels) = evaluated {
                    pixels = shader_pixels;
                } else {
                    if let Some(c) = parse_hex_color(fallback_color, 1.0) {
                        pixels.fill(c);
                    }
                    // If enabled shader execution failed at runtime, update fallback counter truthfully.
                    if resources.shaders_enabled
                        && let Some(rep) = report.as_deref_mut()
                    {
                        rep.shader_layers_executed = rep.shader_layers_executed.saturating_sub(1);
                        rep.shader_fallbacks += 1;
                    }
                }
            }
            MaterialKind::ProceduralSurface { spec, .. } => {
                let sdf_node = match contour {
                    ContourSpec::Sdf { tree } => (**tree).clone(),
                    ContourSpec::Ellipse => doofusdock_core::SdfNode::Primitive(
                        doofusdock_core::SdfPrimitive::Ellipse {
                            radii: [rect.width() * 0.5, rect.height() * 0.5],
                        },
                    ),
                    ContourSpec::Rect { corner_radii_px } => doofusdock_core::SdfNode::Primitive(
                        doofusdock_core::SdfPrimitive::IndependentRoundedRect {
                            half_extents: [rect.width() * 0.5, rect.height() * 0.5],
                            radii: *corner_radii_px,
                        },
                    ),
                    _ => doofusdock_core::SdfNode::Primitive(
                        doofusdock_core::SdfPrimitive::RoundedRect {
                            half_extents: [rect.width() * 0.5, rect.height() * 0.5],
                            radius: corner_radius.max(0.0),
                        },
                    ),
                };
                if let Ok((sdf_pixels, _)) = crate::sdf_render::render_sdf_surface_rgba(
                    target_w,
                    target_h,
                    scale_x.max(scale_y) as f32,
                    &sdf_node,
                    &resources.ir.sdf_library,
                    spec,
                    &resources.procedural_lighting_arc,
                    None,
                    crate::sdf_render::SdfRenderQuality::Medium,
                    [rect.width().max(1.0), rect.height().max(1.0)],
                ) {
                    pixels = sdf_pixels;
                }
            }
            MaterialKind::Flat { .. } => unreachable!(),
        }

        // Clip every surface pixel cleanly to the exact arbitrary contour (with 2x2 supersampling).
        let is_plain_rect = simple_rect_eligible
            && matches!(contour, ContourSpec::Rect { corner_radii_px } if corner_radii_px.iter().all(|&r| r <= 0.05));
        let path_ref = if is_plain_rect {
            None
        } else {
            Some(
                lazy_path
                    .get_or_build()?
                    .ok_or_else(|| "Empty contour path during rasterization.".to_owned())?,
            )
        };

        for y in 0..target_h {
            for x in 0..target_w {
                let cov = match path_ref {
                    None => 1.0,
                    Some(path) => sample_contour_coverage(path, rect, scale_x, scale_y, x, y),
                };
                let idx = (y * target_w + x) as usize;
                let base = pixels[idx];
                let [r, g, b, a] = base.to_srgba_unmultiplied();
                let eff_a = (f32::from(a) * opacity.clamp(0.0, 1.0) * cov).round() as u8;
                let unmult = Color32::from_rgba_unmultiplied(r, g, b, eff_a);
                pixels[idx] = apply_blend_mode(unmult, blend_mode);
            }
        }

        let img = ColorImage::new([target_w as usize, target_h as usize], pixels);
        match update_policy {
            MaterialUpdatePolicy::Static => resources.get_or_upload_texture(
                painter.ctx(),
                cache_key,
                &format!("doofus-mat-{component_id}-{layer_id}"),
                img,
                nearest_tex,
            ),
            MaterialUpdatePolicy::OnAnimationTick | MaterialUpdatePolicy::Continuous => {
                let tick = resources.animation_tick;
                let (handle, updated_in_place) = resources.upsert_animated_slot(
                    painter.ctx(),
                    cache_key,
                    tick,
                    &format!("doofus-mat-{component_id}-{layer_id}-slot"),
                    img,
                    nearest_tex,
                );
                if updated_in_place && let Some(rep) = report {
                    rep.animated_slot_in_place_updates += 1;
                }
                handle
            }
        }
    };

    painter.image(
        handle.id(),
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    Ok(())
}

pub(super) fn paint_direct_asset_layer(
    painter: &egui::Painter,
    resources: &mut CompiledThemeResources,
    rect: Rect,
    layer: &GraphicalLayer,
    asset_id: &str,
    lazy_path: &mut LazyLayerPath<'_>,
    mut report: Option<&mut RenderExecutionReport>,
) -> Result<(), String> {
    let Some(raw) = resources.assets.get(asset_id).cloned() else {
        return Ok(());
    };
    if let Some(rep) = report.as_deref_mut() {
        rep.consumed_assets.insert(asset_id.to_owned());
    }

    let is_svg = layer.method == RenderingMethod::Svg || raw.iter().take(64).any(|&b| b == b'<');

    let target_w = (rect.width().ceil() as u32).clamp(1, MAX_SURFACE_DIM);
    let target_h = (rect.height().ceil() as u32).clamp(1, MAX_SURFACE_DIM);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    asset_id.hash(&mut hasher);
    target_w.hash(&mut hasher);
    target_h.hash(&mut hasher);
    layer.svg_style_overrides.hash(&mut hasher);
    layer.opacity.to_bits().hash(&mut hasher);
    let key = hasher.finish();

    let handle = if is_svg {
        if let Some(rep) = report.as_deref_mut() {
            rep.svg_layers_painted += 1;
        }
        if let Some(existing) = resources.texture_cache.get(&key) {
            existing.clone()
        } else {
            let svg_str = std::str::from_utf8(&raw)
                .map_err(|e| format!("SVG asset '{asset_id}' is not valid UTF-8: {e}"))?;
            let stylesheet = build_svg_stylesheet(&layer.svg_style_overrides);
            let mut color_img = rasterize_svg(
                svg_str,
                SvgRenderOptions {
                    output_size: [target_w, target_h],
                    style_sheet: stylesheet.as_deref(),
                },
            )
            .map_err(|e| format!("SVG rasterization failed for '{asset_id}': {e}"))?;
            if layer.opacity < 1.0 {
                let op = layer.opacity.clamp(0.0, 1.0);
                for px in &mut color_img.pixels {
                    *px = px.gamma_multiply(op);
                }
            }
            resources.get_or_upload_texture(
                painter.ctx(),
                key,
                &format!("doofus-svg-{asset_id}"),
                color_img,
                false,
            )
        }
    } else {
        if let Some(rep) = report {
            rep.texture_layers_painted += 1;
        }
        if let Some(existing) = resources.texture_cache.get(&key) {
            existing.clone()
        } else {
            let Some(path) = lazy_path.get_or_build()? else {
                return Ok(());
            };
            let img = resources.decode_png_asset(asset_id)?;
            let (sw, sh) = img.dimensions();
            let scale_x = f64::from(target_w) / f64::from(rect.width()).max(1.0);
            let scale_y = f64::from(target_h) / f64::from(rect.height()).max(1.0);
            let tiled = layer.method == RenderingMethod::RepeatableTile;
            let mut pixels = Vec::with_capacity((target_w * target_h) as usize);
            for y in 0..target_h {
                for x in 0..target_w {
                    let cov = sample_contour_coverage(path, rect, scale_x, scale_y, x, y);
                    let (sx, sy) = if tiled {
                        (x % sw.max(1), y % sh.max(1))
                    } else {
                        (
                            ((x as u64 * sw as u64) / u64::from(target_w.max(1)))
                                .min(u64::from(sw.saturating_sub(1)))
                                as u32,
                            ((y as u64 * sh as u64) / u64::from(target_h.max(1)))
                                .min(u64::from(sh.saturating_sub(1)))
                                as u32,
                        )
                    };
                    let p = img.get_pixel(sx, sy).0;
                    let alpha =
                        (f32::from(p[3]) * layer.opacity.clamp(0.0, 1.0) * cov).round() as u8;
                    pixels.push(Color32::from_rgba_unmultiplied(p[0], p[1], p[2], alpha));
                }
            }
            resources.get_or_upload_texture(
                painter.ctx(),
                key,
                &format!("doofus-asset-{asset_id}"),
                ColorImage::new([target_w as usize, target_h as usize], pixels),
                false,
            )
        }
    };

    painter.image(
        handle.id(),
        rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_shadow_or_glow(
    painter: &egui::Painter,
    resources: &mut CompiledThemeResources,
    lazy_path: &mut LazyLayerPath<'_>,
    contour_hash: u64,
    rect: Rect,
    shadow: &ShadowSpec,
    blend_mode: BlendMode,
    opacity: f32,
    report: Option<&mut RenderExecutionReport>,
) -> Result<(), String> {
    let Some(base_col) = parse_hex_color(&shadow.color, opacity) else {
        return Ok(());
    };
    if let Some(rep) = report {
        rep.shadow_layers_painted += 1;
    }
    let expand = (shadow.blur_px.max(0.0) + shadow.spread_px.max(0.0)).ceil();
    let dest_rect = if shadow.inset {
        rect
    } else {
        rect.expand(expand)
            .translate(egui::vec2(shadow.offset_px[0], shadow.offset_px[1]))
    };
    if !dest_rect.is_positive() {
        return Ok(());
    }

    let target_w = (dest_rect.width().ceil() as u32).clamp(1, 128);
    let target_h = (dest_rect.height().ceil() as u32).clamp(1, 128);
    let sx = f64::from(target_w) / f64::from(dest_rect.width()).max(1.0);
    let sy = f64::from(target_h) / f64::from(dest_rect.height()).max(1.0);

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hash_shadow_spec(shadow, &mut hasher);
    (target_w, target_h, blend_mode as u8, opacity.to_bits()).hash(&mut hasher);
    contour_hash.hash(&mut hasher);
    let key = hasher.finish();

    let handle = if let Some(existing) = resources.texture_cache.get(&key) {
        existing.clone()
    } else {
        let Some(path) = lazy_path.get_or_build()? else {
            return Ok(());
        };
        let mut pixels = vec![Color32::TRANSPARENT; (target_w * target_h) as usize];
        let blur = f64::from(shadow.blur_px.max(1.0));
        let [r, g, b, a] = base_col.to_srgba_unmultiplied();

        for y in 0..target_h {
            let world_y = f64::from(dest_rect.min.y) + (f64::from(y) + 0.5) / sy;
            for x in 0..target_w {
                let world_x = f64::from(dest_rect.min.x) + (f64::from(x) + 0.5) / sx;
                let inside = path.contains([world_x, world_y]).unwrap_or(false);
                let edge_dist = min_edge_distance(path, [world_x, world_y]);
                let strength = if shadow.inset {
                    if !inside {
                        0.0
                    } else {
                        ((blur - edge_dist).max(0.0) / blur).powf(1.6)
                    }
                } else if inside {
                    0.0
                } else {
                    let eff = (edge_dist - f64::from(shadow.spread_px.max(0.0))).max(0.0);
                    if eff > blur {
                        0.0
                    } else {
                        ((blur - eff) / blur).powf(1.6)
                    }
                };
                if strength > 0.01 {
                    let eff_a = (f64::from(a) * strength).round().clamp(0.0, 255.0) as u8;
                    let col = Color32::from_rgba_unmultiplied(r, g, b, eff_a);
                    pixels[(y * target_w + x) as usize] = apply_blend_mode(col, blend_mode);
                }
            }
        }
        resources.get_or_upload_texture(
            painter.ctx(),
            key,
            "doofus-shadow",
            ColorImage::new([target_w as usize, target_h as usize], pixels),
            false,
        )
    };

    painter.image(
        handle.id(),
        dest_rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_contour_stroke_lit(
    painter: &egui::Painter,
    path: &FlattenedPath2D,
    rect: Rect,
    stroke: &ContourStrokeSpec,
    opacity: f32,
    blend_mode: BlendMode,
    lighting: &LightingContext,
    exposed: &crate::topology::VisibleEdges,
    shared_edge_collapse: bool,
    emphasis: VisualEmphasis,
) -> Result<(), String> {
    let base_w = f64::from(stroke.width_px.clamp(0.25, 24.0));
    let w = if emphasis == VisualEmphasis::Quiet {
        (base_w * 0.72).max(0.75)
    } else {
        base_w
    };
    let offset_dist = match stroke.alignment {
        StrokeAlignment::Inside => -w * 0.5,
        StrokeAlignment::Center => 0.0,
        StrokeAlignment::Outside => w * 0.5,
    };
    let stroke_path = if offset_dist.abs() > 0.05 {
        path.offset(offset_dist).unwrap_or_else(|_| path.clone())
    } else {
        path.clone()
    };

    let eff_opacity = if emphasis == VisualEmphasis::Quiet {
        (opacity * 0.52).clamp(0.0, 1.0)
    } else {
        opacity
    };
    let light_rad = lighting.light_angle_deg.to_radians();
    let lx = light_rad.sin();
    let ly = -light_rad.cos();
    let hi_col = parse_hex_color(&lighting.highlight_tint, 1.0).unwrap_or(Color32::WHITE);
    let sh_col = parse_hex_color(&lighting.shadow_tint, 1.0).unwrap_or(Color32::BLACK);
    let stops = (stroke.gradient_stops.len() >= 2).then(|| parse_stops(&stroke.gradient_stops));
    let grad_rad = stroke.gradient_angle_deg.to_radians();
    let (gdx, gdy) = (grad_rad.sin(), -grad_rad.cos());
    let bounds = stroke_path.bounds();
    let base_solid = parse_hex_color(&stroke.color, eff_opacity);
    let edge_tol = 3.0_f32;

    let shade_segment = |p0: [f64; 2], p1: [f64; 2]| -> Option<(f32, Color32)> {
        let mx = ((p0[0] + p1[0]) * 0.5) as f32;
        let my = ((p0[1] + p1[1]) * 0.5) as f32;
        let is_top =
            (my - rect.min.y).abs() <= edge_tol && (p1[0] - p0[0]).abs() > (p1[1] - p0[1]).abs();
        let is_bottom =
            (my - rect.max.y).abs() <= edge_tol && (p1[0] - p0[0]).abs() > (p1[1] - p0[1]).abs();
        let is_left =
            (mx - rect.min.x).abs() <= edge_tol && (p1[1] - p0[1]).abs() >= (p1[0] - p0[0]).abs();
        let is_right =
            (mx - rect.max.x).abs() <= edge_tol && (p1[1] - p0[1]).abs() >= (p1[0] - p0[0]).abs();

        let is_hidden_seam = shared_edge_collapse
            && ((is_top && !exposed.top)
                || (is_bottom && !exposed.bottom)
                || (is_left && !exposed.left)
                || (is_right && !exposed.right));

        let mut col = if let Some(ref gstops) = stops {
            let nx = ((f64::from(mx) - bounds.x) / bounds.w.max(1.0)) as f32;
            let ny = ((f64::from(my) - bounds.y) / bounds.h.max(1.0)) as f32;
            let t = ((nx - 0.5) * gdx + (ny - 0.5) * gdy + 0.5).clamp(0.0, 1.0);
            sample_gradient_stops(gstops, t).gamma_multiply(eff_opacity)
        } else {
            base_solid?
        };

        if emphasis == VisualEmphasis::Quiet {
            col = lerp_color(col, sh_col, 0.35);
        }

        if is_hidden_seam {
            return Some((0.75, lerp_color(sh_col, col, 0.25).gamma_multiply(0.55)));
        }

        // Compute outward directional normal relative to component center -> apply lighting sheen.
        let sx = (p1[0] - p0[0]) as f32;
        let sy = (p1[1] - p0[1]) as f32;
        let slen = (sx * sx + sy * sy).sqrt().max(1e-4);
        let mut nx = sy / slen;
        let mut ny = -sx / slen;
        if nx * (mx - rect.center().x) + ny * (my - rect.center().y) < 0.0 {
            nx = -nx;
            ny = -ny;
        }
        let dot = (nx * lx + ny * ly).clamp(-1.0, 1.0);
        let spec = lighting.specular_strength.clamp(0.0, 1.0);
        if dot > 0.05 {
            col = lerp_color(col, hi_col, dot * spec * 0.36);
        } else if dot < -0.05 {
            col = lerp_color(col, sh_col, (-dot) * spec * 0.45);
        }
        col = apply_blend_mode(col, blend_mode);
        Some((w as f32, col))
    };

    for contour in stroke_path.contours() {
        for seg in contour.windows(2) {
            if let Some((seg_w, col)) = shade_segment(seg[0], seg[1]) {
                painter.line_segment(
                    [
                        pos2(seg[0][0] as f32, seg[0][1] as f32),
                        pos2(seg[1][0] as f32, seg[1][1] as f32),
                    ],
                    Stroke::new(seg_w, col),
                );
            }
        }
        if contour.len() >= 2 {
            let first = contour[0];
            let last = contour[contour.len() - 1];
            if let Some((seg_w, col)) = shade_segment(last, first) {
                painter.line_segment(
                    [
                        pos2(last[0] as f32, last[1] as f32),
                        pos2(first[0] as f32, first[1] as f32),
                    ],
                    Stroke::new(seg_w, col),
                );
            }
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_edge_border_lit(
    painter: &egui::Painter,
    rect: Rect,
    border: &EdgeBorderSpec,
    opacity: f32,
    lighting: &LightingContext,
    exposed: &crate::topology::VisibleEdges,
    shared_edge_collapse: bool,
    emphasis: VisualEmphasis,
) {
    let base_w = border.width_px.clamp(0.5, 16.0);
    let w = if emphasis == VisualEmphasis::Quiet {
        (base_w * 0.72).max(0.75)
    } else {
        base_w
    };
    let eff_op = if emphasis == VisualEmphasis::Quiet {
        (opacity * 0.55).clamp(0.0, 1.0)
    } else {
        opacity
    };
    let sh_col = parse_hex_color(&lighting.shadow_tint, 0.5).unwrap_or(Color32::BLACK);
    let half = w * 0.5;
    let tl = pos2(rect.min.x + half, rect.min.y + half);
    let tr = pos2(rect.max.x - half, rect.min.y + half);
    let br = pos2(rect.max.x - half, rect.max.y - half);
    let bl = pos2(rect.min.x + half, rect.max.y - half);

    let paint_side = |p0: Pos2, p1: Pos2, hex: &str, is_exposed: bool| {
        if shared_edge_collapse && !is_exposed {
            painter.line_segment([p0, p1], Stroke::new(0.75, sh_col));
        } else if let Some(mut c) = parse_hex_color(hex, eff_op) {
            if emphasis == VisualEmphasis::Quiet {
                c = lerp_color(c, sh_col, 0.3);
            }
            painter.line_segment([p0, p1], Stroke::new(w, c));
        }
    };
    paint_side(tl, tr, &border.top_color, exposed.top);
    paint_side(tl, bl, &border.left_color, exposed.left);
    paint_side(tr, br, &border.right_color, exposed.right);
    paint_side(bl, br, &border.bottom_color, exposed.bottom);
}

pub(super) fn paint_bevel(painter: &egui::Painter, rect: Rect, bevel: &BevelSpec, opacity: f32) {
    if bevel.kind == BevelKind::Flat {
        return;
    }
    let Some(oh) = parse_hex_color(&bevel.outer_highlight, opacity) else {
        return;
    };
    let Some(ih) = parse_hex_color(&bevel.inner_highlight, opacity) else {
        return;
    };
    let Some(is) = parse_hex_color(&bevel.inner_shadow, opacity) else {
        return;
    };
    let Some(os) = parse_hex_color(&bevel.outer_shadow, opacity) else {
        return;
    };

    let (outer_tl, outer_br, inner_tl, inner_br) = match bevel.kind {
        BevelKind::Raised | BevelKind::DoubleRaised => (oh, os, ih, is),
        BevelKind::Recessed | BevelKind::DoubleRecessed => (os, oh, is, ih),
        BevelKind::Flat => return,
    };

    draw_bevel_ring(painter, rect, 1.0, outer_tl, outer_br);
    if bevel.depth_px >= 2.0
        || matches!(
            bevel.kind,
            BevelKind::DoubleRaised | BevelKind::DoubleRecessed
        )
    {
        let inner = rect.shrink(1.0);
        if inner.is_positive() {
            draw_bevel_ring(painter, inner, 1.0, inner_tl, inner_br);
        }
    }
}

fn draw_bevel_ring(
    painter: &egui::Painter,
    rect: Rect,
    width: f32,
    tl_color: Color32,
    br_color: Color32,
) {
    let half = width * 0.5;
    let tl = Pos2::new(rect.min.x + half, rect.min.y + half);
    let tr = Pos2::new(rect.max.x - half, rect.min.y + half);
    let br = Pos2::new(rect.max.x - half, rect.max.y - half);
    let bl = Pos2::new(rect.min.x + half, rect.max.y - half);
    painter.line_segment([tl, tr], Stroke::new(width, tl_color));
    painter.line_segment([tl, bl], Stroke::new(width, tl_color));
    painter.line_segment([tr, br], Stroke::new(width, br_color));
    painter.line_segment([bl, br], Stroke::new(width, br_color));
}

pub(super) fn paint_text_slot(
    painter: &egui::Painter,
    rect: Rect,
    slot: &TextSlotSpec,
    opacity: f32,
) {
    let Some(col) = parse_hex_color(&slot.color, opacity) else {
        return;
    };
    let pos = pos2(
        rect.min.x + rect.width() * slot.align[0].clamp(0.0, 1.0),
        rect.min.y + rect.height() * slot.align[1].clamp(0.0, 1.0),
    );
    painter.text(
        pos,
        Align2::CENTER_CENTER,
        &slot.text,
        FontId::proportional(slot.font_size_px.clamp(6.0, 48.0)),
        col,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_effect_action_layer(
    painter: &egui::Painter,
    resources: &mut CompiledThemeResources,
    component_id: &str,
    state_key: &str,
    layer: &GraphicalLayer,
    effective_contour: &ContourSpec,
    contour_hash: u64,
    rect: Rect,
    action_id: &str,
    mut report: Option<&mut RenderExecutionReport>,
) -> Result<(), String> {
    let action = resources
        .ir
        .effect_actions
        .get(action_id)
        .cloned()
        .or_else(|| doofusdock_core::find_builtin_effect_action(action_id))
        .ok_or_else(|| format!("EffectAction '{action_id}' not found in ThemeIr or builtins."))?;

    let base_w =
        (rect.width().ceil() as u32).clamp(1, crate::effect_pipeline::MAX_EFFECT_SURFACE_DIM);
    let base_h =
        (rect.height().ceil() as u32).clamp(1, crate::effect_pipeline::MAX_EFFECT_SURFACE_DIM);
    let requested_pad = action.outer_padding_px().ceil().max(0.0) as u32;
    let max_pad_x = crate::effect_pipeline::MAX_EFFECT_SURFACE_DIM.saturating_sub(base_w) / 2;
    let max_pad_y = crate::effect_pipeline::MAX_EFFECT_SURFACE_DIM.saturating_sub(base_h) / 2;
    let effective_pad = requested_pad.min(max_pad_x).min(max_pad_y);

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    "effect_action".hash(&mut hasher);
    component_id.hash(&mut hasher);
    state_key.hash(&mut hasher);
    layer.id.hash(&mut hasher);
    base_w.hash(&mut hasher);
    base_h.hash(&mut hasher);
    layer.opacity.to_bits().hash(&mut hasher);
    contour_hash.hash(&mut hasher);
    hash_effect_action(&action, &layer.effect_action_params, &mut hasher);
    let cache_key = hasher.finish();

    let handle = if let Some(existing) = resources.texture_cache.get(&cache_key) {
        if let Some(rep) = report.as_deref_mut() {
            rep.texture_cache_hits += 1;
        }
        existing.clone()
    } else {
        if let Some(rep) = report.as_deref_mut() {
            rep.texture_cache_misses += 1;
        }
        let mut params = layer.effect_action_params.clone();
        if (layer.opacity - 1.0).abs() > 1e-4 && !params.contains_key("opacity_scale") {
            params.insert("opacity_scale".into(), layer.opacity);
        }
        let out = evaluate_effect_action(&action, effective_contour, rect, &params, None)?;
        let img = ColorImage::new([out.width as usize, out.height as usize], out.pixels);
        resources.get_or_upload_texture(
            painter.ctx(),
            cache_key,
            &format!("doofus-action-{component_id}-{}", layer.id),
            img,
            false,
        )
    };

    if let Some(rep) = report {
        rep.effect_action_layers_painted += 1;
    }

    let dest_rect = rect.expand(effective_pad as f32);
    painter.image(
        handle.id(),
        dest_rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    Ok(())
}
