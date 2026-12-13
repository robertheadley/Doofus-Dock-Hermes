//! Deterministic single-file export of all canonical DoofusDock UI element
//! definitions, widget contracts, composable SDF anatomies, PBR materials,
//! lighting environments, effect steps, SDF geometry, and layout/document blocks.
//!
//! Derives directly from live workspace builders (`discover_doofusdock_capabilities`,
//! `export_doofusdock_a2ui_catalog`, `builtin_widget_anatomies`,
//! `builtin_procedural_materials`, `builtin_effect_action_presets`, and
//! `builtin_workspace_profiles`) — never maintaining a parallel catalog.

use crate::{
    AnchorEdge, BoxDisplay, ColorInterpolationSpace, ContainerModality, ContourCoordSpace,
    ContourPathCommand, ContourSpec, ControlBehaviorKind, ControlRuntimeState, DockEdge, DockError,
    EffectBlendMode, EffectStep, ErrorCode, GroupedListItem, GroupedListSection, HeightFieldKind,
    LayoutSlotKind, LayoutStrategy, LightKind, LightingEnvironment, MaskKind,
    MaterialBindingSource, MaterialBindingSpec, MaterialKind, MaterialShadingTier,
    MaterialTargetProperty, Node, NodeKind, OpticalSpec, Orientation, ProceduralMaterialSpec,
    ProceduralShadowSpec, ProceduralTextureKind, SdfNode, SdfPrimitive, SelectOption,
    SemanticBlock, SemanticInline, SemanticInlineKind, SemanticLineBreakKind, SemanticListItem,
    SemanticSourceRange, SemanticStructuredListItem, SemanticTableCell, SemanticTableCellAlignment,
    SemanticTableRow, SemanticTaskListItem, SemanticTaskState, StudioEnvironmentPreset,
    VectorCanvasPrimitive, VectorStrokeStyle, Viewport3dScenePreset, WidgetControl,
    builtin_effect_action_presets, builtin_persisted_schema_versions, builtin_procedural_materials,
    builtin_widget_anatomies, builtin_workspace_profiles,
    discover_doofusdock_a2ui_capability_library, export_doofusdock_a2ui_catalog,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Export every canonical DoofusDock UI element definition, contract, taxonomy,
/// and construction recipe into a single deterministic JSON document suitable for
/// inspection and authoring by external tools or LLMs.
pub fn export_ui_element_definitions_json() -> Result<Value, DockError> {
    let library = discover_doofusdock_a2ui_capability_library()?;
    let a2ui_catalog = export_doofusdock_a2ui_catalog()?;
    let anatomies = builtin_widget_anatomies();
    let materials = builtin_procedural_materials();
    let effect_presets = builtin_effect_action_presets();
    let widget_controls = example_widget_controls();

    let mut ucm_ui_capabilities = Vec::new();
    let mut ucm_render_capabilities = Vec::new();
    for spec in library.capabilities.values() {
        if spec.id.starts_with("ui.") {
            let widget_contract = spec
                .widget_contract()
                .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, spec.id.clone()))?;
            ucm_ui_capabilities.push(json!({
                "spec": spec,
                "widget_contract": widget_contract,
            }));
        } else if spec.id.starts_with("render.") {
            ucm_render_capabilities.push(serde_json::to_value(spec).map_err(|err| {
                DockError::new(ErrorCode::SchemaError, err.to_string(), spec.id.clone())
            })?);
        }
    }

    let workspace_profile_summaries: Vec<Value> = builtin_workspace_profiles()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "version": p.version,
                "category": p.category,
                "title_key": p.title_key,
                "region_count": p.regions.len(),
                "regions": p.regions,
                "presentation": p.presentation,
            })
        })
        .collect();

    Ok(json!({
        "metadata": {
            "schema_version": 1,
            "framework": "DoofusDock",
            "crate_version": env!("CARGO_PKG_VERSION"),
            "persisted_schema_versions": builtin_persisted_schema_versions(),
        },
        "authoring_guide": {
            "purpose": "Single-file canonical reference of DoofusDock UI element contracts, composable widget anatomies, PBR materials, lighting, effect pipelines, SDF primitives, and layout/document types.",
            "how_elements_are_built": {
                "data_driven_widgets": "WidgetAnatomySpec entries construct complete interactive controls from layered SdfNode parts + ProceduralMaterialSpec + ProceduralShadowSpec + StateDrivenTransform without per-widget Rust paint code.",
                "theme_surfaces": "ThemeIrGraphicalLayer entries compose ContourSpec geometry + MaterialKind (including ProceduralSurface & Shader) + EffectActionSpec post-processing pipelines.",
                "application_controls": "WidgetControl items inside ScreenshotCompilerIr / ApplicationIr place semantic desktop & studio controls rendered cleanly through the active theme resources.",
                "a2ui_surfaces": "A2uiComponentNode trees declare Inline, Docked, Floating, or Scratchpad agent UIs bounded strictly by the A2uiCatalog component property & event schemas."
            },
            "validation_rules": [
                "Most config structs use #[serde(deny_unknown_fields)] — only emit documented fields.",
                "ProceduralMaterialSpec requires finite floats, roughness in [0.04, 1.0], metallic/specular/opacity/transmission/anisotropy/clearcoat/iridescence in [0.0, 1.0], ior in [1.0, 3.0], thin_film_thickness_nm >= 0.0.",
                "EquirectEnvironmentMap dimensions are bounded to at most 512x256 with finite RGB texels.",
                "LiveReflectionSourceSpec dependency edges must be acyclic (no self-reflection or transitive cycles).",
                "SdfNode GPU acceleration compiles up to MAX_GPU_SDF_OPS = 64 ops; Triangle, Arc, Pie, Polygon, QuadraticBezier, and RepeatGrid use exact CPU reference fallback cleanly."
            ]
        },
        "counts": {
            "ucm_ui_capabilities": ucm_ui_capabilities.len(),
            "ucm_render_capabilities": ucm_render_capabilities.len(),
            "a2ui_catalog_components": a2ui_catalog.components.len(),
            "widget_anatomies": anatomies.len(),
            "widget_control_variants": widget_controls.len(),
            "pbr_material_presets": materials.len(),
            "effect_action_presets": effect_presets.len(),
            "effect_steps": 14,
            "effect_blend_modes": 17,
            "sdf_primitives": 16,
            "sdf_nodes": 16,
            "procedural_texture_kinds": ProceduralTextureKind::ALL.len(),
            "height_field_kinds": HeightFieldKind::ALL.len(),
            "studio_environment_presets": StudioEnvironmentPreset::ALL.len(),
            "workspace_profiles": workspace_profile_summaries.len(),
        },
        "ucm_ui_capabilities": ucm_ui_capabilities,
        "ucm_render_capabilities": ucm_render_capabilities,
        "a2ui_catalog": a2ui_catalog,
        "widget_anatomies": {
            "control_behavior_kinds": [
                ControlBehaviorKind::Button,
                ControlBehaviorKind::Toggle,
                ControlBehaviorKind::Slider,
                ControlBehaviorKind::RotaryKnob,
                ControlBehaviorKind::Gauge,
                ControlBehaviorKind::PianoKey,
                ControlBehaviorKind::RecessedDisplay,
                ControlBehaviorKind::WindowFrame,
            ],
            "example_runtime_state": ControlRuntimeState::default(),
            "builtin_anatomies": anatomies,
        },
        "widget_controls": {
            "canonical_wire_examples": widget_controls,
        },
        "pbr_materials_and_lighting": {
            "shading_tiers": [
                MaterialShadingTier::Flat,
                MaterialShadingTier::FastPbr,
                MaterialShadingTier::FullPbr,
            ],
            "light_kinds": [
                LightKind::Directional,
                LightKind::Point,
                LightKind::Spot,
                LightKind::Area,
                LightKind::Ambient,
            ],
            "studio_environment_presets": StudioEnvironmentPreset::ALL,
            "procedural_texture_kinds": ProceduralTextureKind::ALL,
            "height_field_kinds": HeightFieldKind::ALL,
            "default_lighting_environment": LightingEnvironment::default(),
            "default_procedural_shadow_spec": ProceduralShadowSpec::default(),
            "default_optical_spec": OpticalSpec::default(),
            "example_material_binding": MaterialBindingSpec {
                source: MaterialBindingSource::Hover,
                target: MaterialTargetProperty::SheenIntensity,
                min_value: 0.15,
                max_value: 0.95,
                curve_exponent: 1.0,
                respect_reduced_motion: true,
            },
            "builtin_presets": materials,
        },
        "effect_actions": {
            "blend_modes": [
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
            ],
            "step_examples": example_effect_steps(),
            "builtin_presets": effect_presets,
        },
        "sdf_and_theme_geometry": {
            "sdf_primitive_examples": example_sdf_primitives(),
            "sdf_node_examples": example_sdf_nodes(),
            "contour_spec_examples": example_contour_specs(),
            "material_kind_examples": example_material_kinds(),
        },
        "layout_and_documents": {
            "dock_node_kind_examples": [
                NodeKind::Panel {
                    panel: "console".into(),
                },
                NodeKind::Tabs {
                    active_index: 0,
                    minimized: false,
                    items: vec![Node::panel("n_console", "console")],
                },
                NodeKind::DocumentWell {
                    active_group: 0,
                    groups: vec![],
                },
                NodeKind::Split {
                    orientation: Orientation::Horizontal,
                    weights: vec![0.5, 0.5],
                    children: vec![],
                },
                NodeKind::Placeholder {
                    panel: "missing".into(),
                    title: "Placeholder".into(),
                },
                NodeKind::Extension {
                    modality: "doofusdock.grid".into(),
                    payload: "{}".into(),
                    children: vec![],
                },
            ],
            "container_modality_examples": [
                ContainerModality::Tabbed { active_index: 0 },
                ContainerModality::Split {
                    orientation: Orientation::Horizontal,
                    weights: vec![0.5, 0.5],
                },
                ContainerModality::Accordion { multiple: true },
                ContainerModality::ShadeStack,
                ContainerModality::Grid { columns: 3, gap: 8 },
                ContainerModality::Spatial,
                ContainerModality::NodeGraph,
                ContainerModality::Layered,
                ContainerModality::LayoutStrategy {
                    strategy: LayoutStrategy::MasterStack,
                    gap: 8,
                },
                ContainerModality::ScrollableColumns {
                    gap: 8,
                    width: 320,
                    minimum_width: 240,
                    maximum_width: Some(480),
                },
            ],
            "transient_presentations": [
                json!({"kind": "fullscreen", "enabled": true}),
                json!({"kind": "overlay", "modal": true}),
                json!({"kind": "drawer", "edge": DockEdge::Left, "modal": false}),
                json!({"kind": "peek", "edge": DockEdge::Bottom}),
            ],
            "layout_strategies": [
                LayoutStrategy::MasterStack,
                LayoutStrategy::BinarySpacePartition,
                LayoutStrategy::Spiral,
                LayoutStrategy::Dwindle,
                LayoutStrategy::Monocle,
                LayoutStrategy::EqualColumns,
                LayoutStrategy::EqualRows,
                LayoutStrategy::AdaptiveGrid,
            ],
            "box_display_modes": [
                BoxDisplay::Flex,
                BoxDisplay::Grid,
                BoxDisplay::Block,
                BoxDisplay::None,
            ],
            "layout_slot_kinds": [
                LayoutSlotKind::Split,
                LayoutSlotKind::Tabs,
                LayoutSlotKind::Panel,
                LayoutSlotKind::Toolbar,
                LayoutSlotKind::Statusbar,
                LayoutSlotKind::Header,
                LayoutSlotKind::Grid,
                LayoutSlotKind::Collection,
                LayoutSlotKind::ContentWell,
            ],
            "vector_canvas_primitive_examples": example_vector_primitives(),
            "viewport_3d_scene_presets": [
                Viewport3dScenePreset::StudioTurntable,
                Viewport3dScenePreset::WireframeGrid,
                Viewport3dScenePreset::BrassResonator,
                Viewport3dScenePreset::Custom,
            ],
            "semantic_block_examples": example_semantic_blocks(),
            "semantic_inline_examples": example_semantic_inlines(),
            "fixed_anchor_edges": [
                AnchorEdge::TopLeft,
                AnchorEdge::TopRight,
                AnchorEdge::BottomRight,
                AnchorEdge::BottomLeft,
                AnchorEdge::Center,
            ],
            "workspace_profiles": workspace_profile_summaries,
        },
    }))
}

