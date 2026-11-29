//! Unit tests for compiled theme rendering and context-aware composition.

use super::*;
use crate::raster::Rasterizer;
use crate::topology::{VisibleCorners, VisibleEdges};
use doofusdock_core::{
    AnchorEdge, BevelKind, BevelSpec, BorderOwnership, CompiledComponentSpec, CompositionRules,
    ContourSpec, ContourStrokeSpec, CornerOrnamentPolicy, FixedAnchorSpec, GraphicalLayer,
    MaterialKind, MaterialSpec, RenderingMethod, ShadowSpec, StrokeAlignment,
    THEME_IR_SCHEMA_VERSION, ThemeCompilationMode,
};
use egui::{Pos2, Rect, pos2};
use std::collections::BTreeMap;

#[test]
fn renders_compiled_bevel_button_normal_and_pressed_to_cpu_rasterizer() {
    let mut materials = BTreeMap::new();
    materials.insert(
        "mat.face".into(),
        MaterialSpec {
            id: "mat.face".into(),
            material: MaterialKind::Flat {
                color: "#C0C0C0".into(),
            },
            required_capabilities: vec!["render.style".into()],
            fallback_material_id: None,
            ..Default::default()
        },
    );
    let raised = BevelSpec {
        kind: BevelKind::DoubleRaised,
        outer_highlight: "#FFFFFF".into(),
        inner_highlight: "#DFDFDF".into(),
        inner_shadow: "#808080".into(),
        outer_shadow: "#000000".into(),
        depth_px: 2.0,
        content_offset_px: [0.0, 0.0],
    };
    let pressed = BevelSpec {
        kind: BevelKind::DoubleRecessed,
        content_offset_px: [1.0, 1.0],
        ..raised.clone()
    };
    let mut state_layers = BTreeMap::new();
    state_layers.insert(
        "pressed".into(),
        vec![GraphicalLayer {
            id: "bevel-pressed".into(),
            anatomy_slot: "bevel".into(),
            method: RenderingMethod::ProceduralBevel,
            z_order: 1,
            bevel: Some(pressed),
            state_predicates: vec!["pressed".into()],
            ..Default::default()
        }],
    );
    let mut components = BTreeMap::new();
    components.insert(
        "button".into(),
        CompiledComponentSpec {
            component_id: "button".into(),
            ucm_id: "ui.button".into(),
            role: "button".into(),
            min_size_px: [24.0, 22.0],
            padding_px: [2.0; 4],
            layers: vec![
                GraphicalLayer {
                    id: "bg".into(),
                    anatomy_slot: "background".into(),
                    method: RenderingMethod::CssStyle,
                    z_order: 0,
                    material_id: Some("mat.face".into()),
                    ..Default::default()
                },
                GraphicalLayer {
                    id: "bevel".into(),
                    anatomy_slot: "bevel".into(),
                    method: RenderingMethod::ProceduralBevel,
                    z_order: 1,
                    bevel: Some(raised),
                    ..Default::default()
                },
            ],
            state_layers,
            evidence: vec![],
            reference_bounds: None,
            ..Default::default()
        },
    );
    let ir = ThemeIr {
        schema_version: THEME_IR_SCHEMA_VERSION,
        theme_id: "test-bevel".into(),
        name: "Test Bevel".into(),
        mode: ThemeCompilationMode::FidelityFirst,
        source_sha256: "0".repeat(64),
        reference_dimensions: [64, 64],
        materials,
        components,
        ..Default::default()
    };

    let render_state = |st: Option<&str>| {
        let ctx = egui::Context::default();
        let mut offset = [0.0; 2];
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(32.0, 32.0))),
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| {
                offset = paint_compiled_component(
                    ui.painter(),
                    Rect::from_min_size(pos2(4.0, 4.0), egui::vec2(24.0, 24.0)),
                    &ir,
                    "button",
                    st,
                )
                .unwrap();
            },
        );
        let shapes = std::mem::take(&mut out.shapes);
        let jobs = ctx.tessellate(shapes, out.pixels_per_point);
        let mut raster = Rasterizer::default();
        raster.update(&out.textures_delta).unwrap();
        let mut pixels = vec![0u32; 32 * 32];
        raster.paint(&jobs, 1.0, [32, 32], &mut pixels).unwrap();
        out.textures_delta.clear();
        (pixels, offset)
    };

    let (normal_px, normal_off) = render_state(None);
    let (pressed_px, pressed_off) = render_state(Some("pressed"));
    assert_eq!(normal_off, [0.0, 0.0]);
    assert_eq!(pressed_off, [1.0, 1.0]);
    assert_ne!(
        normal_px, pressed_px,
        "pressed bevel must alter rendered edge pixels"
    );
}

