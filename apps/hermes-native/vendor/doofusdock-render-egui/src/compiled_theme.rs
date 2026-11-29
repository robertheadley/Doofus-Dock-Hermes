//! Actual multi-backend runtime renderer for compiled `ThemeIr` hybrid graphical
//! layer stacks, arbitrary contours, multistop linear & radial gradients, procedural
//! textures/patterns, nine-slice & tiled PNG assets, resvg SVG layers, shadows/glows,
//! independent bevels, and validated WGSL shaders via `naga_eval` (P11.7, P11.15).
//!
//! Executes directly through `egui::Painter` so live desktop hosts and headless
//! CPU `Rasterizer` verification share one authoritative rendering path.

mod contour;
mod paint;
mod resources;
#[cfg(test)]
mod tests;

pub use resources::{CompiledThemeResources, RenderExecutionReport, ShaderExecutionBackend};

use contour::{build_contour_path, corner_ornament_allowed, resolve_layer_base_rect};
use doofusdock_core::{
    BlendMode, ContourSpec, GraphicalLayer, SurfaceElevation, ThemeIr, VisualEmphasis,
};
use doofusdock_presentation::PathBooleanOp2D;
use egui::{Rect, pos2};
use paint::{
    paint_bevel, paint_contour_stroke_lit, paint_direct_asset_layer, paint_edge_border_lit,
    paint_material_in_contour, paint_shadow_or_glow, paint_text_slot,
};
use std::collections::BTreeMap;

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
    let comp = resources
        .ir
        .components
        .get(component_id)
        .ok_or_else(|| format!("Component '{component_id}' not found in ThemeIr."))?
        .clone();
    let lighting = resources.ir.lighting.clone();
    let comp_rules = resources.ir.composition.clone();

    let mut active_layers: Vec<GraphicalLayer> = comp.layers.clone();
    if let Some(st) = state
        && let Some(overrides) = comp.state_layers.get(st)
    {
        for ov in overrides {
            if let Some(pos) = active_layers.iter().position(|l| {
                l.id == ov.id
                    || (l.anatomy_slot == ov.anatomy_slot && ov.anatomy_slot != "decorative")
            }) {
                active_layers[pos] = ov.clone();
            } else {
                active_layers.push(ov.clone());
            }
        }
    }
    active_layers.sort_by_key(|l| l.z_order);

    let scoped_painter;
    let active_painter = if comp_ctx.clip_to_bounds {
        scoped_painter = painter.with_clip_rect(rect);
        &scoped_painter
    } else {
        painter
    };

    let mut content_offset = [0.0_f32, 0.0_f32];
    let mut report = RenderExecutionReport::default();
    let is_interactive_highlight =
        matches!(state, Some("hover" | "pressed" | "selected" | "focused"));

    for layer in &active_layers {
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
        report.layers_painted += 1;

        let effective_contour = layer.contour.clone().unwrap_or(ContourSpec::Rect {
            corner_radii_px: [layer.corner_radius_px; 4],
        });
        let is_non_rect = !matches!(effective_contour, ContourSpec::Rect { .. })
            || layer.clip_contour.is_some()
            || layer.mask_contour.is_some()
            || layer.transform.is_some();
        if is_non_rect {
            report.non_rect_contours_painted += 1;
        }

        let mut path =
            build_contour_path(&effective_contour, layer_rect, layer.transform.as_ref())?;
        if let Some(clip) = &layer.clip_contour {
            let clip_path = build_contour_path(clip, layer_rect, None)?;
            path = path
                .boolean(&clip_path, PathBooleanOp2D::Intersection)
                .map_err(|e| format!("Clip boolean failed: {e}"))?;
        }
        if let Some(mask) = &layer.mask_contour {
            let mask_path = build_contour_path(mask, layer_rect, None)?;
            path = path
                .boolean(&mask_path, PathBooleanOp2D::Intersection)
                .map_err(|e| format!("Mask boolean failed: {e}"))?;
        }
        if path.contours().is_empty() {
            continue;
        }

        let is_quiet = comp_ctx.emphasis == VisualEmphasis::Quiet && !is_interactive_highlight;

        // 1. Outer shadows / outer luminous glows (drawn before layer surface fill).
        for shadow in &layer.shadows {
            if !shadow.inset && !(is_quiet && layer.blend_mode == BlendMode::Additive) {
                paint_shadow_or_glow(
                    active_painter,
                    resources,
                    &path,
                    layer_rect,
                    shadow,
                    layer.blend_mode,
                    if is_quiet {
                        layer.opacity * 0.55
                    } else {
                        layer.opacity
                    },
                    &mut report,
                );
            }
        }

        // 2. Material surface fill (Flat, LinearGradient, RadialGradient, ProceduralPattern, Texture, Shader).
        if let Some(mat_id) = &layer.material_id
            && let Some(mat) = resources.ir.materials.get(mat_id).cloned()
        {
            report.consumed_materials.insert(mat_id.clone());
            paint_material_in_contour(
                active_painter,
                resources,
                component_id,
                state.unwrap_or("normal"),
                &layer.id,
                layer_rect,
                &path,
                &effective_contour,
                &mat.material,
                mat.update_policy,
                layer.corner_radius_px,
                layer.opacity,
                layer.blend_mode,
                layer.transform.is_none()
                    && layer.clip_contour.is_none()
                    && layer.mask_contour.is_none(),
                &mut report,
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
                &path,
                &mut report,
            )?;
        }

        // 4. Inner shadows / inner recessed glow (drawn over surface fill).
        for shadow in &layer.shadows {
            if shadow.inset {
                paint_shadow_or_glow(
                    active_painter,
                    resources,
                    &path,
                    layer_rect,
                    shadow,
                    layer.blend_mode,
                    if is_quiet {
                        layer.opacity * 0.6
                    } else {
                        layer.opacity
                    },
                    &mut report,
                );
            }
        }

        // 5. Four-edge directional borders, contour strokes, or procedural bevels.
        let suppress_outer_stroke =
            comp_ctx.parent_owns_frame && comp_rules.nested_border_suppression;
        if !suppress_outer_stroke {
            if let Some(stroke) = &layer.stroke {
                paint_contour_stroke_lit(
                    active_painter,
                    &path,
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
                report.bevel_layers_painted += 1;
            }
        }

        // 6. Embedded text slot.
        if let Some(slot) = &layer.text_slot {
            paint_text_slot(active_painter, layer_rect, slot, layer.opacity);
            report.text_slots_painted += 1;
        }
    }

    Ok((content_offset, report))
}