fn example_widget_controls() -> Vec<WidgetControl> {
    let mut row = BTreeMap::new();
    row.insert("Track".into(), "01 - Copper Brass".into());
    row.insert("Time".into(), "03:18".into());

    vec![
        WidgetControl::TransportButton {
            id: "play_btn".into(),
            label: "Play".into(),
            binding_key: "transport.play".into(),
            action: "play".into(),
            initial_state: false,
            glyph: Some(">".into()),
            width_px: Some(36.0),
            height_px: Some(28.0),
            style_variant: Some("metallic".into()),
            accent_hex: Some("#D4A448".into()),
        },
        WidgetControl::ToggleButton {
            id: "loop_toggle".into(),
            label: "Loop".into(),
            binding_key: "transport.loop".into(),
            initial_value: true,
            active_color: Some("#42CCE0".into()),
            style_variant: None,
            glyph: None,
            width_px: Some(64.0),
        },
        WidgetControl::SliderFader {
            id: "master_gain".into(),
            label: "Gain".into(),
            binding_key: "mixer.master_gain".into(),
            orientation: "vertical".into(),
            min: 0.0,
            max: 1.0,
            step: 0.01,
            initial_value: 0.75,
            unit: "dB".into(),
            style_variant: None,
            height_px: Some(120.0),
            track_width_px: Some(10.0),
        },
        WidgetControl::Scrubber {
            id: "seek_bar".into(),
            label: "Position".into(),
            binding_key: "transport.position".into(),
            min: 0.0,
            max: 100.0,
            initial_value: 25.0,
        },
        WidgetControl::DropdownSelect {
            id: "preset_select".into(),
            label: "Preset".into(),
            binding_key: "synth.preset".into(),
            options: vec![SelectOption {
                label: "Warm Horn".into(),
                value: "warm_horn".into(),
            }],
            initial_value: "warm_horn".into(),
            width_px: Some(160.0),
        },
        WidgetControl::LedClock {
            id: "time_readout".into(),
            label: "Clock".into(),
            binding_key: "transport.elapsed".into(),
            format: "MM:SS".into(),
            initial_value: "01:42".into(),
            metadata_line: Some("48 kHz · Stereo".into()),
        },
        WidgetControl::SpectrumAnalyzer {
            id: "fft_scope".into(),
            label: "Spectrum".into(),
            binding_key: "audio.spectrum".into(),
            bands: 16,
            falloff_speed: "medium".into(),
            bar_cap_color: Some("#F2C96B".into()),
            style_variant: None,
            secondary_color: None,
            subtitle: Some("FFT".into()),
        },
        WidgetControl::OscilloscopeSpline {
            id: "osc_trace".into(),
            label: "Oscilloscope".into(),
            binding_key: "audio.waveform".into(),
            line_width_px: 2.0,
            line_color: "#42CCE0".into(),
            style_variant: None,
            secondary_color: None,
            subtitle: None,
        },
        WidgetControl::PlaylistTable {
            id: "queue_table".into(),
            label: "Queue".into(),
            binding_key: "playlist.selected".into(),
            columns: vec!["Track".into(), "Time".into()],
            initial_rows: vec![row],
            selected_index: 0,
            total_items_label: Some("1 track".into()),
            footer_status: Some("Ready".into()),
        },
        WidgetControl::TextMarquee {
            id: "now_playing".into(),
            label: "Now Playing".into(),
            binding_key: "track.title".into(),
            initial_text: "DoofusDock Brass Study".into(),
            scroll_speed_px: 20.0,
        },
        WidgetControl::Viewport3d {
            id: "bore_stage".into(),
            label: "3D Bore".into(),
            binding_key: "viz.turntable".into(),
            preset: "brass_resonator".into(),
            turntable_angle_deg: 25.0,
            background_hex: "#10141C".into(),
            accent_hex: "#D4A448".into(),
            secondary_hex: None,
            overlay_labels: vec!["440 Hz".into()],
            backdrop_asset_path: None,
            backdrop_opacity: None,
        },
        WidgetControl::SegmentedControl {
            id: "mode_tabs".into(),
            label: "Mode".into(),
            binding_key: "view.mode".into(),
            options: vec!["Synth".into(), "Scope".into()],
            selected_index: 0,
            style_variant: None,
            accent_hex: None,
        },
        WidgetControl::ChipFilter {
            id: "tag_chips".into(),
            label: "Tags".into(),
            binding_key: "filter.tags".into(),
            chips: vec!["Brass".into(), "Warm".into()],
            active_chips: vec!["Brass".into()],
            multi_select: true,
        },
        WidgetControl::SliderBar {
            id: "cutoff_bar".into(),
            label: "Cutoff".into(),
            binding_key: "filter.cutoff".into(),
            min: 20.0,
            max: 20000.0,
            initial_value: 2400.0,
            unit: "Hz".into(),
            style_variant: None,
            accent_hex: None,
            secondary_hex: None,
        },
        WidgetControl::MeterGauge {
            id: "vu_meter".into(),
            label: "Peak".into(),
            binding_key: "audio.level".into(),
            initial_value: 0.62,
            peak_value: 0.78,
            segments: 16,
            orientation: Some("horizontal".into()),
            readout_text: Some("-4.2 dB".into()),
            accent_hex: None,
            secondary_hex: None,
        },
        WidgetControl::SparklineCard {
            id: "cpu_spark".into(),
            label: "CPU Load".into(),
            binding_key: "telemetry.cpu".into(),
            title: "DSP Frame Time".into(),
            value_label: "1.4 ms".into(),
            samples: vec![0.2, 0.35, 0.28, 0.42],
            selected: false,
            group_key: None,
            accent_hex: None,
        },
        WidgetControl::PianoKeyboard {
            id: "midi_keys".into(),
            label: "Keyboard".into(),
            binding_key: "midi.note".into(),
            start_midi: 48,
            octaves: 2,
            active_notes: vec![60, 64, 67],
            show_octave_labels: true,
        },
        WidgetControl::WheelControl {
            id: "pitch_wheel".into(),
            label: "Pitch".into(),
            binding_key: "midi.pitch_bend".into(),
            initial_value: 0.5,
            spring_return: true,
            readout_text: Some("0 st".into()),
        },
        WidgetControl::GroupedList {
            id: "patch_list".into(),
            label: "Patches".into(),
            binding_key: "patch.id".into(),
            groups: vec![GroupedListSection {
                header: "Brass".into(),
                items: vec![GroupedListItem {
                    label: "French Horn".into(),
                    meta: Some("Solo".into()),
                }],
            }],
            selected_item: "French Horn".into(),
        },
        WidgetControl::ComboBox {
            id: "output_combo".into(),
            label: "Device".into(),
            binding_key: "audio.device".into(),
            options: vec!["Default WASAPI".into(), "ASIO Studio".into()],
            initial_value: "Default WASAPI".into(),
            filter_text: String::new(),
        },
    ]
}