fn rasterize_component_in_context(
    ir: ThemeIr,
    component_id: &str,
    state: Option<&str>,
    comp_ctx: &ComponentCompositionContext,
    rect: Rect,
    canvas_w: usize,
    canvas_h: usize,
) -> Vec<u32> {
    let mut res = CompiledThemeResources::from_in_memory(ir, BTreeMap::new(), BTreeMap::new());
    let ctx = egui::Context::default();
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(canvas_w as f32, canvas_h as f32),
            )),
            ..Default::default()
        },
        &mut |ui: &mut egui::Ui| {
            let _ = paint_compiled_component_in_context(
                ui.painter(),
                rect,
                &mut res,
                component_id,
                state,
                comp_ctx,
            );
        },
    );
    let shapes = std::mem::take(&mut out.shapes);
    let jobs = ctx.tessellate(shapes, out.pixels_per_point);
    let mut raster = Rasterizer::default();
    raster.update(&out.textures_delta).unwrap();
    let mut pixels = vec![0u32; canvas_w * canvas_h];
    raster
        .paint(&jobs, 1.0, [canvas_w, canvas_h], &mut pixels)
        .unwrap();
    out.textures_delta.clear();
    pixels
}

#[test]
fn shared_edge_collapse_skips_non_exposed_seam_stroke() {
    let mut materials = BTreeMap::new();
    materials.insert(
        "mat.dark".into(),
        MaterialSpec {
            id: "mat.dark".into(),
            material: MaterialKind::Flat {
                color: "#181A1F".into(),
            },
            required_capabilities: vec!["render.style".into()],
            ..Default::default()
        },
    );
    let mut components = BTreeMap::new();
    components.insert(
        "panel".into(),
        CompiledComponentSpec {
            component_id: "panel".into(),
            ucm_id: "ui.docking.panel".into(),
            role: "group".into(),
            min_size_px: [24.0, 24.0],
            padding_px: [2.0; 4],
            layers: vec![GraphicalLayer {
                id: "bg".into(),
                anatomy_slot: "background".into(),
                method: RenderingMethod::ProceduralGeometry,
                z_order: 0,
                material_id: Some("mat.dark".into()),
                contour: Some(ContourSpec::Rect {
                    corner_radii_px: [0.0; 4],
                }),
                stroke: Some(ContourStrokeSpec {
                    color: "#FF8833".into(),
                    width_px: 2.0,
                    alignment: StrokeAlignment::Inside,
                    gradient_stops: Vec::new(),
                    gradient_angle_deg: 0.0,
                }),
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    let ir = ThemeIr {
        schema_version: THEME_IR_SCHEMA_VERSION,
        theme_id: "seam-test".into(),
        name: "Seam Test".into(),
        mode: ThemeCompilationMode::Hybrid,
        source_sha256: "0".repeat(64),
        reference_dimensions: [32, 32],
        materials,
        components,
        composition: CompositionRules {
            shared_edge_collapse: true,
            border_ownership: BorderOwnership::SharedSeam,
            ..Default::default()
        },
        ..Default::default()
    };
    let edges = VisibleEdges {
        top: true,
        right: false,
        bottom: true,
        left: true,
    };
    let corners = VisibleCorners::ALL;
    let px = rasterize_component_in_context(
        ir,
        "panel",
        None,
        &ComponentCompositionContext::docked_panel(edges, corners),
        Rect::from_min_size(Pos2::ZERO, egui::vec2(32.0, 32.0)),
        32,
        32,
    );
    // Inside left edge (x=1, y=16) shows the copper stroke (#FF8833), while inside right edge
    // (x=30, y=16, exempt from outer 0.5px AA boundary) stays at interior fill (#181A1F).
    let interior_px = px[16 * 32 + 16];
    let channel_diff = |a: u32, b: u32| {
        ((a & 0xFF) as i32 - (b & 0xFF) as i32).abs()
            + (((a >> 8) & 0xFF) as i32 - ((b >> 8) & 0xFF) as i32).abs()
            + (((a >> 16) & 0xFF) as i32 - ((b >> 16) & 0xFF) as i32).abs()
    };
    let left_inner_diff = channel_diff(px[16 * 32 + 1], interior_px);
    let right_inner_diff = channel_diff(px[16 * 32 + 30], interior_px);
    assert!(
        left_inner_diff > 40,
        "expected exposed left edge stroke at x=1, got diff={left_inner_diff}"
    );
    assert!(
        right_inner_diff <= 4,
        "expected collapsed right seam matching interior at x=30, got diff={right_inner_diff}"
    );
}

#[test]
fn exterior_corners_only_suppresses_interior_corner_ornaments() {
    let mut components = BTreeMap::new();
    components.insert(
        "panel".into(),
        CompiledComponentSpec {
            component_id: "panel".into(),
            ucm_id: "ui.docking.panel".into(),
            role: "group".into(),
            min_size_px: [120.0, 80.0],
            padding_px: [2.0; 4],
            layers: vec![GraphicalLayer {
                id: "screw-tl".into(),
                anatomy_slot: "decorative".into(),
                method: RenderingMethod::Svg,
                z_order: 2,
                asset_id: Some("dot".into()),
                fixed_anchor: Some(FixedAnchorSpec {
                    edge: AnchorEdge::TopLeft,
                    offset_px: [4.0, 4.0],
                    size_px: [12.0, 12.0],
                }),
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    let ir = ThemeIr {
        schema_version: THEME_IR_SCHEMA_VERSION,
        theme_id: "ornament-test".into(),
        name: "Ornament Test".into(),
        mode: ThemeCompilationMode::Hybrid,
        source_sha256: "0".repeat(64),
        reference_dimensions: [140, 90],
        components,
        composition: CompositionRules {
            corner_ornament_policy: CornerOrnamentPolicy::ExteriorCornersOnly,
            ..Default::default()
        },
        ..Default::default()
    };
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='12' height='12'><rect width='12' height='12' fill='#FF5500'/></svg>";
    let render_with_corners = |exposed_tl: bool| {
        let mut assets = BTreeMap::new();
        assets.insert("dot".to_owned(), svg.to_vec());
        let mut res = CompiledThemeResources::from_in_memory(ir.clone(), assets, BTreeMap::new());
        let ctx = egui::Context::default();
        let comp_ctx = ComponentCompositionContext::docked_panel(
            VisibleEdges {
                top: exposed_tl,
                left: exposed_tl,
                right: true,
                bottom: true,
            },
            VisibleCorners {
                top_left: exposed_tl,
                top_right: true,
                bottom_right: true,
                bottom_left: true,
            },
        );
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(140.0, 90.0))),
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| {
                let _ = paint_compiled_component_in_context(
                    ui.painter(),
                    Rect::from_min_size(Pos2::ZERO, egui::vec2(140.0, 90.0)),
                    &mut res,
                    "panel",
                    None,
                    &comp_ctx,
                );
            },
        );
        let shapes = std::mem::take(&mut out.shapes);
        let jobs = ctx.tessellate(shapes, out.pixels_per_point);
        let mut raster = Rasterizer::default();
        raster.update(&out.textures_delta).unwrap();
        let mut px = vec![0u32; 140 * 90];
        raster.paint(&jobs, 1.0, [140, 90], &mut px).unwrap();
        out.textures_delta.clear();
        px
    };
    let exterior_px = render_with_corners(true);
    let interior_px = render_with_corners(false);
    assert_ne!(
        exterior_px, interior_px,
        "exterior corner should draw ornament while interior suppresses it"
    );
    let bg_px = interior_px[80 * 140 + 130];
    assert_eq!(
        interior_px[10 * 140 + 10],
        bg_px,
        "interior top-left corner must remain unpainted"
    );
}

#[test]
fn clip_to_bounds_clamps_glow_strictly_inside_rect() {
    let mut materials = BTreeMap::new();
    materials.insert(
        "mat.cyan".into(),
        MaterialSpec {
            id: "mat.cyan".into(),
            material: MaterialKind::Flat {
                color: "#1CE5D8".into(),
            },
            required_capabilities: vec!["render.style".into()],
            ..Default::default()
        },
    );
    let mut components = BTreeMap::new();
    components.insert(
        "tab".into(),
        CompiledComponentSpec {
            component_id: "tab".into(),
            ucm_id: "ui.docking.tab".into(),
            role: "tab".into(),
            min_size_px: [16.0, 16.0],
            padding_px: [2.0; 4],
            layers: vec![GraphicalLayer {
                id: "tab-bg".into(),
                anatomy_slot: "background".into(),
                method: RenderingMethod::HybridLayered,
                z_order: 0,
                material_id: Some("mat.cyan".into()),
                shadows: vec![ShadowSpec {
                    inset: false,
                    offset_px: [0.0, 0.0],
                    blur_px: 8.0,
                    spread_px: 4.0,
                    color: "#1CE5D8FF".into(),
                }],
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    let ir = ThemeIr {
        schema_version: THEME_IR_SCHEMA_VERSION,
        theme_id: "clip-test".into(),
        name: "Clip Test".into(),
        mode: ThemeCompilationMode::Hybrid,
        source_sha256: "0".repeat(64),
        reference_dimensions: [40, 40],
        materials,
        components,
        ..Default::default()
    };
    let unclipped_ctx = ComponentCompositionContext {
        clip_to_bounds: false,
        ..ComponentCompositionContext::prominent_control()
    };
    let clipped_ctx = ComponentCompositionContext {
        clip_to_bounds: true,
        ..ComponentCompositionContext::prominent_control()
    };
    let unclipped_px = rasterize_component_in_context(
        ir.clone(),
        "tab",
        None,
        &unclipped_ctx,
        Rect::from_min_size(pos2(12.0, 12.0), egui::vec2(16.0, 16.0)),
        40,
        40,
    );
    let px = rasterize_component_in_context(
        ir,
        "tab",
        None,
        &clipped_ctx,
        Rect::from_min_size(pos2(12.0, 12.0), egui::vec2(16.0, 16.0)),
        40,
        40,
    );
    // Outside component rect [12..28, 12..28], unclipped glow paints (9, 20) while clipped
    // glow stays at background clear pixel with 0px bleed.
    let bg_px = px[0];
    assert_ne!(
        unclipped_px[20 * 40 + 9],
        bg_px,
        "unclipped glow expected at (9, 20)"
    );
    assert_eq!(
        px[20 * 40 + 9],
        bg_px,
        "left glow bled past clipped component bounds"
    );
    assert_eq!(
        px[20 * 40 + 30],
        bg_px,
        "right glow bled past clipped component bounds"
    );
}

#[test]
fn quiet_emphasis_attenuates_stroke_alpha_relative_to_prominent() {
    let mut materials = BTreeMap::new();
    materials.insert(
        "mat.btn".into(),
        MaterialSpec {
            id: "mat.btn".into(),
            material: MaterialKind::Flat {
                color: "#22252B".into(),
            },
            required_capabilities: vec!["render.style".into()],
            ..Default::default()
        },
    );
    let mut components = BTreeMap::new();
    components.insert(
        "button".into(),
        CompiledComponentSpec {
            component_id: "button".into(),
            ucm_id: "ui.button".into(),
            role: "button".into(),
            min_size_px: [24.0, 20.0],
            padding_px: [2.0; 4],
            layers: vec![GraphicalLayer {
                id: "btn".into(),
                anatomy_slot: "background".into(),
                method: RenderingMethod::ProceduralGeometry,
                z_order: 0,
                material_id: Some("mat.btn".into()),
                stroke: Some(ContourStrokeSpec {
                    color: "#E09050".into(),
                    width_px: 2.0,
                    alignment: StrokeAlignment::Inside,
                    gradient_stops: Vec::new(),
                    gradient_angle_deg: 0.0,
                }),
                ..Default::default()
            }],
            ..Default::default()
        },
    );
    let ir = ThemeIr {
        schema_version: THEME_IR_SCHEMA_VERSION,
        theme_id: "emphasis-test".into(),
        name: "Emphasis Test".into(),
        mode: ThemeCompilationMode::Hybrid,
        source_sha256: "0".repeat(64),
        reference_dimensions: [32, 32],
        materials,
        components,
        ..Default::default()
    };
    let quiet_px = rasterize_component_in_context(
        ir.clone(),
        "button",
        None,
        &ComponentCompositionContext::quiet_control(),
        Rect::from_min_size(Pos2::ZERO, egui::vec2(32.0, 32.0)),
        32,
        32,
    );
    let prom_px = rasterize_component_in_context(
        ir,
        "button",
        None,
        &ComponentCompositionContext::prominent_control(),
        Rect::from_min_size(Pos2::ZERO, egui::vec2(32.0, 32.0)),
        32,
        32,
    );
    let quiet_border_r = (quiet_px[16 * 32] & 0xFF) as u8;
    let prom_border_r = (prom_px[16 * 32] & 0xFF) as u8;
    assert!(
        quiet_border_r < prom_border_r,
        "expected quiet stroke red channel ({quiet_border_r}) < prominent ({prom_border_r})"
    );
}
