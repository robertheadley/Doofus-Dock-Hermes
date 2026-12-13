//! Actual multi-backend runtime renderer for compiled `ThemeIr` hybrid graphical
//! layer stacks, arbitrary contours, multistop linear & radial gradients, procedural
//! textures/patterns, nine-slice & tiled PNG assets, resvg SVG layers, shadows/glows,
//! independent bevels, and validated WGSL shaders via `naga_eval` (P11.7, P11.15).
//!
//! Executes directly through `egui::Painter` so live desktop hosts and headless
//! CPU `Rasterizer` verification share one authoritative rendering path.

pub(crate) mod contour;
mod paint;
mod resources;
#[cfg(test)]
mod tests;

pub use resources::{CompiledThemeResources, RenderExecutionReport, ShaderExecutionBackend};

use contour::{build_contour_path, corner_ornament_allowed, resolve_layer_base_rect};
use doofusdock_core::{
    BlendMode, ContourSpec, GraphicalLayer, SurfaceElevation, ThemeIr, VisualEmphasis,
};
use doofusdock_presentation::{FlattenedPath2D, PathBooleanOp2D};
use egui::{Rect, pos2};
use paint::{
    paint_bevel, paint_contour_stroke_lit, paint_direct_asset_layer, paint_edge_border_lit,
    paint_effect_action_layer, paint_material_in_contour, paint_shadow_or_glow, paint_text_slot,
};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) struct LazyLayerPath<'a> {
    effective_contour: &'a ContourSpec,
    layer_rect: Rect,
    layer: &'a GraphicalLayer,
    cached: Option<FlattenedPath2D>,
    empty_checked: bool,
    empty: bool,
}

impl<'a> LazyLayerPath<'a> {
    fn new(
        effective_contour: &'a ContourSpec,
        layer_rect: Rect,
        layer: &'a GraphicalLayer,
    ) -> Self {
        Self {
            effective_contour,
            layer_rect,
            layer,
            cached: None,
            empty_checked: false,
            empty: false,
        }
    }

    pub(super) fn get_or_build(&mut self) -> Result<Option<&FlattenedPath2D>, String> {
        if self.empty_checked {
            return Ok(if self.empty {
                None
            } else {
                self.cached.as_ref()
            });
        }
        let mut path = build_contour_path(
            self.effective_contour,
            self.layer_rect,
            self.layer.transform.as_ref(),
        )?;
        if let Some(clip) = &self.layer.clip_contour {
            let clip_path = build_contour_path(clip, self.layer_rect, None)?;
            path = path
                .boolean(&clip_path, PathBooleanOp2D::Intersection)
                .map_err(|e| format!("Clip boolean failed: {e}"))?;
        }
        if let Some(mask) = &self.layer.mask_contour {
            let mask_path = build_contour_path(mask, self.layer_rect, None)?;
            path = path
                .boolean(&mask_path, PathBooleanOp2D::Intersection)
                .map_err(|e| format!("Mask boolean failed: {e}"))?;
        }
        self.empty_checked = true;
        self.empty = path.contours().is_empty();
        if self.empty {
            Ok(None)
        } else {
            self.cached = Some(path);
            Ok(self.cached.as_ref())
        }
    }
}

/// Runtime compositional context describing how a component relates to its parent,
/// sibling seams, elevation tier, visual emphasis hierarchy, and clipping bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentCompositionContext {
    pub exposed_edges: crate::topology::VisibleEdges,
    pub exposed_corners: crate::topology::VisibleCorners,
    pub elevation: SurfaceElevation,
    pub emphasis: VisualEmphasis,
    pub parent_owns_frame: bool,
    pub clip_to_bounds: bool,
}

impl ComponentCompositionContext {
    pub fn standalone() -> Self {
        Self {
            exposed_edges: crate::topology::VisibleEdges {
                top: true,
                right: true,
                bottom: true,
                left: true,
            },
            exposed_corners: crate::topology::VisibleCorners {
                top_left: true,
                top_right: true,
                bottom_right: true,
                bottom_left: true,
            },
            elevation: SurfaceElevation::Base,
            emphasis: VisualEmphasis::Standard,
            parent_owns_frame: false,
            clip_to_bounds: false,
        }
    }

    pub fn quiet_control() -> Self {
        Self {
            emphasis: VisualEmphasis::Quiet,
            elevation: SurfaceElevation::Raised,
            clip_to_bounds: true,
            ..Self::standalone()
        }
    }

    pub fn prominent_control() -> Self {
        Self {
            emphasis: VisualEmphasis::Prominent,
            elevation: SurfaceElevation::Raised,
            clip_to_bounds: true,
            ..Self::standalone()
        }
    }