fn example_effect_steps() -> Vec<EffectStep> {
    vec![
        EffectStep::FillLinearGradient {
            angle_deg: 135.0,
            stops: vec![(0.0, "#242A36".into()), (1.0, "#141820".into())],
            color_space: ColorInterpolationSpace::OkLab,
            opacity: 1.0,
            blend_mode: EffectBlendMode::Normal,
        },
        EffectStep::FillRadialGradient {
            center: [0.5, 0.35],
            radius: 0.65,
            stops: vec![(0.0, "#D4A448".into()), (1.0, "#3A2B12".into())],
            color_space: ColorInterpolationSpace::OkLab,
            opacity: 0.85,
            blend_mode: EffectBlendMode::Screen,
        },
        EffectStep::FillConicGradient {
            center: [0.5, 0.5],
            start_angle_deg: 0.0,
            stops: vec![
                (0.0, "#D6DBE4".into()),
                (0.5, "#3E4756".into()),
                (1.0, "#D6DBE4".into()),
            ],
            color_space: ColorInterpolationSpace::Srgb,
            opacity: 0.9,
            blend_mode: EffectBlendMode::Normal,
        },
        EffectStep::ProceduralNoise {
            pattern: "brushed_metal".into(),
            primary_color: "#9AA2AE".into(),
            secondary_color: "#606875".into(),
            angle_deg: 0.0,
            scale_px: 8.0,
            intensity: 0.3,
            blend_mode: EffectBlendMode::Overlay,
        },
        EffectStep::BevelEmboss {
            light_angle_deg: 135.0,
            depth_px: 2.0,
            softness_px: 1.5,
            highlight_color: "#FFFFFF".into(),
            shadow_color: "#000000".into(),
            highlight_opacity: 0.45,
            shadow_opacity: 0.6,
            inset: false,
        },
        EffectStep::InnerGlow {
            color: "#42CCE0".into(),
            radius_px: 6.0,
            choke: 0.25,
            opacity: 0.5,
            blend_mode: EffectBlendMode::Screen,
        },
        EffectStep::OuterGlow {
            color: "#D4A448".into(),
            radius_px: 10.0,
            spread_px: 2.0,
            intensity: 1.0,
            opacity: 0.65,
            blend_mode: EffectBlendMode::Additive,
        },
        EffectStep::DropShadow {
            offset_px: [0.0, 6.0],
            blur_px: 14.0,
            spread_px: 0.0,
            color: "#000000".into(),
            opacity: 0.55,
            inset: false,
        },
        EffectStep::DualKawaseBloom {
            threshold: 0.72,
            radius_px: 8.0,
            passes: 3,
            intensity: 0.8,
            tint: None,
            blend_mode: EffectBlendMode::Additive,
        },
        EffectStep::ContourStroke {
            color: "#D4A448".into(),
            width_px: 1.5,
            gradient_stops: vec![],
            gradient_angle_deg: 0.0,
            inset_px: 0.0,
            opacity: 1.0,
            blend_mode: EffectBlendMode::Normal,
        },
        EffectStep::ColorGrade {
            exposure: 0.05,
            contrast: 1.06,
            saturation: 1.04,
            vignette: 0.12,
        },
        EffectStep::BackdropBlur {
            radius_px: 12.0,
            saturation: 1.1,
            brightness: 1.0,
            tint: Some("#182230".into()),
            tint_opacity: 0.25,
        },
        EffectStep::OpticalRefraction {
            ior: 1.52,
            distortion_px: 14.0,
            dispersion: 0.16,
            fresnel_strength: 0.65,
            tint: Some("#DCEEFF".into()),
            tint_opacity: 0.12,
            blur_radius_px: 4.0,
        },
        EffectStep::MaskLayer {
            kind: MaskKind::Alpha,
            invert: false,
            feather_px: 1.5,
        },
    ]
}

fn example_sdf_primitives() -> Vec<SdfPrimitive> {
    vec![
        SdfPrimitive::Circle { radius: 32.0 },
        SdfPrimitive::Ellipse {
            radii: [40.0, 24.0],
        },
        SdfPrimitive::Rect {
            half_extents: [44.0, 28.0],
        },
        SdfPrimitive::RoundedRect {
            half_extents: [44.0, 28.0],
            radius: 8.0,
        },
        SdfPrimitive::IndependentRoundedRect {
            half_extents: [44.0, 28.0],
            radii: [4.0, 12.0, 4.0, 12.0],
        },
        SdfPrimitive::Squircle {
            half_extents: [40.0, 40.0],
            exponent: 4.5,
        },
        SdfPrimitive::Capsule {
            a: [-24.0, 0.0],
            b: [24.0, 0.0],
            radius: 10.0,
        },
        SdfPrimitive::Triangle {
            vertices: [[0.0, -32.0], [28.0, 24.0], [-28.0, 24.0]],
        },
        SdfPrimitive::RegularPolygon {
            radius: 32.0,
            sides: 6,
        },
        SdfPrimitive::Polygon {
            vertices: vec![[-24.0, -18.0], [26.0, -12.0], [18.0, 24.0], [-20.0, 20.0]],
        },
        SdfPrimitive::Segment {
            a: [-24.0, -12.0],
            b: [24.0, 12.0],
            thickness: 5.0,
        },
        SdfPrimitive::Ring {
            radius: 30.0,
            thickness: 4.0,
        },
        SdfPrimitive::Arc {
            radius: 30.0,
            start_angle_deg: -135.0,
            sweep_angle_deg: 270.0,
            thickness: 5.0,
        },
        SdfPrimitive::Pie {
            radius: 32.0,
            start_angle_deg: -45.0,
            sweep_angle_deg: 120.0,
        },
        SdfPrimitive::Star {
            outer_radius: 34.0,
            inner_radius: 15.0,
            points: 5,
        },
        SdfPrimitive::QuadraticBezier {
            p0: [-28.0, 16.0],
            p1: [0.0, -28.0],
            p2: [28.0, 16.0],
            thickness: 6.0,
        },
    ]
}