    pub fn docked_panel(
        exposed_edges: crate::topology::VisibleEdges,
        exposed_corners: crate::topology::VisibleCorners,
    ) -> Self {
        Self {
            exposed_edges,
            exposed_corners,
            elevation: SurfaceElevation::Base,
            emphasis: VisualEmphasis::Standard,
            parent_owns_frame: false,
            clip_to_bounds: true,
        }
    }

    pub fn nested_surface() -> Self {
        Self {
            exposed_edges: crate::topology::VisibleEdges {
                top: false,
                right: false,
                bottom: false,
                left: false,
            },
            exposed_corners: crate::topology::VisibleCorners {
                top_left: false,
                top_right: false,
                bottom_right: false,
                bottom_left: false,
            },
            elevation: SurfaceElevation::Recessed,
            emphasis: VisualEmphasis::Standard,
            parent_owns_frame: true,
            clip_to_bounds: true,
        }
    }
}

/// Backward-compatible wrapper painting a compiled `ThemeIr` component using
/// inline shader/material definitions and an ephemeral `CompiledThemeResources`.
pub fn paint_compiled_component(
    painter: &egui::Painter,
    rect: Rect,
    ir: &ThemeIr,
    component_id: &str,
    state: Option<&str>,
) -> Result<[f32; 2], String> {
    let mut resources =
        CompiledThemeResources::from_in_memory(ir.clone(), BTreeMap::new(), BTreeMap::new());
    let (offset, _report) = paint_compiled_component_with_resources(
        painter,
        rect,
        &mut resources,
        component_id,
        state,
    )?;
    Ok(offset)
}

/// Paint a compiled component's ordered graphical layer stack (base layers +
/// optional state overrides) in a standalone context.
pub fn paint_compiled_component_with_resources(
    painter: &egui::Painter,
    rect: Rect,
    resources: &mut CompiledThemeResources,
    component_id: &str,
    state: Option<&str>,
) -> Result<([f32; 2], RenderExecutionReport), String> {
    paint_compiled_component_in_context(
        painter,
        rect,
        resources,
        component_id,
        state,
        &ComponentCompositionContext::standalone(),
    )
}

/// Context-Aware Theme Composition renderer: respects shared sibling seams,
/// nested parent border ownership, directional lighting, emphasis hierarchy,
/// restrained corner ornament placement, and strict glow/shadow clipping.
pub fn paint_compiled_component_in_context(
    painter: &egui::Painter,
    rect: Rect,
    resources: &mut CompiledThemeResources,
    component_id: &str,
    state: Option<&str>,
    comp_ctx: &ComponentCompositionContext,
) -> Result<([f32; 2], RenderExecutionReport), String> {
    let mut report = RenderExecutionReport::default();
    let offset = paint_compiled_component_inner(
        painter,
        rect,
        resources,
        component_id,
        state,
        comp_ctx,
        Some(&mut report),
        None,
        None,
    )?;
    Ok((offset, report))
}

/// Optional attribution-recording variant capturing every painted layer's source
/// identity and screen-space bounds without changing rendered pixels (`VR-02`).
#[allow(clippy::too_many_arguments)]
pub fn paint_compiled_component_with_attribution(
    painter: &egui::Painter,
    rect: Rect,
    resources: &mut CompiledThemeResources,
    component_id: &str,
    state: Option<&str>,
    comp_ctx: &ComponentCompositionContext,
    node_id: Option<&str>,
    attribution: &mut crate::visual_attribution::VisualAttributionMap,
) -> Result<([f32; 2], RenderExecutionReport), String> {
    let mut report = RenderExecutionReport::default();
    let offset = paint_compiled_component_inner(
        painter,
        rect,
        resources,
        component_id,
        state,
        comp_ctx,
        Some(&mut report),
        node_id,
        Some(attribution),
    )?;
    Ok((offset, report))
}