fn example_sdf_nodes() -> Vec<SdfNode> {
    let a = Box::new(SdfNode::Primitive(SdfPrimitive::Circle { radius: 28.0 }));
    let b = Box::new(SdfNode::Primitive(SdfPrimitive::RoundedRect {
        half_extents: [30.0, 18.0],
        radius: 6.0,
    }));
    vec![
        *a.clone(),
        SdfNode::Union {
            children: vec![*a.clone(), *b.clone()],
        },
        SdfNode::Intersection {
            children: vec![*a.clone(), *b.clone()],
        },
        SdfNode::Subtraction {
            base: a.clone(),
            cut: b.clone(),
        },
        SdfNode::Xor {
            a: a.clone(),
            b: b.clone(),
        },
        SdfNode::SmoothUnion {
            a: a.clone(),
            b: b.clone(),
            k: 6.0,
        },
        SdfNode::SmoothIntersection {
            a: a.clone(),
            b: b.clone(),
            k: 6.0,
        },
        SdfNode::SmoothSubtraction {
            base: a.clone(),
            cut: b,
            k: 6.0,
        },
        SdfNode::Onion {
            child: a.clone(),
            thickness: 3.0,
        },
        SdfNode::Offset {
            child: a.clone(),
            delta: 4.0,
        },
        SdfNode::Transform {
            child: a.clone(),
            translate: [8.0, -4.0],
            rotate_deg: 15.0,
            scale: 1.1,
        },
        SdfNode::Mirror {
            child: a.clone(),
            axis_x: true,
            axis_y: false,
        },
        SdfNode::RepeatGrid {
            child: a.clone(),
            spacing: [20.0, 20.0],
            count: [3, 2],
        },
        SdfNode::RepeatPolar {
            child: a.clone(),
            count: 8,
            radius_offset: 32.0,
        },
        SdfNode::DisplaceWave {
            child: a,
            frequency: [0.25, 0.25],
            amplitude: 1.5,
            phase: 0.0,
        },
        SdfNode::Ref {
            id: "knob_body".into(),
        },
    ]
}

fn example_contour_specs() -> Vec<ContourSpec> {
    vec![
        ContourSpec::Rect {
            corner_radii_px: [6.0; 4],
        },
        ContourSpec::ChamferedRect {
            chamfers_px: [6.0; 4],
        },
        ContourSpec::Polygon {
            space: ContourCoordSpace::Normalized,
            points: vec![[0.0, 0.0], [1.0, 0.0], [0.85, 1.0], [0.0, 1.0]],
        },
        ContourSpec::Ellipse,
        ContourSpec::VectorPath {
            space: ContourCoordSpace::Normalized,
            commands: vec![
                ContourPathCommand::MoveTo { point: [0.0, 0.5] },
                ContourPathCommand::QuadTo {
                    control: [0.5, 0.0],
                    point: [1.0, 0.5],
                },
                ContourPathCommand::LineTo { point: [1.0, 1.0] },
                ContourPathCommand::LineTo { point: [0.0, 1.0] },
                ContourPathCommand::Close,
            ],
        },
        ContourSpec::Sdf {
            tree: Box::new(SdfNode::Primitive(SdfPrimitive::Squircle {
                half_extents: [40.0, 40.0],
                exponent: 4.5,
            })),
        },
    ]
}

fn example_material_kinds() -> Vec<MaterialKind> {
    vec![
        MaterialKind::Flat {
            color: "#1B212D".into(),
        },
        MaterialKind::LinearGradient {
            angle_deg: 180.0,
            stops: vec![(0.0, "#2A313F".into()), (1.0, "#151922".into())],
        },
        MaterialKind::RadialGradient {
            center: [0.5, 0.3],
            radius: 0.75,
            stops: vec![(0.0, "#D4A448".into()), (1.0, "#181C24".into())],
        },
        MaterialKind::ProceduralPattern {
            pattern: "brushed_metal".into(),
            primary_color: "#4B5568".into(),
            secondary_color: "#2C3340".into(),
            cell_size_px: 12,
            angle_deg: 0.0,
            intensity: 0.35,
        },
        MaterialKind::Texture {
            asset_id: "panel_grain".into(),
            nearest_neighbor: false,
            tiled: true,
            nine_slice: Some([8, 8, 8, 8]),
        },
        MaterialKind::Shader {
            shader_id: "anisotropic_brass".into(),
            uniforms: BTreeMap::from([("roughness".into(), 0.34)]),
            fallback_color: "#C5983E".into(),
            wgsl_source: None,
        },
        MaterialKind::ProceduralSurface {
            preset_id: Some("brushed_brass".into()),
            spec: Box::new(ProceduralMaterialSpec::default()),
        },
    ]
}