/// High-frequency zero-report variant of `paint_compiled_component_in_context`
/// skipping `RenderExecutionReport` telemetry sets when callers only need visual output.
pub fn paint_compiled_component_in_context_fast(
    painter: &egui::Painter,
    rect: Rect,
    resources: &mut CompiledThemeResources,
    component_id: &str,
    state: Option<&str>,
    comp_ctx: &ComponentCompositionContext,
) -> Result<[f32; 2], String> {
    paint_compiled_component_inner(
        painter,
        rect,
        resources,
        component_id,
        state,
        comp_ctx,
        None,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_compiled_component_inner(
    painter: &egui::Painter,
    rect: Rect,
    resources: &mut CompiledThemeResources,
    component_id: &str,
    state: Option<&str>,
    comp_ctx: &ComponentCompositionContext,
    mut report: Option<&mut RenderExecutionReport>,
    node_id: Option<&str>,
    mut attribution: Option<&mut crate::visual_attribution::VisualAttributionMap>,
) -> Result<[f32; 2], String> {
    let layers = resources
        .precomputed_layers(component_id, state)
        .ok_or_else(|| format!("Component '{component_id}' not found in ThemeIr."))?;
    let (comp_ucm_id, comp_role) = if attribution.is_some() {
        resources
            .ir
            .components
            .get(component_id)
            .map(|c| (c.ucm_id.clone(), c.role.clone()))
            .unwrap_or_default()
    } else {
        (String::new(), String::new())
    };
    let lighting = Arc::clone(&resources.lighting_arc);
    let comp_rules = Arc::clone(&resources.composition_arc);

    let scoped_painter;
    let active_painter = if comp_ctx.clip_to_bounds {
        scoped_painter = painter.with_clip_rect(rect);
        &scoped_painter
    } else {
        painter
    };

    let mut content_offset = [0.0_f32, 0.0_f32];
    let is_interactive_highlight =
        matches!(state, Some("hover" | "pressed" | "selected" | "focused"));
    let state_key = state.unwrap_or("normal");

    for pre in layers.iter() {
        let layer = &pre.layer;
        let is_border_slot = layer.anatomy_slot == "border" || layer.anatomy_slot == "frame";
        if comp_ctx.parent_owns_frame && comp_rules.nested_border_suppression && is_border_slot {
            continue;
        }
        if let Some(ref anchor) = layer.fixed_anchor
            && !corner_ornament_allowed(
                anchor.edge,
                rect,
                comp_ctx,
                comp_rules.corner_ornament_policy,
            )
        {
            continue;
        }

        let base_rect =
            resolve_layer_base_rect(rect, layer.fixed_anchor.as_ref(), layer.anchor_rect);
        let layer_rect = Rect::from_min_max(
            pos2(
                base_rect.min.x + layer.inset_px[3],
                base_rect.min.y + layer.inset_px[0],
            ),
            pos2(
                base_rect.max.x - layer.inset_px[1],
                base_rect.max.y - layer.inset_px[2],
            ),
        );
        if !layer_rect.is_positive() {
            continue;
        }
        if let Some(rep) = report.as_deref_mut() {
            rep.layers_painted += 1;
            if pre.is_non_rect {
                rep.non_rect_contours_painted += 1;
            }
        }
        if let Some(attr) = attribution.as_deref_mut() {
            let mut token_refs = Vec::new();
            if let Some(mat_id) = &layer.material_id {
                token_refs.push(mat_id.clone());
            }
            if let Some(action_id) = &layer.effect_action_id {
                token_refs.push(action_id.clone());
            }
            attr.push(crate::visual_attribution::AttributionContribution {
                paint_order: 0,
                node_id: node_id.map(str::to_owned),
                component_id: component_id.to_owned(),
                ucm_id: comp_ucm_id.clone(),
                role: comp_role.clone(),
                state_key: state_key.to_owned(),
                layer_id: layer.id.clone(),
                anatomy_slot: layer.anatomy_slot.clone(),
                material_id: layer.material_id.clone(),
                effect_action_id: layer.effect_action_id.clone(),
                bounds_px: [
                    layer_rect.min.x,
                    layer_rect.min.y,
                    layer_rect.max.x,
                    layer_rect.max.y,
                ],
                z_order: layer.z_order,
                opacity: layer.opacity,
                token_refs,
            });
        }

        let mut lazy_path = LazyLayerPath::new(&pre.effective_contour, layer_rect, layer);
        let is_quiet = comp_ctx.emphasis == VisualEmphasis::Quiet && !is_interactive_highlight;

        // 1. Outer shadows / outer luminous glows (drawn before layer surface fill).
        let resolved_proc_shadows: Vec<doofusdock_core::ShadowSpec> = layer
            .procedural_shadow
            .as_ref()
            .map(|ps| {
                doofusdock_core::generate_layered_shadows(
                    &resources.procedural_lighting_arc,
                    ps,
                    [0.2, 0.22, 0.26],
                )
                .into_iter()
                .map(|r| doofusdock_core::ShadowSpec {
                    inset: r.inset,
                    offset_px: r.offset_px,
                    blur_px: r.blur_px,
                    spread_px: r.spread_px,
                    color: format!(
                        "#{:02X}{:02X}{:02X}{:02X}",
                        (r.color_rgba[0] * 255.0).round() as u8,
                        (r.color_rgba[1] * 255.0).round() as u8,
                        (r.color_rgba[2] * 255.0).round() as u8,
                        (r.opacity * 255.0).round() as u8,
                    ),
                })
                .collect()
            })
            .unwrap_or_default();
        for shadow in layer.shadows.iter().chain(resolved_proc_shadows.iter()) {
            if !shadow.inset && !(is_quiet && layer.blend_mode == BlendMode::Additive) {
                paint_shadow_or_glow(
                    active_painter,
                    resources,
                    &mut lazy_path,
                    pre.contour_hash,
                    layer_rect,
                    shadow,
                    layer.blend_mode,
                    if is_quiet {
                        layer.opacity * 0.55
                    } else {
                        layer.opacity
                    },
                    report.as_deref_mut(),
                )?;
            }
        }

        // 1b. Composable Photoshop-Action multi-pass effect stack.
        if let Some(action_id) = &layer.effect_action_id {
            paint_effect_action_layer(
                active_painter,
                resources,
                component_id,
                state_key,
                layer,
                &pre.effective_contour,
                pre.contour_hash,
                layer_rect,
                action_id,
                report.as_deref_mut(),
            )?;
        }

        // 2. Material surface fill (Flat, LinearGradient, RadialGradient, ProceduralPattern, Texture, Shader).
        if let Some(ref mat) = pre.material {
            if let Some(rep) = report.as_deref_mut() {
                rep.consumed_materials.insert(mat.id.clone());
            }
            paint_material_in_contour(
                active_painter,
                resources,
                component_id,
                state_key,
                &layer.id,
                layer_rect,
                &mut lazy_path,
                &pre.effective_contour,
                pre.contour_hash,
                &mat.material,
                pre.material_hash,
                mat.update_policy,
                layer.corner_radius_px,
                layer.opacity,
                layer.blend_mode,
                pre.simple_rect_eligible,
                report.as_deref_mut(),
            )?;
        }

        // 3. Direct asset layer (SVG or PNG sprite / nine-slice / tile).
        if let Some(asset_id) = &layer.asset_id {
            paint_direct_asset_layer(
                active_painter,
                resources,
                layer_rect,
                layer,
                asset_id,
                &mut lazy_path,
                report.as_deref_mut(),
            )?;
        }

        // 4. Inner shadows / inner recessed glow (drawn over surface fill).
        for shadow in layer.shadows.iter().chain(resolved_proc_shadows.iter()) {
            if shadow.inset {
                paint_shadow_or_glow(
                    active_painter,
                    resources,
                    &mut lazy_path,
                    pre.contour_hash,
                    layer_rect,
                    shadow,
                    layer.blend_mode,
                    if is_quiet {
                        layer.opacity * 0.6
                    } else {
                        layer.opacity
                    },
                    report.as_deref_mut(),
                )?;
            }
        }

        // 5. Four-edge directional borders, contour strokes, or procedural bevels.
        let suppress_outer_stroke =
            comp_ctx.parent_owns_frame && comp_rules.nested_border_suppression;
        if !suppress_outer_stroke {
            if let Some(stroke) = &layer.stroke
                && let Some(path) = lazy_path.get_or_build()?
            {
                paint_contour_stroke_lit(
                    active_painter,
                    path,
                    layer_rect,
                    stroke,
                    layer.opacity,
                    layer.blend_mode,
                    &lighting,
                    &comp_ctx.exposed_edges,
                    comp_rules.shared_edge_collapse,
                    if is_quiet {
                        VisualEmphasis::Quiet
                    } else {
                        comp_ctx.emphasis
                    },
                )?;
            }
            if let Some(border) = &layer.border {
                paint_edge_border_lit(
                    active_painter,
                    layer_rect,
                    border,
                    layer.opacity,
                    &lighting,
                    &comp_ctx.exposed_edges,
                    comp_rules.shared_edge_collapse,
                    if is_quiet {
                        VisualEmphasis::Quiet
                    } else {
                        comp_ctx.emphasis
                    },
                );
            }
            if let Some(bevel) = &layer.bevel {
                let bevel_op = if is_quiet {
                    layer.opacity * 0.55
                } else {
                    layer.opacity
                };
                paint_bevel(active_painter, layer_rect, bevel, bevel_op);
                content_offset = bevel.content_offset_px;
                if let Some(rep) = report.as_deref_mut() {
                    rep.bevel_layers_painted += 1;
                }
            }
        }

        // 6. Embedded text slot.
        if let Some(slot) = &layer.text_slot {
            paint_text_slot(active_painter, layer_rect, slot, layer.opacity);
            if let Some(rep) = report.as_deref_mut() {
                rep.text_slots_painted += 1;
            }
        }
    }

    Ok(content_offset)
}