fn example_vector_primitives() -> Vec<VectorCanvasPrimitive> {
    let base_stroke = VectorStrokeStyle::default();
    vec![
        VectorCanvasPrimitive::DashedGrid {
            cols: 8,
            rows: 4,
            stroke: VectorStrokeStyle {
                color: "#2A3242".into(),
                width_px: 1.0,
                dash_pattern_px: vec![4.0, 4.0],
                glow_radius_px: 0.0,
                glow_opacity: 0.0,
            },
        },
        VectorCanvasPrimitive::Polyline {
            points_norm: vec![[0.0, 0.8], [0.5, 0.2], [1.0, 0.5]],
            closed: false,
            stroke: VectorStrokeStyle {
                color: "#42CCE0".into(),
                width_px: 2.0,
                ..base_stroke.clone()
            },
            fill_gradient_top: None,
            fill_gradient_bottom: None,
        },
        VectorCanvasPrimitive::CubicCurve {
            p0: [0.0, 0.8],
            c1: [0.3, 0.1],
            c2: [0.7, 0.9],
            p3: [1.0, 0.2],
            subdivisions: 24,
            stroke: base_stroke,
        },
        VectorCanvasPrimitive::PhosphorTrace {
            samples_norm: vec![[0.0, 0.5], [0.5, 0.2], [1.0, 0.5]],
            core_color: "#8CEBFF".into(),
            halo_color: "#1B6B82".into(),
            core_width_px: 1.5,
            halo_width_px: 5.0,
            persistence_alpha: 0.65,
        },
    ]
}

fn example_semantic_blocks() -> Vec<SemanticBlock> {
    let range = SemanticSourceRange {
        start_byte: 0,
        end_byte: 4,
    };
    let text_inline = vec![SemanticInline {
        id: "in_0".into(),
        range: range.clone(),
        content: SemanticInlineKind::Text {
            text: "Text".into(),
        },
    }];
    vec![
        SemanticBlock::Paragraph {
            id: "b_para".into(),
            range: range.clone(),
            content: text_inline.clone(),
        },
        SemanticBlock::Heading {
            id: "b_head".into(),
            range: range.clone(),
            level: 1,
            content: text_inline.clone(),
        },
        SemanticBlock::List {
            id: "b_list".into(),
            range: range.clone(),
            ordered: false,
            items: vec![SemanticListItem {
                id: "li_0".into(),
                range: range.clone(),
                content: text_inline.clone(),
            }],
        },
        SemanticBlock::TaskList {
            id: "b_task".into(),
            range: range.clone(),
            ordered: false,
            items: vec![SemanticTaskListItem {
                id: "tl_0".into(),
                range: range.clone(),
                content: text_inline.clone(),
                task_state: Some(SemanticTaskState::Active),
            }],
        },
        SemanticBlock::StructuredList {
            id: "b_slist".into(),
            range: range.clone(),
            ordered: true,
            start: Some(1),
            tight: true,
            items: vec![SemanticStructuredListItem {
                id: "sl_0".into(),
                range: range.clone(),
                task_state: None,
                blocks: vec![SemanticBlock::Paragraph {
                    id: "sl_p".into(),
                    range: range.clone(),
                    content: text_inline.clone(),
                }],
            }],
        },
        SemanticBlock::Code {
            id: "b_code".into(),
            range: range.clone(),
            language: Some("rust".into()),
            text: "fn main() {}".into(),
        },
        SemanticBlock::Extension {
            id: "b_ext".into(),
            range: range.clone(),
            namespace: "doofus".into(),
            name: "callout".into(),
            payload: json!({"tone": "info"}),
        },
        SemanticBlock::Table {
            id: "b_tbl".into(),
            range: range.clone(),
            header: SemanticTableRow {
                id: "th_0".into(),
                range: range.clone(),
                cells: vec![SemanticTableCell {
                    id: "tc_h".into(),
                    range: range.clone(),
                    alignment: SemanticTableCellAlignment::Left,
                    content: text_inline.clone(),
                }],
            },
            rows: vec![SemanticTableRow {
                id: "tr_0".into(),
                range: range.clone(),
                cells: vec![SemanticTableCell {
                    id: "tc_0".into(),
                    range: range.clone(),
                    alignment: SemanticTableCellAlignment::Left,
                    content: text_inline.clone(),
                }],
            }],
        },
        SemanticBlock::BlockQuote {
            id: "b_quote".into(),
            range: range.clone(),
            blocks: vec![SemanticBlock::Paragraph {
                id: "bq_p".into(),
                range: range.clone(),
                content: text_inline,
            }],
        },
        SemanticBlock::ThematicBreak {
            id: "b_hr".into(),
            range,
        },
    ]
}

fn example_semantic_inlines() -> Vec<SemanticInlineKind> {
    let child = vec![SemanticInline {
        id: "in_c".into(),
        range: SemanticSourceRange {
            start_byte: 0,
            end_byte: 4,
        },
        content: SemanticInlineKind::Text {
            text: "Text".into(),
        },
    }];
    vec![
        SemanticInlineKind::Text {
            text: "Plain".into(),
        },
        SemanticInlineKind::Code {
            text: "let x = 1;".into(),
        },
        SemanticInlineKind::Link {
            destination: "https://example.org".into(),
            content: child.clone(),
        },
        SemanticInlineKind::Image {
            destination: "assets/icon.png".into(),
            title: Some("Icon".into()),
            alt: "Icon".into(),
        },
        SemanticInlineKind::Emphasis {
            content: child.clone(),
        },
        SemanticInlineKind::Strong {
            content: child.clone(),
        },
        SemanticInlineKind::Strikethrough { content: child },
        SemanticInlineKind::LineBreak {
            break_kind: SemanticLineBreakKind::Hard,
        },
        SemanticInlineKind::Extension {
            namespace: "doofus".into(),
            name: "badge".into(),
            payload: json!({"label": "New"}),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ui_definitions_export_is_deterministic_complete_and_round_trips_controls() {
        let a = export_ui_element_definitions_json().expect("first export");
        let b = export_ui_element_definitions_json().expect("second export");
        assert_eq!(a, b);

        let counts = &a["counts"];
        assert_eq!(counts["ucm_ui_capabilities"], 378);
        assert_eq!(counts["ucm_render_capabilities"], 25);
        assert_eq!(counts["widget_anatomies"], 8);
        assert_eq!(counts["widget_control_variants"], 20);
        assert_eq!(counts["pbr_material_presets"], 30);
        assert_eq!(counts["effect_steps"], 14);
        assert_eq!(counts["effect_blend_modes"], 17);
        assert_eq!(counts["sdf_primitives"], 16);
        assert_eq!(counts["sdf_nodes"], 16);

        let controls = a["widget_controls"]["canonical_wire_examples"]
            .as_array()
            .expect("widget control array");
        for ctrl in controls {
            let parsed: WidgetControl = serde_json::from_value(ctrl.clone()).expect("round-trip");
            assert!(parsed.canonical_widget_capability_id().is_some());
        }
    }
}
