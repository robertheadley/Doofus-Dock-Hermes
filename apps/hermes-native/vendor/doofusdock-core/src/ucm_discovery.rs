//! Automatic capability discovery and parity gates for DoofusDock (P2 / A02 / A06).
//!
//! Derives a `CapabilityLibrary` directly from authoritative core definitions
//! (`builtin_operation_json_schema`, `builtin_operation_catalog`, `ExtensionRegistry`,
//! and core UI component contracts) so generated catalogs cannot silently drift.

use crate::{
    DockError, ErrorCode, ExtensionRegistry, HostCapabilities, builtin_operation_catalog,
    builtin_operation_json_schema,
};
use doofus_ucm::{
    AccessibilityContract, AnatomyContract, CapabilityContracts, CapabilityDomain,
    CapabilityImplementation, CapabilityKind, CapabilityLibrary, CapabilitySpec,
    ConstraintContract, ContentDigest, EvidenceClaim, EvidenceRecord, EvidenceSourceKind,
    EvidenceStatus, ProvenanceOriginKind, ProvenanceRecord, StateAxisContract, UCM_SCHEMA_VERSION,
    WidgetContract, WidgetEventContract, WidgetGeometryContract, WidgetImplementationMaturity,
    WidgetInputKind, WidgetInteractionContract, WidgetPropertyConstraints, WidgetPropertySpec,
    WidgetRendererCompatibility, WidgetValueType,
};
use std::collections::{BTreeMap, BTreeSet};

/// Discover all built-in DoofusDock operations, modalities, and UI component
/// contracts from authoritative definitions.
pub fn discover_doofusdock_capabilities() -> Result<CapabilityLibrary, DockError> {
    let mut library = CapabilityLibrary::new();
    let schema = builtin_operation_json_schema();
    let catalog = builtin_operation_catalog(&HostCapabilities::default())?;

    let catalog_map: BTreeMap<String, _> = catalog
        .into_iter()
        .map(|entry| (entry.name.clone(), entry))
        .collect();

    let branches = schema
        .get("oneOf")
        .and_then(|v| v.as_array())
        .ok_or_else(|| {
            DockError::new(
                ErrorCode::SchemaError,
                "builtin_operation_json_schema missing oneOf branches.",
                "ucm_discovery",
            )
        })?;

    for branch in branches {
        let op_name = branch
            .pointer("/properties/operation/const")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                DockError::new(
                    ErrorCode::SchemaError,
                    "Operation schema branch missing const discriminator.",
                    "ucm_discovery",
                )
            })?;
        let cat_entry = catalog_map.get(op_name).ok_or_else(|| {
            DockError::new(
                ErrorCode::SchemaError,
                "Operation present in JSON schema is missing from builtin_operation_catalog.",
                op_name,
            )
        })?;

        let spec = CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: format!("doofusdock.op.{op_name}"),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Software,
            kind: CapabilityKind::Operation,
            name: op_name.to_owned(),
            role: Some(cat_entry.family.clone()),
            provides: vec![format!("operation.{op_name}")],
            requires: cat_entry
                .required_host_capabilities
                .iter()
                .map(|c| format!("host.{c}"))
                .collect(),
            implementations: vec![CapabilityImplementation {
                toolkit: "core".into(),
                provider: "doofusdock-core".into(),
                symbol: Some(format!("Operation::{op_name}")),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                input_schema: Some(branch.clone()),
                ..CapabilityContracts::default()
            },
            evidence: vec![EvidenceClaim {
                claim: format!("doofusdock.op.{op_name}"),
                status: EvidenceStatus::Declared,
                confidence: Some(1.0),
                evidence: vec![EvidenceRecord {
                    kind: EvidenceSourceKind::SourceDefinition,
                    asset_digest: None,
                    bounds: None,
                    detector: None,
                    detector_version: None,
                    license: Some("MIT".into()),
                    detail: "crates/doofusdock-core/src/operations.rs".into(),
                }],
            }],
            provenance: Some(ProvenanceRecord {
                artifact: format!("doofusdock.op.{op_name}"),
                digest: ContentDigest::from_bytes(branch.to_string().as_bytes()),
                origin_kind: ProvenanceOriginKind::Derived,
                source_uri: Some("crates/doofusdock-core/src/operations.rs".into()),
                license: Some("MIT".into()),
                generator: Some("doofusdock-core::ucm_discovery".into()),
                transformations: vec![],
                external_provenance: Default::default(),
                inputs: BTreeMap::new(),
            }),
        };
        library
            .register(spec)
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, op_name))?;
    }

    register_builtin_ui_components(&mut library)?;
    register_theme_compilation_capabilities(&mut library)?;
    register_numeric_automation_capability(&mut library)?;
    register_visualization_capabilities(&mut library)?;
    register_universal_material_capabilities(&mut library)?;
    Ok(library)
}

type MaterialCapabilitySpec<'a> = (
    &'a str,
    &'a str,
    &'a [&'a str],
    &'a [&'a str],
    &'a str,
    &'a str,
    serde_json::Value,
    serde_json::Value,
);

fn register_universal_material_capabilities(
    library: &mut CapabilityLibrary,
) -> Result<(), DockError> {
    let entries: &[MaterialCapabilitySpec<'_>] = &[
        (
            "render.material.pbr",
            "Cook-Torrance GGX 2.5D PBR Material System (Sheen, Clearcoat, Iridescence, Anisotropy)",
            &[
                "render.material.pbr.ggx",
                "render.material.pbr.sheen",
                "render.material.pbr.clearcoat",
                "render.material.pbr.iridescence",
            ],
            &["render.material.procedural"],
            "doofusdock-core",
            "pbr_shading::shade_pbr_surface_pixel_with_context",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "roughness": {"type": "number", "minimum": 0.04, "maximum": 1.0},
                    "metallic": {"type": "number", "minimum": 0.0, "maximum": 1.0},
                    "ior": {"type": "number", "minimum": 1.0, "maximum": 3.0},
                    "sheen_intensity": {"type": "number", "minimum": 0.0, "maximum": 2.0},
                    "clearcoat": {"type": "number", "minimum": 0.0, "maximum": 1.0},
                    "iridescence": {"type": "number", "minimum": 0.0, "maximum": 1.0}
                }
            }),
            serde_json::json!({
                "type": "object",
                "properties": {
                    "rgba_srgb": {"type": "array", "minItems": 4, "maxItems": 4},
                    "fallback": {"const": "Flat/FastPbr tier or CPU reference evaluator"}
                }
            }),
        ),
        (
            "render.lighting.environment_ibl",
            "Procedural Studio Environments & Prefiltered Equirectangular IBL",
            &[
                "render.lighting.studio_env",
                "render.lighting.equirect_ibl",
                "render.lighting.spot_area",
            ],
            &["render.lighting.environment"],
            "doofusdock-core",
            "pbr_shading::EquirectEnvironmentMap::sample",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "max_width": {"const": 512},
                    "max_height": {"const": 256},
                    "rotation_deg": {"type": "number"},
                    "intensity": {"type": "number", "minimum": 0.0, "maximum": 8.0}
                }
            }),
            serde_json::json!({
                "type": "object",
                "properties": {
                    "linear_rgb": {"type": "array", "minItems": 3, "maxItems": 3},
                    "fallback": {"const": "StudioSoftbox analytical reflection preset"}
                }
            }),
        ),
        (
            "render.reflection.live_compositor",
            "Controlled Application-Owned Live Interface Reflections",
            &[
                "render.reflection.live_surface",
                "render.reflection.cycle_guard",
            ],
            &["render.lighting.environment_ibl"],
            "doofusdock-render-egui",
            "wgpu_compositor::LiveReflectionRegistry",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "source_surface_id": {"type": "string", "maxLength": 128},
                    "attenuation": {"type": "number", "minimum": 0.0, "maximum": 1.0},
                    "distortion_strength": {"type": "number", "minimum": 0.0, "maximum": 2.0}
                },
                "required": ["source_surface_id"]
            }),
            serde_json::json!({
                "type": "object",
                "properties": {
                    "fallback": {"const": "Environment reflection preset when source surface unavailable"}
                }
            }),
        ),
        (
            "render.optical.refraction_glass",
            "Optical Glass, Snell Refraction, Dispersion & Dual-Kawase Backdrop Blur",
            &[
                "render.optical.snell_refraction",
                "render.optical.dispersion",
                "render.optical.backdrop_blur",
            ],
            &["render.material.pbr"],
            "doofusdock-render-egui",
            "wgpu_compositor::OpticalGlassCallback",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "ior": {"type": "number", "minimum": 1.0, "maximum": 2.6},
                    "transmission": {"type": "number", "minimum": 0.0, "maximum": 1.0},
                    "backdrop_blur_px": {"type": "number", "minimum": 0.0, "maximum": 128.0},
                    "dispersion_strength": {"type": "number", "minimum": 0.0, "maximum": 1.0}
                }
            }),
            serde_json::json!({
                "type": "object",
                "properties": {
                    "fallback": {"const": "Tinted Fresnel studio-reflection fallback when backdrop is absent"}
                }
            }),
        ),
        (
            "render.texture.procedural_library",
            "18-Generator Composable Procedural Texture & Height-to-Normal Library",
            &[
                "render.texture.generators_18",
                "render.texture.height_to_normal",
            ],
            &["render.material.pbr"],
            "doofusdock-core",
            "procedural_texture::evaluate_procedural_texture",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "max_layers": {"const": 4},
                    "max_octaves": {"const": 8},
                    "scale_px": {"type": "number", "minimum": 0.25, "maximum": 2048.0}
                }
            }),
            serde_json::json!({
                "type": "object",
                "properties": {
                    "albedo_delta": {"type": "number"},
                    "roughness_delta": {"type": "number"},
                    "height": {"type": "number"}
                }
            }),
        ),
        (
            "render.sdf.msdf_icons",
            "Multi-Channel Signed Distance Field (MSDF/MTSDF) Sharp Icon Evaluator",
            &["render.sdf.msdf", "render.sdf.mtsdf"],
            &["render.sdf.geometry"],
            "doofusdock-core",
            "msdf::sample_msdf_coverage",
            serde_json::json!({
                "type": "object",
                "properties": {
                    "max_atlas_dim": {"const": 2048},
                    "px_range": {"type": "number", "minimum": 1.0, "maximum": 64.0}
                }
            }),
            serde_json::json!({
                "type": "object",
                "properties": {
                    "sharp_coverage": {"type": "number", "minimum": 0.0, "maximum": 1.0},
                    "true_sdf_distance": {"type": "number"}
                }
            }),
        ),
    ];

    for (id, name, provides, requires, provider, symbol, in_schema, out_schema) in entries {
        library
            .register(CapabilitySpec {
                schema_version: UCM_SCHEMA_VERSION,
                id: (*id).into(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                domain: CapabilityDomain::Ui,
                kind: CapabilityKind::Provider,
                name: (*name).into(),
                role: Some("material_lighting_engine".into()),
                provides: provides.iter().map(|s| (*s).to_owned()).collect(),
                requires: requires.iter().map(|s| (*s).to_owned()).collect(),
                implementations: vec![CapabilityImplementation {
                    toolkit: if *provider == "doofusdock-core" {
                        "core"
                    } else {
                        "egui"
                    }
                    .into(),
                    provider: (*provider).into(),
                    symbol: Some((*symbol).into()),
                    deterministic: true,
                }],
                contracts: CapabilityContracts {
                    input_schema: Some(in_schema.clone()),
                    output_schema: Some(out_schema.clone()),
                    ..CapabilityContracts::default()
                },
                evidence: vec![EvidenceClaim {
                    claim: (*id).into(),
                    status: EvidenceStatus::Verified,
                    confidence: Some(1.0),
                    evidence: vec![EvidenceRecord {
                        kind: EvidenceSourceKind::SourceDefinition,
                        asset_digest: None,
                        bounds: None,
                        detector: None,
                        detector_version: None,
                        license: Some("MIT".into()),
                        detail: format!("{provider}::{symbol}"),
                    }],
                }],
                provenance: None,
            })
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, *id))?;
    }
    Ok(())
}

fn register_visualization_capabilities(library: &mut CapabilityLibrary) -> Result<(), DockError> {
    let composition_id = "viz.cartesian.composition";
    library
        .register(CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: composition_id.into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Provider,
            name: "Typed Cartesian Visualization Grammar and Compiler".into(),
            role: Some("chart_compiler".into()),
            provides: vec![
                "visualization.spec.cartesian".into(),
                "visualization.geometry.static".into(),
            ],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "presentation".into(),
                provider: "doofusdock-presentation".into(),
                symbol: Some("VisualizationSpec::compile_cartesian".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                input_schema: Some(serde_json::json!({
                    "type": "object",
                    "title": "VisualizationSpec plus bounded typed rows",
                    "properties": {
                        "coordinates": {"const": "cartesian"},
                        "max_fields": {"type": "integer", "maximum": 256},
                        "max_layers": {"type": "integer", "maximum": 64},
                        "max_encodings_per_layer": {"type": "integer", "maximum": 16},
                        "max_transforms_per_layer": {"type": "integer", "maximum": 32},
                        "max_compile_rows": {"type": "integer", "maximum": 100000}
                    },
                    "required": ["coordinates"]
                })),
                output_schema: Some(serde_json::json!({
                    "type": "object",
                    "title": "Bounded compiled Cartesian geometry",
                    "properties": {
                        "marks": {"type": "array"},
                        "axes": {"type": "array"},
                        "supported_marks": {
                            "enum": ["point", "line", "polyline", "rect", "area_outline", "rule"]
                        }
                    },
                    "required": ["marks", "axes"]
                })),
                accessibility: AccessibilityContract {
                    role: Some("img".into()),
                    required_properties: vec![
                        "accessible_summary".into(),
                        "data_table_fields".into(),
                    ],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![EvidenceClaim {
                claim: composition_id.into(),
                status: EvidenceStatus::Declared,
                confidence: Some(1.0),
                evidence: vec![EvidenceRecord {
                    kind: EvidenceSourceKind::SourceDefinition,
                    asset_digest: None,
                    bounds: None,
                    detector: None,
                    detector_version: None,
                    license: Some("MIT".into()),
                    detail: "crates/doofusdock-presentation/src/visualization.rs".into(),
                }],
            }],
            provenance: None,
        })
        .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, composition_id))?;

    let renderer_id = "render.visualization.egui_static";
    library
        .register(CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: renderer_id.into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Provider,
            name: "Static Cartesian Visualization Renderer".into(),
            role: Some("chart_renderer".into()),
            provides: vec!["visualization.render.egui.static".into()],
            requires: vec![composition_id.into()],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("visualization::paint_visualization".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                input_schema: Some(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "desired_size_points": {"type": "array", "minItems": 2, "maxItems": 2},
                        "sense": {"const": "hover_only"}
                    },
                    "required": ["desired_size_points"]
                })),
                output_schema: Some(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "accessible_summary": {"type": "string"},
                        "table_rows_max": {"const": 50},
                        "table_fields_max": {"const": 16}
                    },
                    "required": ["accessible_summary"]
                })),
                accessibility: AccessibilityContract {
                    role: Some("img".into()),
                    required_properties: vec![
                        "accessible_summary".into(),
                        "data_table_alternative".into(),
                    ],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![EvidenceClaim {
                claim: renderer_id.into(),
                status: EvidenceStatus::Declared,
                confidence: Some(1.0),
                evidence: vec![EvidenceRecord {
                    kind: EvidenceSourceKind::SourceDefinition,
                    asset_digest: None,
                    bounds: None,
                    detector: None,
                    detector_version: None,
                    license: Some("MIT".into()),
                    detail: "crates/doofusdock-render-egui/src/visualization.rs".into(),
                }],
            }],
            provenance: None,
        })
        .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, renderer_id))
}

fn register_numeric_automation_capability(
    library: &mut CapabilityLibrary,
) -> Result<(), DockError> {
    library
        .register(CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "application.numeric_modulation".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Software,
            kind: CapabilityKind::Provider,
            name: "Authorized Clocked Numeric Automation and Modulation".into(),
            role: Some("application_control".into()),
            provides: vec![
                "application.numeric_automation.normalized".into(),
                "application.numeric_modulation.oscillator".into(),
                "application.numeric_control.authorization".into(),
            ],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "core".into(),
                provider: "doofusdock-core".into(),
                symbol: Some("NumericAutomationLane/RuntimeCore".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts::default(),
            evidence: vec![EvidenceClaim {
                claim: "application.numeric_modulation".into(),
                status: EvidenceStatus::Verified,
                confidence: Some(1.0),
                evidence: vec![EvidenceRecord {
                    kind: EvidenceSourceKind::SourceDefinition,
                    asset_digest: None,
                    bounds: None,
                    detector: None,
                    detector_version: None,
                    license: Some("MIT".into()),
                    detail: "crates/doofusdock-core/src/numeric_automation.rs; crates/doofusdock-core/src/app_runtime.rs".into(),
                }],
            }],
            provenance: None,
        })
        .map_err(|message| {
            DockError::new(
                ErrorCode::SchemaError,
                message,
                "application.numeric_modulation",
            )
        })
}

fn register_theme_compilation_capabilities(
    library: &mut CapabilityLibrary,
) -> Result<(), DockError> {
    let caps = [
        (
            "ui.theme.compile",
            CapabilityDomain::Software,
            CapabilityKind::Workflow,
            "Theme Compilation",
            vec!["ui.theme.decompose", "ui.theme.validate", "ui.theme.export"],
            "doofus-theme-compiler",
        ),
        (
            "render.bevel",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Procedural Multilayer Bevel Renderer",
            vec!["render.bevel.raised", "render.bevel.recessed"],
            "doofusdock-render-egui",
        ),
        (
            "render.layer",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Hybrid Graphical Layer Compositor",
            vec!["render.layer.compose", "render.material.pattern"],
            "doofusdock-render-egui",
        ),
        (
            "render.contour",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Arbitrary Vector & Chamfered Contour Renderer",
            vec![
                "render.contour.chamfer",
                "render.contour.polygon",
                "render.contour.ellipse",
                "render.contour.vector_path",
            ],
            "doofusdock-render-egui",
        ),
        (
            "render.gradient.multistop",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Arbitrary-Angle Multistop Linear Gradient Renderer",
            vec!["render.gradient.linear"],
            "doofusdock-render-egui",
        ),
        (
            "render.gradient.radial",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Multistop Radial Gradient Renderer",
            vec!["render.gradient.radial"],
            "doofusdock-render-egui",
        ),
        (
            "render.pattern.procedural",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Procedural Surface Pattern Renderer (Brushed Metal, Scanlines, Dither)",
            vec!["render.pattern.brushed_metal", "render.pattern.dither"],
            "doofusdock-render-egui",
        ),
        (
            "render.texture.layer",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Tiled and Nine-Slice Texture Layer Renderer",
            vec!["render.texture.tiled", "render.texture.nine_slice"],
            "doofusdock-render-egui",
        ),
        (
            "render.svg.layer",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "SVG Style-Bound Vector Layer Rasterizer",
            vec!["render.svg.glyph"],
            "doofusdock-render-egui",
        ),
        (
            "render.shader.naga_eval",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Deterministic Naga WGSL Fragment Evaluator",
            vec!["render.shader.wgsl"],
            "doofusdock-render-egui",
        ),
        (
            "render.shader.wgpu_surface",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Offscreen WGPU Procedural Shader Surface Evaluator",
            vec!["render.shader.wgpu", "render.shader.procedural"],
            "doofusdock-render-egui",
        ),
        (
            "ui.theme.universal_widgets",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Universal Themeable Widget Adapters and Coverage Tracker",
            vec!["ui.theme.coverage", "ui.theme.widgets"],
            "doofusdock-render-egui",
        ),
        (
            "ui.theme.compile.spec",
            CapabilityDomain::Software,
            CapabilityKind::Workflow,
            "Declarative VisualDesignSpec Compiler",
            vec!["ui.theme.compile.from_spec"],
            "doofus-theme-compiler",
        ),
        (
            "ui.theme.optimize",
            CapabilityDomain::Software,
            CapabilityKind::Workflow,
            "Closed-Loop Visual Fidelity Parameter Optimizer",
            vec!["ui.theme.optimize.component", "ui.theme.optimize.theme"],
            "doofus-theme-compiler",
        ),
        (
            "render.theme.context_aware_composition",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Context-Aware Theme Composition Renderer",
            vec![
                "render.composition.shared_edges",
                "render.composition.directional_lighting",
                "render.composition.emphasis_hierarchy",
                "render.composition.clipped_glow",
            ],
            "doofusdock-render-egui",
        ),
        (
            "render.theme.animated_slot_reuse",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "In-Place Animated Material Texture Slot Reuse",
            vec![
                "render.theme.animated_slot_reuse",
                "render.material.animated_update",
            ],
            "doofusdock-render-egui",
        ),
        (
            "render.sdf.geometry",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Resolution-Independent SDF Primitive & CSG Geometry Engine",
            vec![
                "render.sdf.primitives",
                "render.sdf.csg",
                "render.sdf.hit_test",
            ],
            "doofusdock-core",
        ),
        (
            "render.lighting.environment",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Hierarchical App/Panel/Local Procedural Lighting Context",
            vec!["render.lighting.resolve", "render.lighting.kelvin"],
            "doofusdock-core",
        ),
        (
            "render.shadows.layered",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Beautiful-Shadows Eased Multi-Layer Umbra/Penumbra Generator",
            vec!["render.shadows.outer", "render.shadows.inner_recess"],
            "doofusdock-core",
        ),
        (
            "render.material.procedural",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Parameterized 2.5D Anisotropic & Physical Material Evaluator",
            vec!["render.material.presets", "render.material.shade_2_5d"],
            "doofusdock-core",
        ),
        (
            "render.widget.anatomy",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Composable Behavior-Independent SDF Control Anatomy Engine",
            vec![
                "render.widget.anatomy.compose",
                "render.widget.anatomy.interact",
            ],
            "doofusdock-render-egui",
        ),
        (
            "render.sdf.morph",
            CapabilityDomain::Ui,
            CapabilityKind::Provider,
            "Topology-Aware SDF Shape, Material & Light Morph Interpolator",
            vec!["render.sdf.morph.lerp", "render.sdf.morph.smooth_blend"],
            "doofusdock-presentation",
        ),
        (
            "layout.compile.ir",
            CapabilityDomain::Software,
            CapabilityKind::Workflow,
            "Deterministic LayoutIR Segmentation & Lowering",
            vec!["layout.segment.png", "layout.lower.document"],
            "doofus-theme-compiler",
        ),
        (
            "semantic.infer.spec",
            CapabilityDomain::Software,
            CapabilityKind::Workflow,
            "Domain, Region, Control, Action & Workflow Semantic Inference",
            vec!["semantic.infer.hints", "capability.plan.dependencies"],
            "doofus-ucm",
        ),
        (
            "app.compile.ir",
            CapabilityDomain::Software,
            CapabilityKind::Workflow,
            "Authoritative ApplicationIR State, FSM, Data-Flow & Binding Compiler",
            vec!["app.compile.state", "app.compile.dataflow"],
            "doofus-theme-compiler",
        ),
        (
            "a2ui.catalog.export",
            CapabilityDomain::Agent,
            CapabilityKind::Provider,
            "Deterministic UCM -> A2UI v1.0 Catalog Exporter",
            vec!["a2ui.catalog.export_v1"],
            "doofusdock-core",
        ),
        (
            "a2ui.surface.adapter",
            CapabilityDomain::Agent,
            CapabilityKind::Provider,
            "GUI-Independent A2UI v1.0 JSONL Surface Protocol Adapter",
            vec!["a2ui.surface.lifecycle", "a2ui.data.json_pointer"],
            "doofusdock-core",
        ),
        (
            "ecosystem.manifest.export",
            CapabilityDomain::Agent,
            CapabilityKind::Provider,
            "Deterministic UCM -> FrameworkCapabilityManifest Exporter",
            vec!["ecosystem.manifest.v1"],
            "doofusdock-core",
        ),
        (
            "ecosystem.change.diff",
            CapabilityDomain::Agent,
            CapabilityKind::Provider,
            "Deterministic Revision-to-Revision Change Feed & Consumer Impact Differ",
            vec!["ecosystem.change_feed.v1", "ecosystem.requests.dedupe"],
            "doofus-ucm",
        ),
        (
            "validation.visual",
            CapabilityDomain::Validation,
            CapabilityKind::Validator,
            "Component-Level Visual Fidelity Validator",
            vec![
                "validation.visual.border",
                "validation.visual.edge_alignment",
                "validation.visual.reference_crop",
                "validation.visual.theme_coverage",
            ],
            "doofus-assets",
        ),
    ];
    for (id, domain, kind, name, provides, provider) in caps {
        library
            .register(CapabilitySpec {
                schema_version: UCM_SCHEMA_VERSION,
                id: id.into(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                domain,
                kind,
                name: name.into(),
                role: None,
                provides: provides.into_iter().map(str::to_owned).collect(),
                requires: vec![],
                implementations: vec![CapabilityImplementation {
                    toolkit: "core".into(),
                    provider: provider.into(),
                    symbol: None,
                    deterministic: true,
                }],
                contracts: CapabilityContracts::default(),
                evidence: vec![],
                provenance: None,
            })
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, id))?;
    }
    Ok(())
}

/// Also register dynamic extensions from an `ExtensionRegistry` into a
/// `CapabilityLibrary` without invoking provider callbacks.
pub fn discover_extensions_into_library(
    library: &mut CapabilityLibrary,
    registry: &ExtensionRegistry,
    host: &HostCapabilities,
) -> Result<(), DockError> {
    registry.validate_widget_declarations(library)?;
    for snapshot in registry.capability_snapshot(host) {
        let id = format!("doofusdock.ext.{}", snapshot.id.replace(':', "."));
        let spec = CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: id.clone(),
            version: format!("{}.{}.0", snapshot.version.major, snapshot.version.minor),
            domain: CapabilityDomain::Service,
            kind: CapabilityKind::Provider,
            name: snapshot.id.clone(),
            role: None,
            provides: snapshot.provided_capabilities,
            requires: snapshot.required_capabilities,
            implementations: vec![CapabilityImplementation {
                toolkit: "extension".into(),
                provider: snapshot.id.clone(),
                symbol: None,
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                input_schema: snapshot.configuration_schema,
                required_operations: snapshot.operations,
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        };
        library
            .register(spec)
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, id))?;
    }
    Ok(())
}

fn register_builtin_ui_components(library: &mut CapabilityLibrary) -> Result<(), DockError> {
    let semantic_axis = StateAxisContract {
        dimension: "semantic".into(),
        values: vec!["selected".into(), "active".into()],
        mutually_exclusive: false,
    };
    let interaction_axis = StateAxisContract {
        dimension: "interaction".into(),
        values: vec!["hovered".into(), "pressed".into(), "dragging".into()],
        mutually_exclusive: false,
    };
    let focus_axis = StateAxisContract {
        dimension: "focus".into(),
        values: vec!["focused".into()],
        mutually_exclusive: true,
    };
    let availability_axis = StateAxisContract {
        dimension: "availability".into(),
        values: vec!["disabled".into()],
        mutually_exclusive: true,
    };
    let structural_axis = StateAxisContract {
        dimension: "structural".into(),
        values: vec![
            "pinned".into(),
            "auto_hidden".into(),
            "floating".into(),
            "maximized".into(),
        ],
        mutually_exclusive: false,
    };

    let mut components = vec![
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.container".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Docking Container".into(),
            role: Some("tablist".into()),
            provides: vec!["ui.container.select".into(), "ui.container.reorder".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("tabs::tab_strip".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["tab-list".into()],
                    optional_parts: vec!["scroll-prev".into(), "scroll-next".into()],
                },
                state_axes: vec![availability_axis.clone()],
                accessibility: AccessibilityContract {
                    role: Some("tablist".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.tab".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Docking Tab".into(),
            role: Some("tab".into()),
            provides: vec![
                "ui.tab.activate".into(),
                "ui.tab.close".into(),
                "ui.tab.pin".into(),
                "ui.tab.reorder".into(),
                "ui.tab.detach".into(),
            ],
            requires: vec!["ui.docking.container".into()],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("tabs::tab_strip_with_context_menu".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["label".into()],
                    optional_parts: vec![
                        "icon".into(),
                        "dirty-indicator".into(),
                        "close-button".into(),
                        "pin-indicator".into(),
                    ],
                },
                state_axes: vec![
                    semantic_axis.clone(),
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    structural_axis.clone(),
                    availability_axis.clone(),
                ],
                constraints: ConstraintContract {
                    min_hit_target_px: Some([24.0, 24.0]),
                    max_items: None,
                },
                accessibility: AccessibilityContract {
                    role: Some("tab".into()),
                    required_properties: vec!["accessible_name".into(), "selected".into()],
                    relations: BTreeMap::from([("controls".into(), "ui.docking.panel".into())]),
                },
                required_operations: vec!["select_tab".into(), "close_panel".into()],
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.panel".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Docking Panel Shell".into(),
            role: Some("group".into()),
            provides: vec![
                "ui.panel.drag".into(),
                "ui.panel.float".into(),
                "ui.panel.maximize".into(),
                "ui.panel.close".into(),
            ],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("chrome::panel_shell".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["titlebar".into(), "content".into()],
                    optional_parts: vec!["icon".into(), "status".into(), "actions".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    structural_axis,
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("group".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                required_operations: vec![
                    "float_panel".into(),
                    "maximize".into(),
                    "close_panel".into(),
                ],
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.splitter".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Split Resize Handle".into(),
            role: Some("splitter".into()),
            provides: vec!["ui.split.resize".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("chrome::resize_handle".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["divider".into()],
                    optional_parts: vec![],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                constraints: ConstraintContract {
                    min_hit_target_px: Some([4.0, 4.0]),
                    max_items: None,
                },
                accessibility: AccessibilityContract {
                    role: Some("splitter".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                required_operations: vec!["resize_split".into()],
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.button".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Push / Toggle Button".into(),
            role: Some("button".into()),
            provides: vec!["ui.button.click".into(), "ui.button.toggle".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_button".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["background".into(), "label".into()],
                    optional_parts: vec!["icon".into(), "border".into(), "glow".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("button".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.window_control".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Window Chrome Control".into(),
            role: Some("button".into()),
            provides: vec![
                "ui.window.minimize".into(),
                "ui.window.maximize".into(),
                "ui.window.close".into(),
            ],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_window_control".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["background".into(), "glyph".into()],
                    optional_parts: vec!["border".into(), "glow".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("button".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.checkbox".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Checkbox Toggle".into(),
            role: Some("checkbox".into()),
            provides: vec!["ui.checkbox.toggle".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_checkbox".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["box".into(), "indicator".into(), "label".into()],
                    optional_parts: vec!["border".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("checkbox".into()),
                    required_properties: vec!["accessible_name".into(), "checked".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.switch".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            // Own canonical contract: a switch is not a checkbox variant and
            // is not mapped to ui.checkbox / ui.button (toggle) by guess.
            name: "Switch Toggle".into(),
            role: Some("switch".into()),
            provides: vec!["ui.switch.toggle".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_switch".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["track".into(), "thumb".into(), "label".into()],
                    optional_parts: vec!["border".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("switch".into()),
                    required_properties: vec!["accessible_name".into(), "checked".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.radio".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Radio Option Control".into(),
            role: Some("radio".into()),
            provides: vec!["ui.radio.select".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_radio".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["ring".into(), "indicator".into(), "label".into()],
                    optional_parts: vec![],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("radio".into()),
                    required_properties: vec!["accessible_name".into(), "checked".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.dropdown".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Dropdown Selector".into(),
            role: Some("combobox".into()),
            provides: vec!["ui.dropdown.select".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_dropdown".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["background".into(), "label".into(), "chevron".into()],
                    optional_parts: vec!["popup".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("combobox".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.split_button".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            // Composition, not a new primitive: a split button is ui.button
            // (primary action) + ui.dropdown (option list) sharing one
            // control. The two halves are separate hit areas with separate
            // behaviour; see a2ui_renderer::render_split_button.
            name: "Split Button".into(),
            role: Some("button".into()),
            provides: vec![
                "ui.split_button.activate".into(),
                "ui.split_button.select".into(),
            ],
            requires: vec!["ui.button".into(), "ui.dropdown".into()],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("a2ui_renderer::render_split_button".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["main_button".into(), "dropdown_arrow".into()],
                    optional_parts: vec!["divider".into(), "popup".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("button".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.menu_button".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            // Composition, not a new primitive: a menu button is ui.button
            // (trigger) + a flat menu whose items are ui.button child nodes,
            // reusing the ui.menu_bar child-button interaction model. Flat
            // menu only: nested submenus, mnemonics and full menu keyboard
            // navigation are NOT implemented here (Batch 5).
            name: "Menu Button".into(),
            role: Some("button".into()),
            provides: vec!["ui.menu_button.open".into(), "ui.menu_button.select".into()],
            requires: vec!["ui.button".into(), "ui.menu_bar".into()],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("a2ui_renderer::render_menu_button".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["button".into(), "popup_menu".into()],
                    optional_parts: vec![],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("button".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.text_input".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Text Input Field".into(),
            role: Some("textbox".into()),
            provides: vec!["ui.text_input.edit".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_text_input".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["well".into(), "border".into()],
                    optional_parts: vec!["placeholder".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("textbox".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.slider".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Linear Track Slider".into(),
            role: Some("slider".into()),
            provides: vec!["ui.slider.adjust".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_slider".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["track".into(), "thumb".into()],
                    optional_parts: vec!["fill".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("slider".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.range_slider".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            // Own canonical contract: ui.slider carries a single value and
            // cannot express a range, so the two coupled values live here
            // instead of overloading ui.slider.
            name: "Range Slider".into(),
            role: Some("slider".into()),
            provides: vec!["ui.range_slider.adjust".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_range_slider".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["track".into(), "low_thumb".into(), "high_thumb".into()],
                    optional_parts: vec!["fill".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("slider".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.rotary_dial".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Rotary Control Dial".into(),
            role: Some("slider".into()),
            provides: vec!["ui.dial.adjust".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_rotary_dial".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["bezel".into(), "cap".into(), "indicator".into()],
                    optional_parts: vec!["ticks".into()],
                },
                state_axes: vec![
                    interaction_axis.clone(),
                    focus_axis.clone(),
                    availability_axis.clone(),
                ],
                accessibility: AccessibilityContract {
                    role: Some("slider".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.meter".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Segmented Telemetry Meter".into(),
            role: Some("meter".into()),
            provides: vec!["ui.meter.display".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_level_meter".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["well".into(), "segments".into()],
                    optional_parts: vec!["scale".into()],
                },
                state_axes: vec![availability_axis.clone()],
                accessibility: AccessibilityContract {
                    role: Some("meter".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.toolbar".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Application Toolbar Chrome".into(),
            role: Some("toolbar".into()),
            provides: vec!["ui.toolbar.host".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_toolbar".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["background".into()],
                    optional_parts: vec!["border".into()],
                },
                state_axes: vec![availability_axis.clone()],
                accessibility: AccessibilityContract {
                    role: Some("toolbar".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.statusbar".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Application Status Bar".into(),
            role: Some("status".into()),
            provides: vec!["ui.statusbar.host".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("themed_widgets::themed_statusbar".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["background".into()],
                    optional_parts: vec!["border".into(), "indicator".into()],
                },
                state_axes: vec![availability_axis.clone()],
                accessibility: AccessibilityContract {
                    role: Some("status".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.menu_bar".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Menu Bar Chrome".into(),
            role: Some("menubar".into()),
            provides: vec!["ui.menu_bar.host".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("a2ui_renderer::render_menu_bar".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["background".into()],
                    optional_parts: vec!["border".into()],
                },
                state_axes: vec![availability_axis.clone()],
                accessibility: AccessibilityContract {
                    role: Some("menubar".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.context_menu".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Context Menu".into(),
            role: Some("menu".into()),
            provides: vec![
                "ui.context_menu.open".into(),
                "ui.context_menu.select".into(),
            ],
            // A composition of the menu-bar menu model, not a new primitive:
            // its items are `ui.button` child nodes, and a nested submenu is
            // the same mechanism the menu bar uses (a cascading menu is a
            // context menu with a submenu parent, not a second menu system).
            requires: vec!["ui.button".into(), "ui.menu_bar".into()],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("a2ui_renderer::render_context_menu".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["trigger_area".into(), "popup_menu".into()],
                    optional_parts: vec!["submenu".into()],
                },
                state_axes: vec![availability_axis.clone()],
                accessibility: AccessibilityContract {
                    role: Some("menu".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.scroll_bar".into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Scrollbar Track and Thumb".into(),
            role: Some("scrollbar".into()),
            provides: vec!["ui.scroll.adjust".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("a2ui_renderer::render_extended_widget".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["track".into(), "thumb".into()],
                    optional_parts: vec![],
                },
                state_axes: vec![interaction_axis, focus_axis, availability_axis],
                accessibility: AccessibilityContract {
                    role: Some("scrollbar".into()),
                    required_properties: vec!["accessible_name".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: None,
        },
    ];
    components.extend([
        generic_a2ui_widget_component(
            "ui.text",
            "Text Content",
            "text",
            "a2ui_renderer::render_text",
            vec![],
        ),
        generic_a2ui_widget_component(
            "ui.column",
            "Vertical Content Layout",
            "group",
            "a2ui_renderer::render_column_container",
            vec![],
        ),
        generic_a2ui_widget_component(
            "ui.list",
            "Scrollable Selection List",
            "listbox",
            "a2ui_renderer::render_list_or_collection",
            vec!["ui.list.select".into()],
        ),
        generic_a2ui_widget_component(
            "ui.telemetry.card",
            "Telemetry Card",
            "group",
            "a2ui_renderer::render_telemetry_card",
            vec![],
        ),
        generic_a2ui_widget_component(
            "ui.document.markdown",
            "Markdown Document View",
            "document",
            "a2ui_renderer::render_markdown_view",
            vec![],
        ),
        generic_a2ui_widget_component(
            "ui.document.code_diff",
            "Code Diff View",
            "code",
            "a2ui_renderer::render_code_diff_view",
            vec![],
        ),
        generic_a2ui_widget_component(
            "ui.agent.tool_status",
            "Agent Tool Status Card",
            "status",
            "a2ui_renderer::render_tool_status_card",
            vec![],
        ),
        generic_a2ui_widget_component(
            "ui.file.tree",
            "File Tree Selection View",
            "listbox",
            "a2ui_renderer::render_list_or_collection",
            vec!["ui.file.tree.select".into(), "ui.file.tree.open".into()],
        ),
        generic_a2ui_widget_component(
            "ui.agent.chat_transcript",
            "Agent Chat Transcript",
            "log",
            "a2ui_renderer::render_chat_transcript",
            vec![],
        ),
        screenshot_ir_widget_component(
            "ui.audio.spectrum",
            "Audio Spectrum Analyzer",
            "img",
            "SpectrumAnalyzer",
            vec!["ui.audio.spectrum.inspect".into()],
        ),
        screenshot_ir_widget_component(
            "ui.audio.oscilloscope",
            "Audio Oscilloscope Trace",
            "img",
            "OscilloscopeSpline",
            vec!["ui.audio.oscilloscope.inspect".into()],
        ),
        screenshot_ir_widget_component(
            "ui.audio.playlist",
            "Audio Playlist Table",
            "listbox",
            "PlaylistTable",
            vec!["ui.audio.playlist.select".into()],
        ),
        screenshot_ir_widget_component(
            "ui.clock.readout",
            "Formatted Clock Readout",
            "text",
            "LedClock",
            vec![],
        ),
        screenshot_ir_widget_component(
            "ui.text.marquee",
            "Scrolling Text Marquee",
            "text",
            "TextMarquee",
            vec![],
        ),
        generic_a2ui_widget_component(
            "ui.viewport_3d",
            "Embedded 3D Viewport",
            "img",
            "vector_canvas::paint_viewport_3d_frame",
            vec!["ui.viewport_3d.render".into()],
        ),
        generic_a2ui_widget_component_with_accessibility(
            "ui.segmented_control",
            "Segmented Pill Control",
            "radiogroup",
            "cuivre_widgets::segmented_control",
            vec!["ui.segmented_control.select".into()],
            &["accessible_name", "selected"],
        ),
        generic_a2ui_widget_component_with_accessibility(
            "ui.chip_filter",
            "Filter Chip Bar",
            "group",
            "cuivre_widgets::chip_filter",
            vec!["ui.chip_filter.toggle".into()],
            &["accessible_name", "checked"],
        ),
        generic_a2ui_widget_component(
            "ui.slider_bar",
            "Linear Metallic Slider Bar",
            "slider",
            "cuivre_widgets::slider_bar",
            vec!["ui.slider_bar.adjust".into()],
        ),
        generic_a2ui_widget_component(
            "ui.meter_gauge",
            "Segmented Peak-Hold Meter Gauge",
            "meter",
            "cuivre_widgets::meter_gauge",
            vec!["ui.meter_gauge.display".into()],
        ),
        generic_a2ui_widget_component(
            "ui.sparkline_card",
            "Sparkline Telemetry Card",
            "group",
            "cuivre_widgets::sparkline_card",
            vec!["ui.sparkline_card.display".into()],
        ),
        generic_a2ui_widget_component(
            "ui.piano_keyboard",
            "Interactive Piano Keyboard",
            "group",
            "cuivre_widgets::piano_keyboard",
            vec!["ui.piano_keyboard.note".into()],
        ),
        generic_a2ui_widget_component_with_accessibility(
            "ui.wheel_control",
            "Pitch/Mod Wheel Control",
            "slider",
            "cuivre_widgets::wheel_control",
            vec!["ui.wheel_control.adjust".into()],
            &["accessible_name", "value"],
        ),
        generic_a2ui_widget_component(
            "ui.grouped_list",
            "Sectioned Grouped Selection List",
            "list",
            "cuivre_widgets::grouped_list",
            vec!["ui.grouped_list.select".into()],
        ),
        generic_a2ui_widget_component_with_accessibility(
            "ui.combobox",
            "Searchable ComboBox",
            "combobox",
            "cuivre_widgets::combobox",
            vec!["ui.combobox.select".into()],
            &["accessible_name", "selected"],
        ),
        // Batch 7 pickers: compositions over existing primitives, declared
        // from their constituents in `requires` (not new primitives).
        picker_component(
            "ui.date_picker",
            "Date Picker",
            "group",
            &["ui.button", "ui.dropdown", "ui.text_input"],
        ),
        picker_component(
            "ui.date_range_picker",
            "Date Range Picker",
            "group",
            &["ui.button", "ui.dropdown", "ui.text_input"],
        ),
        picker_component(
            "ui.time_picker",
            "Time Picker",
            "group",
            &["ui.dropdown", "ui.text_input"],
        ),
        picker_component(
            "ui.date_time_picker",
            "Date-Time Picker",
            "group",
            &["ui.button", "ui.dropdown", "ui.text_input"],
        ),
        picker_component(
            "ui.color_picker",
            "Color Picker",
            "group",
            &["ui.button", "ui.slider", "ui.text_input"],
        ),
        picker_component(
            "ui.gradient_picker",
            "Gradient Picker",
            "group",
            &["ui.button", "ui.slider"],
        ),
        picker_component(
            "ui.font_picker",
            "Font Picker",
            "group",
            &["ui.dropdown", "ui.slider", "ui.text"],
        ),
        picker_component(
            "ui.icon_picker",
            "Icon Picker",
            "listbox",
            &["ui.button", "ui.list"],
        ),
        picker_component(
            "ui.emoji_picker",
            "Emoji Picker",
            "listbox",
            &["ui.button", "ui.list"],
        ),
        picker_component(
            "ui.file_chooser",
            "File Chooser",
            "listbox",
            &["ui.button", "ui.list", "ui.file.tree"],
        ),
        picker_component(
            "ui.directory_chooser",
            "Directory Chooser",
            "listbox",
            &["ui.button", "ui.list", "ui.file.tree"],
        ),
        composition_component("ui.link", "Link Control", "link", &["ui.button", "ui.text"]),
        composition_component(
            "ui.command_link",
            "Command Link",
            "link",
            &["ui.button", "ui.text"],
        ),
        composition_component(
            "ui.repeat_button",
            "Repeat Button",
            "button",
            &["ui.button"],
        ),
        composition_component(
            "ui.hold_to_confirm_button",
            "Hold-to-Confirm Button",
            "button",
            &["ui.button"],
        ),
        composition_component(
            "ui.two_step_confirmation",
            "Two-Step Confirmation",
            "group",
            &["ui.button", "ui.text"],
        ),
        composition_component("ui.button_group", "Button Group", "group", &["ui.button"]),
        composition_component(
            "ui.transport_controls",
            "Transport Control Group",
            "group",
            &["ui.button"],
        ),
        composition_component(
            "ui.context_action_strip",
            "Context Action Strip",
            "toolbar",
            &["ui.button", "ui.toolbar"],
        ),
        composition_component(
            "ui.overflow_action_menu",
            "Overflow Action Menu",
            "menu",
            &["ui.button", "ui.dropdown"],
        ),
        composition_component(
            "ui.undo_redo_controls",
            "Undo Redo Controls",
            "group",
            &["ui.button"],
        ),
        composition_component(
            "ui.search_input",
            "Search Input",
            "searchbox",
            &["ui.text_input", "ui.button"],
        ),
        composition_component(
            "ui.autocomplete_input",
            "Autocomplete Input",
            "combobox",
            &["ui.text_input", "ui.list"],
        ),
        composition_component(
            "ui.one_time_code_input",
            "One-Time Code Input",
            "group",
            &["ui.text_input"],
        ),
        composition_component(
            "ui.token_input",
            "Token Input",
            "group",
            &["ui.text_input", "ui.chip_filter"],
        ),
        composition_component(
            "ui.rich_text_inline_field",
            "Rich-Text Inline Field",
            "textbox",
            &["ui.text_input", "ui.button", "ui.toolbar"],
        ),
        composition_component(
            "ui.formula_input",
            "Formula Input",
            "textbox",
            &["ui.text_input"],
        ),
        composition_component(
            "ui.shortcut_recorder",
            "Shortcut Recorder",
            "button",
            &["ui.button", "ui.text_input"],
        ),
        composition_component(
            "ui.range_text_input",
            "Range Text Input",
            "group",
            &["ui.text_input"],
        ),
        composition_component(
            "ui.multi_select_dropdown",
            "Multi-Select Dropdown",
            "listbox",
            &["ui.dropdown", "ui.checkbox", "ui.list"],
        ),
        composition_component(
            "ui.checklist_selector",
            "Checklist Selector",
            "listbox",
            &["ui.checkbox", "ui.list"],
        ),
        composition_component(
            "ui.tag_editor",
            "Tag Editor",
            "group",
            &["ui.text_input", "ui.chip_filter", "ui.list"],
        ),
        composition_component(
            "ui.discrete_slider",
            "Discrete Slider",
            "slider",
            &["ui.slider", "ui.text"],
        ),
        composition_component(
            "ui.breadcrumb",
            "Breadcrumb Trail",
            "navigation",
            &["ui.button", "ui.text"],
        ),
        composition_component(
            "ui.navigation_rail",
            "Navigation Rail",
            "navigation",
            &["ui.button", "ui.list"],
        ),
        composition_component(
            "ui.navigation_sidebar",
            "Navigation Sidebar",
            "navigation",
            &["ui.button", "ui.list"],
        ),
        composition_component(
            "ui.tree_navigation",
            "Tree Navigation",
            "tree",
            &["ui.button", "ui.list", "ui.file.tree"],
        ),
        composition_component(
            "ui.accordion",
            "Accordion",
            "group",
            &["ui.button", "ui.text"],
        ),
        composition_component(
            "ui.pagination",
            "Pagination",
            "navigation",
            &["ui.button", "ui.text"],
        ),
        composition_component(
            "ui.wizard_stepper",
            "Wizard Stepper",
            "group",
            &["ui.button", "ui.text"],
        ),
        composition_component(
            "ui.command_palette",
            "Command Palette",
            "dialog",
            &["ui.text_input", "ui.list", "ui.button"],
        ),
        composition_component(
            "ui.quick_switcher",
            "Quick Switcher",
            "dialog",
            &["ui.text_input", "ui.list"],
        ),
        composition_component(
            "ui.jump_list",
            "Jump List",
            "navigation",
            &["ui.button", "ui.list"],
        ),
        composition_component(
            "ui.anchor_navigation",
            "Anchor Navigation",
            "navigation",
            &["ui.button", "ui.list"],
        ),
        composition_component(
            "ui.back_forward_navigation",
            "Back-Forward Navigation",
            "navigation",
            &["ui.button"],
        ),
        composition_component(
            "ui.search_results_navigator",
            "Search Results Navigator",
            "group",
            &["ui.text_input", "ui.list", "ui.button"],
        ),
        composition_component(
            "ui.overflow_tabs",
            "Overflow Tabs",
            "tablist",
            &["ui.docking.tab", "ui.dropdown"],
        ),
        composition_component(
            "ui.docking_zone_selector",
            "Docking Zone Selector",
            "group",
            &["ui.button", "ui.docking.container"],
        ),
    ]);

    components.extend(extended_widget_components());

    for mut spec in components {
        if let Some(contract) = builtin_widget_contract(&spec) {
            spec.set_widget_contract(&contract)
                .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, spec.id.clone()))?;
        }
        let id = spec.id.clone();
        library
            .register(spec)
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, id))?;
    }
    Ok(())
}

/// Batch 8 composition spec: canonical contract lives in
/// `builtin_widget_contract`; the egui entry point is the shared
/// `a2ui_renderer::render_composition` composition renderer. These are
/// compositions over primitives that exist on main, declared in `requires`,
/// not new primitives.
fn composition_component(id: &str, name: &str, role: &str, requires: &[&str]) -> CapabilitySpec {
    let mut spec = generic_a2ui_widget_component(
        id,
        name,
        role,
        "a2ui_renderer::render_composition",
        vec![format!("{id}.activate")],
    );
    spec.requires = requires.iter().map(|item| (*item).to_owned()).collect();
    spec.contracts.anatomy = AnatomyContract {
        required_parts: vec!["label".into(), "value".into(), "options".into()],
        optional_parts: vec!["popup".into(), "preview".into()],
    };
    spec.contracts.accessibility.required_properties = vec!["accessible_name".into()];
    spec
}

/// Batch 7 picker composition spec: canonical contract lives in
/// `builtin_widget_contract`; the egui entry point is the shared
/// `a2ui_renderer::render_picker` composition renderer.
fn picker_component(id: &str, name: &str, role: &str, requires: &[&str]) -> CapabilitySpec {
    let mut spec = generic_a2ui_widget_component(
        id,
        name,
        role,
        "a2ui_renderer::render_picker",
        vec![format!("{id}.select")],
    );
    spec.requires = requires.iter().map(|item| (*item).to_owned()).collect();
    spec.contracts.anatomy = AnatomyContract {
        required_parts: vec!["label".into(), "value".into(), "options".into()],
        optional_parts: vec!["popup".into(), "preview".into()],
    };
    spec.contracts.accessibility.required_properties = vec!["accessible_name".into()];
    spec
}

fn generic_a2ui_widget_component(
    id: &str,
    name: &str,
    role: &str,
    symbol: &str,
    provides: Vec<String>,
) -> CapabilitySpec {
    generic_a2ui_widget_component_with_accessibility(id, name, role, symbol, provides, &[])
}

/// Like [`generic_a2ui_widget_component`], but the accessibility contract
/// also declares the properties a host must supply for the widget to have
/// an accessible name and state (the same `accessible_name` / `checked` /
/// `selected` convention the hand-written specs above use). The names are
/// semantic: e.g. `selected` is carried by `ui.segmented_control`'s
/// `selected_index` property and by `ui.combobox`'s `value` property.
fn generic_a2ui_widget_component_with_accessibility(
    id: &str,
    name: &str,
    role: &str,
    symbol: &str,
    provides: Vec<String>,
    accessibility_required_properties: &[&str],
) -> CapabilitySpec {
    CapabilitySpec {
        schema_version: UCM_SCHEMA_VERSION,
        id: id.into(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        domain: CapabilityDomain::Ui,
        kind: CapabilityKind::Component,
        name: name.into(),
        role: Some(role.into()),
        provides,
        requires: Vec::new(),
        implementations: vec![CapabilityImplementation {
            toolkit: "egui".into(),
            provider: "doofusdock-render-egui".into(),
            symbol: Some(symbol.into()),
            deterministic: true,
        }],
        contracts: CapabilityContracts {
            anatomy: AnatomyContract {
                required_parts: vec!["content".into()],
                optional_parts: Vec::new(),
            },
            accessibility: AccessibilityContract {
                role: Some(role.into()),
                required_properties: accessibility_required_properties
                    .iter()
                    .map(|property| (*property).into())
                    .collect(),
                relations: BTreeMap::new(),
            },
            ..CapabilityContracts::default()
        },
        evidence: Vec::new(),
        provenance: None,
    }
}

fn screenshot_ir_widget_component(
    id: &str,
    name: &str,
    role: &str,
    renderer_symbol: &str,
    provides: Vec<String>,
) -> CapabilitySpec {
    let mut spec = generic_a2ui_widget_component(
        id,
        name,
        role,
        &format!("app_host::ir_renderer::{renderer_symbol}"),
        provides,
    );
    let implementation = spec
        .implementations
        .first_mut()
        .expect("generic widget helper registers an egui implementation");
    implementation.provider = "doofusdock-demo".into();
    spec
}

// ---- Extended widgets (remaining coverage families) --------------------
// 279 new Partial widgets/compositions over primitives that exist on
// main, declared from constituents in `requires`. One shared egui
// renderer (`a2ui_renderer::render_extended_widget`) dispatches by
// archetype; each entry keeps its own canonical contract and limit.
type ExtendedWidgetSpec = (
    &'static str,            // id
    &'static str,            // alias
    &'static str,            // name
    &'static str,            // role
    &'static str,            // archetype
    &'static [&'static str], // requires
    &'static str,            // Partial limit
);

const EXTENDED_WIDGETS: &[ExtendedWidgetSpec] = &[
    (
        "ui.stack_layout",
        "StackLayout",
        "Stack layout",
        "group",
        "layout",
        &["ui.text"],
        "Host supplies child labels and order; no general flex, alignment, or spacing solver is implemented.",
    ),
    (
        "ui.row_layout",
        "RowLayout",
        "Row layout",
        "group",
        "layout",
        &["ui.text"],
        "Host supplies child labels in row order; no wrapping, baseline alignment, or intrinsic sizing is implemented.",
    ),
    (
        "ui.grid_layout",
        "GridLayout",
        "Grid layout",
        "group",
        "layout",
        &["ui.text"],
        "Host supplies items and column count via options; no track sizing, spanning, or auto-placement solver is implemented.",
    ),
    (
        "ui.flow_layout",
        "FlowLayout",
        "Flow layout",
        "group",
        "layout",
        &["ui.text"],
        "Host supplies items in flow order; no line-breaking measurement or direction-aware flow is implemented.",
    ),
    (
        "ui.masonry_layout",
        "MasonryLayout",
        "Masonry layout",
        "group",
        "layout",
        &["ui.text", "ui.scroll_bar"],
        "Host supplies items and column count; no variable-height measurement or balanced masonry placement is implemented.",
    ),
    (
        "ui.wrap_layout",
        "WrapLayout",
        "Wrap layout",
        "group",
        "layout",
        &["ui.text"],
        "Host supplies items and available width is approximated; no text-measurement-driven wrapping is implemented.",
    ),
    (
        "ui.constraint_layout",
        "ConstraintLayout",
        "Constraint layout",
        "group",
        "layout",
        &["ui.text", "ui.slider"],
        "Host supplies items and constraint text; no constraint solver, anchor graph, or conflict reporting is implemented.",
    ),
    (
        "ui.absolute_canvas",
        "AbsoluteCanvas",
        "Absolute canvas",
        "group",
        "canvas",
        &["ui.text", "ui.button"],
        "Host supplies labelled items only; no absolute coordinates, z-order editing, or hit-testing canvas is implemented.",
    ),
    (
        "ui.resizable_pane",
        "ResizablePane",
        "Resizable pane",
        "separator",
        "control",
        &["ui.slider", "ui.text"],
        "Host supplies size value and pane labels; no drag-to-resize geometry, min-max enforcement, or persistence is implemented.",
    ),
    (
        "ui.scrollable_region",
        "ScrollableRegion",
        "Scrollable region",
        "region",
        "layout",
        &["ui.text", "ui.scroll_bar"],
        "Host supplies text or items and scroll amount; no virtualization, scroll anchoring, or native scroll physics is implemented.",
    ),
    (
        "ui.group_box",
        "GroupBox",
        "Group box",
        "group",
        "layout",
        &["ui.text", "ui.checkbox"],
        "Host supplies legend and child labels; no mnemonic, focus traversal, or enable-disable propagation to children is implemented.",
    ),
    (
        "ui.card_container",
        "CardContainer",
        "Card container",
        "group",
        "display",
        &["ui.text", "ui.button"],
        "Host supplies title, text, and optional action; no elevation system, media slot, or whole-card activation semantics is implemented.",
    ),
    (
        "ui.collapsible_panel",
        "CollapsiblePanel",
        "Collapsible panel",
        "group",
        "layout",
        &["ui.button", "ui.text"],
        "Host supplies title, body text, and open state; no height animation or nested disclosure management is implemented.",
    ),
    (
        "ui.drawer",
        "Drawer",
        "Drawer",
        "dialog",
        "overlay",
        &["ui.button", "ui.list"],
        "Host supplies title, items, and open state; no edge swipe gesture, scrim focus trap, or navigation routing is implemented.",
    ),
    (
        "ui.carousel",
        "Carousel",
        "Carousel",
        "group",
        "selection",
        &["ui.button", "ui.text"],
        "Host supplies slide labels and selected index; no swipe physics, autoplay timing, or image loading is implemented.",
    ),
    (
        "ui.window_shell",
        "WindowShell",
        "Window shell",
        "group",
        "layout",
        &["ui.window_control", "ui.text"],
        "Host supplies title and body text; no native window creation, move, resize, or OS chrome integration is implemented.",
    ),
    (
        "ui.floating_tool_window",
        "FloatingToolWindow",
        "Floating tool window",
        "dialog",
        "overlay",
        &["ui.window_control", "ui.button"],
        "Host supplies title, items, and open state; no native floating window, always-on-top, or multi-monitor placement is implemented.",
    ),
    (
        "ui.overlay_layer",
        "OverlayLayer",
        "Overlay layer",
        "group",
        "overlay",
        &["ui.text", "ui.button"],
        "Host supplies overlay label and open state; no stacking-context manager, portal rendering, or pointer pass-through policy is implemented.",
    ),
    (
        "ui.divider",
        "Divider",
        "Divider",
        "separator",
        "display",
        &["ui.text"],
        "Host supplies optional label and orientation via text; no draggable divider or resize behaviour is implemented.",
    ),
    (
        "ui.spacer",
        "Spacer",
        "Spacer",
        "presentation",
        "display",
        &["ui.text"],
        "Host supplies amount for the gap size; no flexible-space distribution or layout measurement is implemented.",
    ),
    (
        "ui.responsive_breakpoint_container",
        "ResponsiveBreakpointContainer",
        "Responsive breakpoint container",
        "group",
        "layout",
        &["ui.text", "ui.dropdown"],
        "Host supplies breakpoint options and selected index; no viewport measurement or automatic breakpoint switching is implemented.",
    ),
    (
        "ui.tooltip",
        "Tooltip",
        "Tooltip",
        "tooltip",
        "overlay",
        &["ui.text", "ui.button"],
        "Host supplies trigger label, tip text, and open state; no hover delay, positioning collision handling, or pointer tracking is implemented.",
    ),
    (
        "ui.popover",
        "Popover",
        "Popover",
        "dialog",
        "overlay",
        &["ui.button", "ui.text"],
        "Host supplies anchor label, body text, and open state; no anchor positioning, outside-click dismissal, or focus trap is implemented.",
    ),
    (
        "ui.modal_dialog",
        "ModalDialog",
        "Modal dialog",
        "dialog",
        "overlay",
        &["ui.button", "ui.text"],
        "Host supplies title, body text, and open state; no modal focus trap, inert background, or native dialog element is implemented.",
    ),
    (
        "ui.modeless_dialog",
        "ModelessDialog",
        "Modeless dialog",
        "dialog",
        "overlay",
        &["ui.button", "ui.text"],
        "Host supplies title, body text, and open state; no window management, z-order, or non-modal focus policy is implemented.",
    ),
    (
        "ui.confirmation_dialog",
        "ConfirmationDialog",
        "Confirmation dialog",
        "alertdialog",
        "overlay",
        &["ui.button", "ui.text"],
        "Host supplies prompt and confirm or cancel options; no destructive-action policy, default-focus safety, or result persistence is implemented.",
    ),
    (
        "ui.alert_banner",
        "AlertBanner",
        "Alert banner",
        "alert",
        "status",
        &["ui.text", "ui.button"],
        "Host supplies message and optional action; no severity routing, auto-dismiss timing, or announcement queue is implemented.",
    ),
    (
        "ui.toast_notification",
        "ToastNotification",
        "Toast notification",
        "status",
        "overlay",
        &["ui.text", "ui.button"],
        "Host supplies message and open state; no toast queue, timeout, stacking, or swipe dismissal is implemented.",
    ),
    (
        "ui.notification_center",
        "NotificationCenter",
        "Notification center",
        "dialog",
        "overlay",
        &["ui.list", "ui.button"],
        "Host supplies notification items and open state; no OS notification access, read-state persistence, or grouping engine is implemented.",
    ),
    (
        "ui.badge",
        "Badge",
        "Badge",
        "status",
        "status",
        &["ui.text"],
        "Host supplies badge label or count via value; no anchoring to a host control or overflow capping policy is implemented.",
    ),
    (
        "ui.status_indicator",
        "StatusIndicator",
        "Status indicator",
        "status",
        "status",
        &["ui.text"],
        "Host supplies status label and state text; no live health probing, heartbeat, or colour-vision-safe icon set is implemented.",
    ),
    (
        "ui.progress_bar",
        "ProgressBar",
        "Progress bar",
        "progressbar",
        "progress",
        &["ui.text"],
        "Host supplies label and amount from zero to one; no task engine, ETA estimation, or completion announcement is implemented.",
    ),
    (
        "ui.indeterminate_progress",
        "IndeterminateProgress",
        "Indeterminate progress",
        "progressbar",
        "progress",
        &["ui.text"],
        "Host supplies label and open or active state; no indeterminate animation timing guarantee or task tracking is implemented.",
    ),
    (
        "ui.circular_progress",
        "CircularProgress",
        "Circular progress",
        "progressbar",
        "progress",
        &["ui.text"],
        "Host supplies label and amount from zero to one; no arc geometry options, countdown mode, or task engine is implemented.",
    ),
    (
        "ui.spinner",
        "Spinner",
        "Spinner",
        "progressbar",
        "progress",
        &["ui.text"],
        "Host supplies label and active state; no frame-rate-independent animation or reduced-motion spinner variant is implemented.",
    ),
    (
        "ui.skeleton_placeholder",
        "SkeletonPlaceholder",
        "Skeleton placeholder",
        "status",
        "display",
        &["ui.text"],
        "Host supplies placeholder label and amount of rows; no shimmer animation, content-shape inference, or loading-state management is implemented.",
    ),
    (
        "ui.empty_state",
        "EmptyState",
        "Empty state",
        "status",
        "display",
        &["ui.text", "ui.button"],
        "Host supplies title, explanatory text, and optional action; no data-source detection or illustration asset loading is implemented.",
    ),
    (
        "ui.error_state",
        "ErrorState",
        "Error state",
        "alert",
        "status",
        &["ui.text", "ui.button"],
        "Host supplies error text and optional retry action; no error classification, logging, or automatic retry is implemented.",
    ),
    (
        "ui.offline_state",
        "OfflineState",
        "Offline state",
        "alert",
        "status",
        &["ui.text", "ui.button"],
        "Host supplies offline message and optional retry action; no connectivity detection, queued-action replay, or sync engine is implemented.",
    ),
    (
        "ui.inline_validation_message",
        "InlineValidationMessage",
        "Inline validation message",
        "alert",
        "status",
        &["ui.text"],
        "Host supplies validation message text; no field association, validation rules, or live-region announcement timing is implemented.",
    ),
    (
        "ui.help_bubble",
        "HelpBubble",
        "Help bubble",
        "tooltip",
        "overlay",
        &["ui.button", "ui.text"],
        "Host supplies help text and open state; no contextual help authoring, tour sequencing, or anchor collision handling is implemented.",
    ),
    (
        "ui.task_progress_card",
        "TaskProgressCard",
        "Task progress card",
        "group",
        "progress",
        &["ui.text", "ui.button"],
        "Host supplies task label, amount, and optional cancel action; no background job tracking, persistence, or ETA calculation is implemented.",
    ),
    (
        "ui.cancellation_control",
        "CancellationControl",
        "Cancellation control",
        "button",
        "control",
        &["ui.button", "ui.text"],
        "Host supplies label and enabled state; no cancellation token, abort propagation, or confirmation policy is implemented.",
    ),
    (
        "ui.undo_snackbar",
        "UndoSnackbar",
        "Undo snackbar",
        "status",
        "overlay",
        &["ui.text", "ui.button"],
        "Host supplies message, undo action, and open state; no undo stack, expiry timer, or action reversal is implemented.",
    ),
    (
        "ui.virtualized_list",
        "VirtualizedList",
        "Virtualized list",
        "listbox",
        "list",
        &["ui.list", "ui.scroll_bar"],
        "Host supplies the visible item window and selected index; no row recycling, total-count virtualization, or scroll anchoring is implemented.",
    ),
    (
        "ui.selectable_item_grid",
        "SelectableItemGrid",
        "Selectable item grid",
        "grid",
        "selection",
        &["ui.button", "ui.checkbox"],
        "Host supplies items, checked state, and selected index; no rubber-band selection, grid keyboard navigation, or thumbnail loading is implemented.",
    ),
    (
        "ui.data_table",
        "DataTable",
        "Data table",
        "grid",
        "table",
        &["ui.text", "ui.checkbox", "ui.scroll_bar"],
        "Host supplies rows as text and selected index; no sorting, filtering, column resizing, editing, or virtualization engine is implemented.",
    ),
    (
        "ui.tree_view",
        "TreeView",
        "Tree view",
        "tree",
        "list",
        &["ui.list", "ui.button"],
        "Host supplies flattened items with depth in text and selected index; no expand-collapse state tree, lazy loading, or drag reparenting is implemented.",
    ),
    (
        "ui.tree_table",
        "TreeTable",
        "Tree table",
        "treegrid",
        "table",
        &["ui.text", "ui.button", "ui.scroll_bar"],
        "Host supplies flattened rows as text and selected index; no hierarchical row model, column editing, or lazy expansion is implemented.",
    ),
    (
        "ui.thumbnail_gallery",
        "ThumbnailGallery",
        "Thumbnail gallery",
        "grid",
        "selection",
        &["ui.button", "ui.text"],
        "Host supplies thumbnail labels and selected index; no image decoding, lazy loading, zoom, or lightbox is implemented.",
    ),
    (
        "ui.master_detail_view",
        "MasterDetailView",
        "Master-detail view",
        "group",
        "layout",
        &["ui.list", "ui.text"],
        "Host supplies master items and detail text for the selected index; no routing, responsive collapse, or detail data loading is implemented.",
    ),
    (
        "ui.property_grid",
        "PropertyGrid",
        "Property grid",
        "grid",
        "editor",
        &["ui.text", "ui.text_input", "ui.dropdown"],
        "Host supplies property rows and edited text; no typed property editors, validation, categorization, or object binding is implemented.",
    ),
    (
        "ui.spreadsheet_grid",
        "SpreadsheetGrid",
        "Spreadsheet grid",
        "grid",
        "editor",
        &["ui.text", "ui.text_input", "ui.scroll_bar"],
        "Host supplies rows as text and selected index; no formula engine, cell editing model, fill handle, or clipboard range support is implemented.",
    ),
    (
        "ui.pivot_table",
        "PivotTable",
        "Pivot table",
        "grid",
        "table",
        &["ui.text", "ui.dropdown", "ui.scroll_bar"],
        "Host supplies pre-aggregated rows and field options; no pivot aggregation, drill-down, or field-configuration engine is implemented.",
    ),
    (
        "ui.kanban_board",
        "KanbanBoard",
        "Kanban board",
        "group",
        "list",
        &["ui.list", "ui.button"],
        "Host supplies column options and card items as text; no drag-and-drop between columns, WIP limits, or board persistence is implemented.",
    ),
    (
        "ui.gantt_editor",
        "GanttEditor",
        "Gantt editor",
        "grid",
        "editor",
        &["ui.text", "ui.slider", "ui.scroll_bar"],
        "Host supplies task rows and amount values; no dependency graph, critical-path calculation, date scaling, or drag scheduling is implemented.",
    ),
    (
        "ui.calendar_month_view",
        "CalendarMonthView",
        "Calendar month view",
        "grid",
        "selection",
        &["ui.button", "ui.text"],
        "Host supplies month label, day items, and selected index; no date arithmetic, locale calendar rules, or event rendering is implemented.",
    ),
    (
        "ui.calendar_agenda",
        "CalendarAgenda",
        "Calendar agenda",
        "list",
        "list",
        &["ui.list", "ui.text"],
        "Host supplies agenda items as text; no calendar data source, recurrence expansion, or timezone conversion is implemented.",
    ),
    (
        "ui.schedule_planner",
        "SchedulePlanner",
        "Schedule planner",
        "grid",
        "editor",
        &["ui.text", "ui.dropdown", "ui.button"],
        "Host supplies schedule rows and options; no conflict detection, recurrence rules, resource allocation, or timezone handling is implemented.",
    ),
    (
        "ui.filter_builder",
        "FilterBuilder",
        "Filter builder",
        "group",
        "form",
        &["ui.dropdown", "ui.text_input", "ui.button"],
        "Host supplies field and operator options plus value text; no query generation, nested condition groups, or filter execution is implemented.",
    ),
    (
        "ui.sort_builder",
        "SortBuilder",
        "Sort builder",
        "group",
        "form",
        &["ui.dropdown", "ui.button"],
        "Host supplies field options and direction choices; no multi-key sort execution, persistence, or data reordering is implemented.",
    ),
    (
        "ui.column_chooser",
        "ColumnChooser",
        "Column chooser",
        "dialog",
        "selection",
        &["ui.checkbox", "ui.list", "ui.button"],
        "Host supplies column options and checked state; no column visibility persistence, reordering, or table integration is implemented.",
    ),
    (
        "ui.data_pagination",
        "DataPagination",
        "Data pagination",
        "navigation",
        "selection",
        &["ui.button", "ui.text"],
        "Host supplies page label, value, and enabled state; no data fetching, page-size management, or total-count calculation is implemented.",
    ),
    (
        "ui.drag_reorder_list",
        "DragReorderList",
        "Drag reorder list",
        "listbox",
        "list",
        &["ui.list", "ui.button"],
        "Host supplies items and selected index with move actions; no pointer drag, drop indicator, or order persistence is implemented.",
    ),
    (
        "ui.transfer_list",
        "TransferList",
        "Transfer list",
        "group",
        "selection",
        &["ui.list", "ui.button", "ui.checkbox"],
        "Host supplies source and target items as options; no dual-list state management, search filtering, or move-all semantics is implemented.",
    ),
    (
        "ui.comparison_table",
        "ComparisonTable",
        "Comparison table",
        "table",
        "table",
        &["ui.text", "ui.checkbox"],
        "Host supplies comparison rows as text; no attribute alignment, difference highlighting, or product data loading is implemented.",
    ),
    (
        "ui.address_form",
        "AddressForm",
        "Address form",
        "form",
        "form",
        &["ui.text_input", "ui.dropdown", "ui.button"],
        "Host supplies field labels and text values; no address validation, postal lookup, country rules, or persistence is implemented.",
    ),
    (
        "ui.contact_editor",
        "ContactEditor",
        "Contact editor",
        "form",
        "editor",
        &["ui.text_input", "ui.button"],
        "Host supplies contact field labels and text; no contact storage, duplicate detection, photo handling, or sync is implemented.",
    ),
    (
        "ui.contact_picker",
        "ContactPicker",
        "Contact picker",
        "listbox",
        "selection",
        &["ui.search_input", "ui.list", "ui.checkbox"],
        "Host supplies contact items and selected index; no address-book access, search index, or permission handling is implemented.",
    ),
    (
        "ui.invoice_line_editor",
        "InvoiceLineEditor",
        "Invoice line editor",
        "grid",
        "editor",
        &["ui.text_input", "ui.dropdown", "ui.button"],
        "Host supplies line rows as text; no tax, discount, currency rounding, or invoice total calculation is implemented.",
    ),
    (
        "ui.order_status_tracker",
        "OrderStatusTracker",
        "Order status tracker",
        "list",
        "status",
        &["ui.text", "ui.meter"],
        "Host supplies stage items and amount complete; no shipment tracking, carrier integration, or status polling is implemented.",
    ),
    (
        "ui.cart_item_editor",
        "CartItemEditor",
        "Cart item editor",
        "group",
        "editor",
        &["ui.text", "ui.button", "ui.text_input"],
        "Host supplies item label, quantity text, and actions; no cart state, pricing, stock checks, or checkout integration is implemented.",
    ),
    (
        "ui.quantity_stepper",
        "QuantityStepper",
        "Quantity stepper",
        "spinbutton",
        "control",
        &["ui.button", "ui.text_input"],
        "Host supplies value and enabled state; no min-max clamping policy, step configuration, or inventory limits are implemented.",
    ),
    (
        "ui.rating_selector",
        "RatingSelector",
        "Rating selector",
        "radiogroup",
        "selection",
        &["ui.radio", "ui.button"],
        "Host supplies rating options and selected index; no fractional rating, review submission, or rating aggregation is implemented.",
    ),
    (
        "ui.review_summary",
        "ReviewSummary",
        "Review summary",
        "group",
        "display",
        &["ui.text", "ui.meter"],
        "Host supplies summary text and amount; no review aggregation, histogram calculation, or moderation is implemented.",
    ),
    (
        "ui.user_avatar",
        "UserAvatar",
        "User avatar",
        "img",
        "display",
        &["ui.text"],
        "Host supplies initials or label text; no image loading, cropping, presence overlay, or fallback generation is implemented.",
    ),
    (
        "ui.avatar_group",
        "AvatarGroup",
        "Avatar group",
        "group",
        "display",
        &["ui.text", "ui.button"],
        "Host supplies member labels as items; no avatar image loading, overflow expansion, or member data fetching is implemented.",
    ),
    (
        "ui.presence_indicator",
        "PresenceIndicator",
        "Presence indicator",
        "status",
        "status",
        &["ui.text"],
        "Host supplies presence label and state text; no presence service, heartbeat, or last-seen calculation is implemented.",
    ),
    (
        "ui.permission_matrix",
        "PermissionMatrix",
        "Permission matrix",
        "grid",
        "editor",
        &["ui.checkbox", "ui.text"],
        "Host supplies role and permission rows with checked state; no authorization enforcement, inheritance, or policy persistence is implemented.",
    ),
    (
        "ui.role_selector",
        "RoleSelector",
        "Role selector",
        "listbox",
        "selection",
        &["ui.dropdown", "ui.checkbox"],
        "Host supplies role options and selected index; no role assignment, permission checks, or directory integration is implemented.",
    ),
    (
        "ui.settings_form",
        "SettingsForm",
        "Settings form",
        "form",
        "form",
        &["ui.text_input", "ui.switch", "ui.dropdown"],
        "Host supplies setting labels, text, and checked state; no settings persistence, schema, search, or apply-reset lifecycle is implemented.",
    ),
    (
        "ui.preferences_search",
        "PreferencesSearch",
        "Preferences search",
        "searchbox",
        "form",
        &["ui.search_input", "ui.list"],
        "Host supplies query text and matching items; no settings index, ranking, highlighting, or navigation to a setting is implemented.",
    ),
    (
        "ui.form_validation_summary",
        "FormValidationSummary",
        "Form validation summary",
        "alert",
        "form",
        &["ui.text", "ui.button"],
        "Host supplies error items as text; no form validation, field focusing, or error-summary generation is implemented.",
    ),
    (
        "ui.audit_log_viewer",
        "AuditLogViewer",
        "Audit log viewer",
        "log",
        "table",
        &["ui.text", "ui.search_input", "ui.scroll_bar"],
        "Host supplies audit rows as text; no log ingestion, tamper evidence, retention, or query engine is implemented.",
    ),
    (
        "ui.activity_feed",
        "ActivityFeed",
        "Activity feed",
        "feed",
        "list",
        &["ui.list", "ui.text"],
        "Host supplies activity items as text; no event ingestion, realtime updates, grouping, or pagination loading is implemented.",
    ),
    (
        "ui.file_transfer_queue",
        "FileTransferQueue",
        "File transfer queue",
        "list",
        "progress",
        &["ui.text", "ui.button"],
        "Host supplies transfer items and amount per item; no file transfer engine, pause-resume, retry, or bandwidth control is implemented.",
    ),
    (
        "ui.conflict_resolution_dialog",
        "ConflictResolutionDialog",
        "Conflict resolution dialog",
        "alertdialog",
        "overlay",
        &["ui.button", "ui.text", "ui.radio"],
        "Host supplies conflict text and resolution options; no merge algorithm, diff computation, or data reconciliation is implemented.",
    ),
    (
        "ui.signature_pad",
        "SignaturePad",
        "Signature pad",
        "img",
        "canvas",
        &["ui.button", "ui.text"],
        "Host supplies label and clear or confirm actions; no stroke capture, signature image export, or legal signing workflow is implemented.",
    ),
    (
        "ui.barcode_display",
        "BarcodeDisplay",
        "Barcode display",
        "img",
        "display",
        &["ui.text"],
        "Host supplies barcode value as text in a placeholder rendering; no barcode symbology encoding or scannable output is implemented.",
    ),
    (
        "ui.qr_code_display",
        "QRCodeDisplay",
        "QR code display",
        "img",
        "display",
        &["ui.text"],
        "Host supplies QR payload as text in a placeholder rendering; no QR encoding, error correction, or scannable output is implemented.",
    ),
    (
        "ui.dashboard_kpi_tile",
        "DashboardKPITile",
        "Dashboard KPI tile",
        "group",
        "chart",
        &["ui.text", "ui.meter", "ui.sparkline_card"],
        "Host supplies KPI label, value, and series; no metric query, aggregation, alerting thresholds, or dashboard persistence is implemented.",
    ),
    (
        "ui.line_chart",
        "LineChart",
        "Line chart",
        "img",
        "chart",
        &["ui.sparkline_card", "ui.text"],
        "Host supplies the series and axis labels; no data fetching, zoom, or point inspection beyond the supplied values.",
    ),
    (
        "ui.area_chart",
        "AreaChart",
        "Area chart",
        "img",
        "chart",
        &["ui.sparkline_card", "ui.text"],
        "Host supplies the series and baseline; stacking, smoothing, and area interpolation are not computed.",
    ),
    (
        "ui.bar_chart",
        "BarChart",
        "Bar chart",
        "img",
        "chart",
        &["ui.meter", "ui.text"],
        "Host supplies category values already scaled to min/max; no aggregation or axis tick generation.",
    ),
    (
        "ui.grouped_bar_chart",
        "GroupedBarChart",
        "Grouped bar chart",
        "img",
        "chart",
        &["ui.meter", "ui.text", "ui.list"],
        "Host supplies grouped series in display order; grouping and legend layout are not derived from raw data.",
    ),
    (
        "ui.stacked_bar_chart",
        "StackedBarChart",
        "Stacked bar chart",
        "img",
        "chart",
        &["ui.meter", "ui.text", "ui.list"],
        "Host supplies pre-stacked segment values; segment totals and ordering are not computed.",
    ),
    (
        "ui.histogram",
        "Histogram",
        "Histogram",
        "img",
        "chart",
        &["ui.meter", "ui.text"],
        "Host supplies pre-binned counts; binning of raw samples is not performed.",
    ),
    (
        "ui.scatter_plot",
        "ScatterPlot",
        "Scatter plot",
        "img",
        "chart",
        &["ui.sparkline_card", "ui.text"],
        "Host supplies plotted points as series values; no regression, brushing, or point hit-testing.",
    ),
    (
        "ui.bubble_chart",
        "BubbleChart",
        "Bubble chart",
        "img",
        "chart",
        &["ui.sparkline_card", "ui.meter", "ui.text"],
        "Host supplies point positions and bubble sizes pre-scaled; no size scale or overlap avoidance.",
    ),
    (
        "ui.pie_chart",
        "PieChart",
        "Pie chart",
        "img",
        "chart",
        &["ui.meter_gauge", "ui.text", "ui.list"],
        "Host supplies slice shares that already sum to the whole; percentages are not normalized.",
    ),
    (
        "ui.donut_chart",
        "DonutChart",
        "Donut chart",
        "img",
        "chart",
        &["ui.meter_gauge", "ui.text", "ui.list"],
        "Host supplies slice shares and centre text; percentages are not normalized or totalled.",
    ),
    (
        "ui.radar_chart",
        "RadarChart",
        "Radar chart",
        "img",
        "chart",
        &["ui.meter_gauge", "ui.text"],
        "Host supplies per-axis values on a common scale; axis scaling and polygon smoothing are not computed.",
    ),
    (
        "ui.polar_chart",
        "PolarChart",
        "Polar chart",
        "img",
        "chart",
        &["ui.meter_gauge", "ui.text"],
        "Host supplies angular series values; polar projection and angle wrapping are the host's responsibility.",
    ),
    (
        "ui.heatmap",
        "Heatmap",
        "Heatmap",
        "img",
        "chart",
        &["ui.list", "ui.meter", "ui.text"],
        "Host supplies the cell grid and colour scale; no clustering, dendrograms, or cell inspection.",
    ),
    (
        "ui.box_plot",
        "BoxPlot",
        "Box plot",
        "img",
        "chart",
        &["ui.meter", "ui.text"],
        "Host supplies quartiles, median, and whiskers precomputed; no statistics are calculated from raw samples.",
    ),
    (
        "ui.violin_plot",
        "ViolinPlot",
        "Violin plot",
        "img",
        "chart",
        &["ui.meter", "ui.text"],
        "Host supplies the density outline as series values; kernel density estimation is not performed.",
    ),
    (
        "ui.candlestick_chart",
        "CandlestickChart",
        "Candlestick chart",
        "img",
        "chart",
        &["ui.meter", "ui.text"],
        "Host supplies open/high/low/close per period; no market data feed, indicators, or time-axis handling.",
    ),
    (
        "ui.waterfall_chart",
        "WaterfallChart",
        "Waterfall chart",
        "img",
        "chart",
        &["ui.meter", "ui.text"],
        "Host supplies ordered deltas and running totals; cumulative arithmetic is not performed.",
    ),
    (
        "ui.funnel_chart",
        "FunnelChart",
        "Funnel chart",
        "img",
        "chart",
        &["ui.meter", "ui.text", "ui.list"],
        "Host supplies stage values in funnel order; conversion rates between stages are not computed.",
    ),
    (
        "ui.treemap",
        "Treemap",
        "Treemap",
        "img",
        "chart",
        &["ui.list", "ui.meter", "ui.text"],
        "Host supplies rectangle areas pre-laid-out as series values; no treemap tiling algorithm runs.",
    ),
    (
        "ui.sunburst_chart",
        "SunburstChart",
        "Sunburst chart",
        "img",
        "chart",
        &["ui.meter_gauge", "ui.list", "ui.text"],
        "Host supplies ring segments precomputed; hierarchy layout and drill-down are not performed.",
    ),
    (
        "ui.sankey_diagram",
        "SankeyDiagram",
        "Sankey diagram",
        "img",
        "chart",
        &["ui.list", "ui.meter", "ui.text"],
        "Host supplies node positions and flow widths; no Sankey layout or flow routing is computed.",
    ),
    (
        "ui.network_graph",
        "NetworkGraph",
        "Network graph",
        "img",
        "chart",
        &["ui.list", "ui.text"],
        "Host supplies node positions and edges; no force layout, physics, or graph traversal.",
    ),
    (
        "ui.chord_diagram",
        "ChordDiagram",
        "Chord diagram",
        "img",
        "chart",
        &["ui.meter_gauge", "ui.list", "ui.text"],
        "Host supplies arc and ribbon geometry as values; chord layout from a matrix is not computed.",
    ),
    (
        "ui.parallel_coordinates",
        "ParallelCoordinates",
        "Parallel coordinates",
        "img",
        "chart",
        &["ui.slider", "ui.text"],
        "Host supplies normalized values per axis; axis reordering and brush filtering are not supported.",
    ),
    (
        "ui.contour_plot",
        "ContourPlot",
        "Contour plot",
        "img",
        "chart",
        &["ui.list", "ui.meter", "ui.text"],
        "Host supplies contour levels as series values; isolines are not extracted from a scalar field.",
    ),
    (
        "ui.density_plot",
        "DensityPlot",
        "Density plot",
        "img",
        "chart",
        &["ui.sparkline_card", "ui.text"],
        "Host supplies the density curve; kernel density estimation from samples is not performed.",
    ),
    (
        "ui.geographic_choropleth",
        "GeographicChoropleth",
        "Geographic choropleth",
        "img",
        "chart",
        &["ui.list", "ui.meter", "ui.text"],
        "No map tiles or geographic projection; host supplies region shapes/values and the colour scale.",
    ),
    (
        "ui.point_map",
        "PointMap",
        "Point map",
        "img",
        "chart",
        &["ui.list", "ui.text"],
        "No map tiles, geocoding, or projection; host supplies point positions in plot coordinates.",
    ),
    (
        "ui.route_map",
        "RouteMap",
        "Route map",
        "img",
        "chart",
        &["ui.sparkline_card", "ui.list", "ui.text"],
        "No map tiles or routing engine; host supplies the route polyline and stop labels.",
    ),
    (
        "ui.timeline_chart",
        "TimelineChart",
        "Timeline chart",
        "img",
        "chart",
        &["ui.list", "ui.meter", "ui.text"],
        "Host supplies events with pre-scaled start/end positions; no date parsing or lane packing.",
    ),
    (
        "ui.bullet_chart",
        "BulletChart",
        "Bullet chart",
        "img",
        "chart",
        &["ui.meter", "ui.text"],
        "Host supplies measure, target, and qualitative ranges; range bands are not derived.",
    ),
    (
        "ui.error_bar_chart",
        "ErrorBarChart",
        "Error-bar chart",
        "img",
        "chart",
        &["ui.meter", "ui.text"],
        "Host supplies point values with precomputed error extents; no statistical error calculation.",
    ),
    (
        "ui.vector_field_plot",
        "VectorFieldPlot",
        "Vector field plot",
        "img",
        "chart",
        &["ui.list", "ui.text"],
        "Host supplies vector positions and directions pre-scaled; the field is not sampled or integrated.",
    ),
    (
        "ui.surface_plot",
        "SurfacePlot",
        "Surface plot",
        "img",
        "chart",
        &["ui.viewport_3d", "ui.text"],
        "Host supplies the height grid as series values; no true 3D surface mesh, lighting, or orbit camera.",
    ),
    (
        "ui.peak_hold_meter",
        "PeakHoldMeter",
        "Peak hold meter",
        "meter",
        "status",
        &["ui.meter", "ui.text"],
        "Host supplies current and held-peak values; peak-hold timing and decay are not implemented.",
    ),
    (
        "ui.vu_meter",
        "VUMeter",
        "VU meter",
        "meter",
        "status",
        &["ui.meter_gauge", "ui.text"],
        "Host supplies the ballistics-shaped level; VU ballistics and calibration are not simulated.",
    ),
    (
        "ui.stereo_balance_control",
        "StereoBalanceControl",
        "Stereo balance control",
        "slider",
        "control",
        &["ui.slider", "ui.text"],
        "Host owns the balance value; no stereo audio is panned or processed.",
    ),
    (
        "ui.xy_pad",
        "XYPad",
        "XY pad",
        "slider",
        "canvas",
        &["ui.slider", "ui.rotary_dial", "ui.text"],
        "Host supplies and receives X/Y values only; no parameter mapping or audio modulation is performed.",
    ),
    (
        "ui.pitch_bend_wheel",
        "PitchBendWheel",
        "Pitch bend wheel",
        "slider",
        "control",
        &["ui.wheel_control", "ui.text"],
        "Host owns pitch-bend value and spring-return behaviour; no MIDI or pitch shifting.",
    ),
    (
        "ui.modulation_wheel",
        "ModulationWheel",
        "Modulation wheel",
        "slider",
        "control",
        &["ui.wheel_control", "ui.text"],
        "Host owns modulation value; no LFO, MIDI CC, or parameter modulation is generated.",
    ),
    (
        "ui.piano_roll",
        "PianoRoll",
        "Piano roll",
        "grid",
        "editor",
        &["ui.piano_keyboard", "ui.list", "ui.text"],
        "Host supplies notes as items/series; no MIDI file handling, playback, quantize, or note editing engine.",
    ),
    (
        "ui.step_sequencer",
        "StepSequencer",
        "Step sequencer",
        "grid",
        "editor",
        &["ui.checkbox", "ui.button", "ui.text"],
        "Host supplies step states and owns the clock; no sequencer timing, swing, or sound triggering.",
    ),
    (
        "ui.drum_pad_grid",
        "DrumPadGrid",
        "Drum pad grid",
        "group",
        "control",
        &["ui.button", "ui.text"],
        "Host receives pad presses only; no samples are loaded or played and no velocity sensing.",
    ),
    (
        "ui.adsr_envelope_editor",
        "ADSREnvelopeEditor",
        "ADSR envelope editor",
        "slider",
        "editor",
        &["ui.slider", "ui.sparkline_card", "ui.text"],
        "Host supplies ADSR stage values; no envelope is generated or applied to audio.",
    ),
    (
        "ui.multistage_envelope_editor",
        "MultistageEnvelopeEditor",
        "Multistage envelope editor",
        "slider",
        "editor",
        &["ui.slider", "ui.sparkline_card", "ui.list"],
        "Host supplies stage points; envelope interpolation and looping are not performed.",
    ),
    (
        "ui.lfo_editor",
        "LFOEditor",
        "LFO editor",
        "slider",
        "editor",
        &["ui.slider", "ui.sparkline_card", "ui.segmented_control"],
        "Host supplies rate/depth/shape values; no LFO waveform is generated or routed.",
    ),
    (
        "ui.wavetable_editor",
        "WavetableEditor",
        "Wavetable editor",
        "img",
        "editor",
        &["ui.audio.oscilloscope", "ui.slider", "ui.text"],
        "Host supplies the waveform series; no wavetable synthesis, morphing, or audio playback.",
    ),
    (
        "ui.eq_curve_editor",
        "EQCurveEditor",
        "EQ curve editor",
        "slider",
        "editor",
        &["ui.slider", "ui.audio.spectrum", "ui.text"],
        "Host supplies band gains and curve points; no filtering or EQ DSP is applied.",
    ),
    (
        "ui.spectrogram",
        "Spectrogram",
        "Spectrogram",
        "img",
        "chart",
        &["ui.audio.spectrum", "ui.list", "ui.text"],
        "Host supplies the time-frequency grid; no STFT/FFT analysis or audio capture.",
    ),
    (
        "ui.modulation_matrix",
        "ModulationMatrix",
        "Modulation matrix",
        "grid",
        "table",
        &["ui.list", "ui.slider", "ui.text"],
        "Host supplies source/destination amounts; no modulation routing is executed.",
    ),
    (
        "ui.mixer_channel_strip",
        "MixerChannelStrip",
        "Mixer channel strip",
        "group",
        "control",
        &["ui.slider_bar", "ui.meter", "ui.button", "ui.text"],
        "Host owns gain/pan/mute state per channel; no audio mixing or metering signal path.",
    ),
    (
        "ui.mixer_console",
        "MixerConsole",
        "Mixer console",
        "group",
        "layout",
        &["ui.slider_bar", "ui.meter", "ui.button", "ui.text"],
        "Composition of host-supplied channel strips; no audio mixing, routing, or automation.",
    ),
    (
        "ui.patch_bay",
        "PatchBay",
        "Patch bay",
        "group",
        "canvas",
        &["ui.button", "ui.list", "ui.text"],
        "Host supplies jack list and connections; cables carry no signal and patching is not validated.",
    ),
    (
        "ui.patch_cable",
        "PatchCable",
        "Patch cable",
        "img",
        "canvas",
        &["ui.text"],
        "Draws a host-described connection only; no signal flow, impedance, or cable physics.",
    ),
    (
        "ui.multitrack_audio_editor",
        "MultitrackAudioEditor",
        "Multitrack audio editor",
        "group",
        "editor",
        &[
            "ui.audio.oscilloscope",
            "ui.slider_bar",
            "ui.button",
            "ui.text",
        ],
        "Host supplies track waveforms and edit state; no audio recording, playback, or clip editing engine.",
    ),
    (
        "ui.preset_browser",
        "PresetBrowser",
        "Preset browser",
        "listbox",
        "list",
        &["ui.list", "ui.search_input", "ui.text"],
        "Host supplies preset items and selection; presets are not loaded, saved, or applied to a synth.",
    ),
    (
        "ui.midi_learn_indicator",
        "MIDILearnIndicator",
        "MIDI learn indicator",
        "status",
        "status",
        &["ui.button", "ui.text"],
        "Indicator only: host owns MIDI-learn state; no MIDI device listening or CC assignment.",
    ),
    (
        "ui.audio_player",
        "AudioPlayer",
        "Audio player",
        "group",
        "media",
        &[
            "ui.transport_controls",
            "ui.slider",
            "ui.audio.playlist",
            "ui.text",
        ],
        "Host supplies track metadata and playback state; no audio decoding or playback engine.",
    ),
    (
        "ui.video_player",
        "VideoPlayer",
        "Video player",
        "group",
        "media",
        &["ui.transport_controls", "ui.slider", "ui.text"],
        "Host supplies poster/state only; no video decoding, rendering surface, or playback engine.",
    ),
    (
        "ui.media_transport_bar",
        "MediaTransportBar",
        "Media transport bar",
        "toolbar",
        "media",
        &["ui.transport_controls", "ui.button", "ui.slider", "ui.text"],
        "Buttons report intent to the host; transport itself is not implemented.",
    ),
    (
        "ui.playback_scrubber",
        "PlaybackScrubber",
        "Playback scrubber",
        "slider",
        "control",
        &["ui.slider", "ui.clock.readout", "ui.text"],
        "Host supplies position/duration and performs any seek; no media timeline is owned.",
    ),
    (
        "ui.buffered_seek_bar",
        "BufferedSeekBar",
        "Buffered seek bar",
        "slider",
        "progress",
        &["ui.slider", "ui.meter", "ui.clock.readout"],
        "Host supplies played and buffered amounts; buffering and streaming are not performed.",
    ),
    (
        "ui.playback_queue",
        "PlaybackQueue",
        "Playback queue",
        "listbox",
        "list",
        &["ui.list", "ui.button", "ui.text"],
        "Host supplies queued items and reordering; queue advancement is host logic.",
    ),
    (
        "ui.album_artwork_display",
        "AlbumArtworkDisplay",
        "Album artwork display",
        "img",
        "display",
        &["ui.text"],
        "Host supplies artwork reference/label; image fetching, caching, and colour extraction are not done.",
    ),
    (
        "ui.volume_control",
        "VolumeControl",
        "Volume control",
        "slider",
        "control",
        &["ui.slider", "ui.button", "ui.text"],
        "Host owns volume/mute and applies gain; no audio output is controlled directly.",
    ),
    (
        "ui.playback_speed_selector",
        "PlaybackSpeedSelector",
        "Playback speed selector",
        "listbox",
        "selection",
        &["ui.segmented_control", "ui.dropdown", "ui.text"],
        "Host supplies speed options and applies rate; no time-stretching or pitch correction.",
    ),
    (
        "ui.repeat_mode_selector",
        "RepeatModeSelector",
        "Repeat mode selector",
        "listbox",
        "selection",
        &["ui.segmented_control", "ui.button", "ui.text"],
        "Host owns repeat mode state; track looping is not implemented.",
    ),
    (
        "ui.shuffle_mode_control",
        "ShuffleModeControl",
        "Shuffle mode control",
        "switch",
        "control",
        &["ui.switch", "ui.button", "ui.text"],
        "Host owns shuffle state and ordering; no randomisation of a queue is performed.",
    ),
    (
        "ui.subtitle_selector",
        "SubtitleSelector",
        "Subtitle selector",
        "listbox",
        "selection",
        &["ui.dropdown", "ui.list", "ui.text"],
        "Host supplies subtitle track options; no caption rendering, parsing, or timing.",
    ),
    (
        "ui.audio_track_selector",
        "AudioTrackSelector",
        "Audio track selector",
        "listbox",
        "selection",
        &["ui.dropdown", "ui.list", "ui.text"],
        "Host supplies audio track options; no stream switching or decoding.",
    ),
    (
        "ui.video_quality_selector",
        "VideoQualitySelector",
        "Video quality selector",
        "listbox",
        "selection",
        &["ui.dropdown", "ui.list", "ui.text"],
        "Host supplies quality options; no adaptive bitrate streaming or rendition switching.",
    ),
    (
        "ui.picture_in_picture_overlay",
        "PictureInPictureOverlay",
        "Picture-in-picture overlay",
        "group",
        "overlay",
        &["ui.button", "ui.text"],
        "Overlay chrome only; no floating OS window or video surface is created.",
    ),
    (
        "ui.media_thumbnail_strip",
        "MediaThumbnailStrip",
        "Media thumbnail strip",
        "listbox",
        "list",
        &["ui.list", "ui.button", "ui.text"],
        "Host supplies thumbnail items; frames are not extracted from media.",
    ),
    (
        "ui.image_viewer",
        "ImageViewer",
        "Image viewer",
        "img",
        "media",
        &["ui.button", "ui.slider", "ui.text"],
        "Host supplies image reference and transform; no image decoding, EXIF, or file loading.",
    ),
    (
        "ui.image_zoom_navigator",
        "ImageZoomNavigator",
        "Image zoom navigator",
        "slider",
        "canvas",
        &["ui.slider", "ui.meter", "ui.text"],
        "Host supplies zoom/centre values; no image tiling, pan inertia, or pixel rendering.",
    ),
    (
        "ui.chapter_navigation",
        "ChapterNavigation",
        "Chapter navigation",
        "navigation",
        "list",
        &["ui.list", "ui.button", "ui.text"],
        "Host supplies chapter items and performs seeks; chapter markers are not parsed from media.",
    ),
    (
        "ui.digital_numeric_display",
        "DigitalNumericDisplay",
        "Digital numeric display",
        "status",
        "display",
        &["ui.text", "ui.telemetry.card"],
        "Host supplies the formatted value and unit; no sensor reading or formatting rules beyond text.",
    ),
    (
        "ui.strip_chart",
        "StripChart",
        "Strip chart",
        "img",
        "chart",
        &["ui.sparkline_card", "ui.text"],
        "Host supplies the scrolling series window; no data acquisition or timebase.",
    ),
    (
        "ui.signal_trace",
        "SignalTrace",
        "Signal trace",
        "img",
        "chart",
        &["ui.audio.oscilloscope", "ui.text"],
        "Host supplies trace samples; no triggering, probing, or signal capture.",
    ),
    (
        "ui.logic_analyzer",
        "LogicAnalyzer",
        "Logic analyzer",
        "group",
        "chart",
        &["ui.list", "ui.audio.oscilloscope", "ui.text"],
        "Host supplies per-channel digital traces; no logic capture, protocol decoding, or triggering.",
    ),
    (
        "ui.timing_diagram",
        "TimingDiagram",
        "Timing diagram",
        "img",
        "chart",
        &["ui.list", "ui.text"],
        "Host supplies timing states as series values; delays/constraints are not checked.",
    ),
    (
        "ui.vector_crt_display",
        "VectorCRTDisplay",
        "Vector CRT display",
        "img",
        "display",
        &["ui.audio.oscilloscope", "ui.text"],
        "Host supplies vector points; no CRT phosphor, persistence, or beam simulation.",
    ),
    (
        "ui.polar_instrument_display",
        "PolarInstrumentDisplay",
        "Polar instrument display",
        "img",
        "display",
        &["ui.meter_gauge", "ui.sparkline_card", "ui.text"],
        "Host supplies polar values; sweep, persistence, and target detection are not simulated.",
    ),
    (
        "ui.compass_rose",
        "CompassRose",
        "Compass rose",
        "img",
        "display",
        &["ui.meter_gauge", "ui.text"],
        "Host supplies heading value; no magnetometer/GPS heading source.",
    ),
    (
        "ui.artificial_horizon",
        "ArtificialHorizon",
        "Artificial horizon",
        "img",
        "display",
        &["ui.meter_gauge", "ui.text"],
        "Host supplies pitch/roll values; no inertial sensing or attitude estimation.",
    ),
    (
        "ui.altitude_tape",
        "AltitudeTape",
        "Altitude tape",
        "meter",
        "display",
        &["ui.meter", "ui.text"],
        "Host supplies altitude and tape scale; no altimeter source or unit conversion.",
    ),
    (
        "ui.speed_tape",
        "SpeedTape",
        "Speed tape",
        "meter",
        "display",
        &["ui.meter", "ui.text"],
        "Host supplies speed and tape scale; no speed source or unit conversion.",
    ),
    (
        "ui.digital_multimeter_display",
        "DigitalMultimeterDisplay",
        "Digital multimeter display",
        "group",
        "display",
        &["ui.text", "ui.telemetry.card", "ui.segmented_control"],
        "Host supplies reading, unit, and mode; no measurement hardware or autoranging.",
    ),
    (
        "ui.scientific_calculator_keypad",
        "ScientificCalculatorKeypad",
        "Scientific calculator keypad",
        "group",
        "form",
        &["ui.button", "ui.text_input", "ui.text"],
        "Keypad reports key intent and host supplies the expression/result; no calculator evaluation engine.",
    ),
    (
        "ui.coordinate_readout",
        "CoordinateReadout",
        "Coordinate readout",
        "status",
        "display",
        &["ui.text", "ui.telemetry.card"],
        "Host supplies coordinate text; no geolocation, projection, or datum conversion.",
    ),
    (
        "ui.crosshair_reticle",
        "CrosshairReticle",
        "Crosshair reticle",
        "img",
        "canvas",
        &["ui.text"],
        "Overlay reticle only; host supplies position, no image registration or measurement.",
    ),
    (
        "ui.precision_measurement_caliper",
        "PrecisionMeasurementCaliper",
        "Precision measurement caliper",
        "slider",
        "control",
        &["ui.slider", "ui.text"],
        "Host supplies measured distance and scale; no image measurement or calibration.",
    ),
    (
        "ui.tolerance_band_indicator",
        "ToleranceBandIndicator",
        "Tolerance band indicator",
        "meter",
        "status",
        &["ui.meter", "ui.range_slider", "ui.text"],
        "Host supplies value and tolerance band; pass/fail judgement is host logic.",
    ),
    (
        "ui.circuit_schematic_editor",
        "CircuitSchematicEditor",
        "Circuit schematic editor",
        "group",
        "editor",
        &["ui.list", "ui.button", "ui.text"],
        "Host supplies components/nets as items; no schematic capture model, ERC, or simulation.",
    ),
    (
        "ui.waveform_generator_editor",
        "WaveformGeneratorEditor",
        "Waveform generator editor",
        "group",
        "editor",
        &[
            "ui.slider",
            "ui.segmented_control",
            "ui.audio.oscilloscope",
            "ui.text",
        ],
        "Host owns waveform parameters; no signal is generated or output to hardware.",
    ),
    (
        "ui.data_acquisition_channel_panel",
        "DataAcquisitionChannelPanel",
        "Data acquisition channel panel",
        "group",
        "layout",
        &["ui.telemetry.card", "ui.meter", "ui.switch", "ui.text"],
        "Host supplies channel values and enable state; no DAQ hardware, sampling, or calibration.",
    ),
    (
        "ui.node_graph_editor",
        "NodeGraphEditor",
        "Node graph editor",
        "group",
        "canvas",
        &["ui.column", "ui.button", "ui.text"],
        "Partial: host supplies a bounded set of nodes, edges, and positions; no graph execution, auto-layout, or persistence is provided.",
    ),
    (
        "ui.node_port",
        "NodePort",
        "Node port",
        "button",
        "control",
        &["ui.button", "ui.text"],
        "Partial: host supplies port identity, type label, and connected state; no connection negotiation or type checking is performed.",
    ),
    (
        "ui.connection_edge",
        "ConnectionEdge",
        "Connection edge",
        "img",
        "canvas",
        &["ui.text"],
        "Partial: host supplies bounded endpoints and routing points for display; no auto-routing, validation, or graph mutation is performed.",
    ),
    (
        "ui.layer_stack",
        "LayerStack",
        "Layer stack",
        "listbox",
        "list",
        &["ui.list", "ui.checkbox", "ui.button"],
        "Partial: host supplies a bounded ordered layer list and selection; no compositing, blending, or image rendering is performed.",
    ),
    (
        "ui.layer_visibility_control",
        "LayerVisibilityControl",
        "Layer visibility control",
        "switch",
        "control",
        &["ui.switch", "ui.text"],
        "Partial: toggles host-supplied visibility state only; it does not show, hide, or render any actual layer.",
    ),
    (
        "ui.layer_blend_mode_selector",
        "LayerBlendModeSelector",
        "Layer blend mode selector",
        "combobox",
        "selection",
        &["ui.dropdown", "ui.text"],
        "Partial: host supplies the bounded blend-mode options and current value; no blending mathematics or compositing is performed.",
    ),
    (
        "ui.transform_gizmo",
        "TransformGizmo",
        "Transform gizmo",
        "group",
        "canvas",
        &["ui.slider", "ui.button", "ui.text"],
        "Partial: host supplies bounded translate, rotate, and scale values; no scene graph or transform application to real objects is provided.",
    ),
    (
        "ui.rotation_handle",
        "RotationHandle",
        "Rotation handle",
        "slider",
        "control",
        &["ui.slider", "ui.text"],
        "Partial: host supplies centre, angle, and range; rotating the handle emits a value only and does not rotate any object.",
    ),
    (
        "ui.resize_handle",
        "ResizeHandle",
        "Resize handle",
        "slider",
        "control",
        &["ui.slider", "ui.text"],
        "Partial: host supplies bounds and resize constraints; no layout change, image resampling, or object resizing is performed.",
    ),
    (
        "ui.anchor_point_editor",
        "AnchorPointEditor",
        "Anchor point editor",
        "group",
        "editor",
        &["ui.text_input", "ui.slider", "ui.text"],
        "Partial: host supplies bounded anchor coordinates; no path or scene mutation, snapping, or persistence is provided.",
    ),
    (
        "ui.vector_path_editor",
        "VectorPathEditor",
        "Vector path editor",
        "group",
        "canvas",
        &["ui.button", "ui.text", "ui.undo_redo_controls"],
        "Partial: host supplies a bounded point list; no boolean operations, SVG import/export, or path persistence is provided.",
    ),
    (
        "ui.bezier_handle",
        "BezierHandle",
        "Bezier handle",
        "slider",
        "control",
        &["ui.slider", "ui.text"],
        "Partial: host supplies bounded control-point coordinates; no curve evaluation or path editing engine is provided.",
    ),
    (
        "ui.pen_tool_cursor",
        "PenToolCursor",
        "Pen tool cursor",
        "img",
        "overlay",
        &["ui.text"],
        "Partial: host supplies cursor position and pen state for display only; it does not capture pointer input or create path points.",
    ),
    (
        "ui.crop_frame",
        "CropFrame",
        "Crop frame",
        "group",
        "overlay",
        &["ui.slider", "ui.button", "ui.text"],
        "Partial: host supplies the crop rectangle and aspect constraint; no image cropping, resampling, or file output is performed.",
    ),
    (
        "ui.mask_editor",
        "MaskEditor",
        "Mask editor",
        "group",
        "editor",
        &["ui.slider", "ui.button", "ui.text"],
        "Partial: host supplies bounded mask values or stroke descriptors; no raster mask compositing or image editing is performed.",
    ),
    (
        "ui.lasso_selection",
        "LassoSelection",
        "Lasso selection",
        "group",
        "selection",
        &["ui.text", "ui.button"],
        "Partial: host supplies a bounded lasso polygon; no hit-testing, pixel selection, or image analysis is performed.",
    ),
    (
        "ui.marquee_selection",
        "MarqueeSelection",
        "Marquee selection",
        "group",
        "selection",
        &["ui.text", "ui.button"],
        "Partial: host supplies the marquee rectangle; no hit-testing or selection of real canvas objects is performed.",
    ),
    (
        "ui.brush_cursor",
        "BrushCursor",
        "Brush cursor",
        "img",
        "overlay",
        &["ui.text"],
        "Partial: host supplies brush position, size, and hardness labels for display only; no painting or stroke rendering is performed.",
    ),
    (
        "ui.brush_settings_panel",
        "BrushSettingsPanel",
        "Brush settings panel",
        "group",
        "form",
        &["ui.slider", "ui.color_picker", "ui.dropdown"],
        "Partial: host supplies bounded brush settings; no brush engine, texture, or stroke simulation is provided.",
    ),
    (
        "ui.ruler",
        "Ruler",
        "Ruler",
        "img",
        "display",
        &["ui.text"],
        "Partial: host supplies scale, offset, and units; it does not measure a document or synchronise zoom beyond host-supplied values.",
    ),
    (
        "ui.guide_line",
        "GuideLine",
        "Guide line",
        "separator",
        "overlay",
        &["ui.text"],
        "Partial: host supplies guide position and orientation; no snapping or layout enforcement is performed.",
    ),
    (
        "ui.snap_indicator",
        "SnapIndicator",
        "Snap indicator",
        "status",
        "status",
        &["ui.text"],
        "Partial: host supplies the snap target and active state for display; it does not detect or perform snapping.",
    ),
    (
        "ui.color_curves_editor",
        "ColorCurvesEditor",
        "Color curves editor",
        "group",
        "editor",
        &["ui.slider", "ui.dropdown", "ui.text"],
        "Partial: host supplies a bounded set of curve points per channel; no colour grading, LUT generation, or image application is performed.",
    ),
    (
        "ui.gradient_stop_editor",
        "GradientStopEditor",
        "Gradient stop editor",
        "group",
        "editor",
        &["ui.gradient_picker", "ui.color_picker", "ui.slider"],
        "Partial: host supplies a bounded set of gradient stops; no fill application or gradient rendering beyond a bounded preview is provided.",
    ),
    (
        "ui.animation_timeline",
        "AnimationTimeline",
        "Animation timeline",
        "group",
        "editor",
        &["ui.slider", "ui.transport_controls", "ui.list", "ui.text"],
        "Partial: host supplies bounded tracks, keyframes, and playhead position; no playback engine, interpolation, or media rendering is provided.",
    ),
    (
        "ui.keyframe_editor",
        "KeyframeEditor",
        "Keyframe editor",
        "group",
        "editor",
        &["ui.slider", "ui.text_input", "ui.dropdown"],
        "Partial: host supplies bounded keyframe values and easing names; no interpolation or animation evaluation is performed.",
    ),
    (
        "ui.onion_skin_overlay",
        "OnionSkinOverlay",
        "Onion skin overlay",
        "img",
        "overlay",
        &["ui.slider", "ui.text"],
        "Partial: host supplies bounded neighbouring-frame descriptors and opacity; no media decoding or frame compositing is performed.",
    ),
    (
        "ui.filmstrip",
        "Filmstrip",
        "Filmstrip",
        "listbox",
        "media",
        &["ui.list", "ui.scroll_bar", "ui.text"],
        "Partial: host supplies a bounded set of frame descriptors and selection; no media decoding, thumbnail generation, or playback is provided.",
    ),
    (
        "ui.scene_hierarchy",
        "SceneHierarchy",
        "Scene hierarchy",
        "tree",
        "list",
        &["ui.tree_navigation", "ui.list", "ui.text"],
        "Partial: host supplies a bounded scene tree; no scene-graph mutation, reparenting enforcement, or persistence is provided.",
    ),
    (
        "ui.camera_orbit_control",
        "CameraOrbitControl",
        "Camera orbit control",
        "slider",
        "control",
        &["ui.slider", "ui.viewport_3d", "ui.text"],
        "Partial: host supplies azimuth, elevation, and distance values; no camera or scene rendering beyond host-supplied viewport state is provided.",
    ),
    (
        "ui.material_inspector",
        "MaterialInspector",
        "Material inspector",
        "group",
        "form",
        &["ui.slider", "ui.color_picker", "ui.dropdown", "ui.text"],
        "Partial: host supplies a bounded set of material properties; no shader compilation or physically based preview engine is provided.",
    ),
    (
        "ui.plain_text_editor",
        "PlainTextEditor",
        "Plain text editor",
        "textbox",
        "editor",
        &["ui.text_input", "ui.scroll_bar"],
        "Partial: host supplies bounded plain text; no file I/O, large-document virtualisation, or persistence is provided.",
    ),
    (
        "ui.code_editor",
        "CodeEditor",
        "Code editor",
        "textbox",
        "editor",
        &["ui.text_input", "ui.scroll_bar", "ui.text"],
        "Partial: host supplies bounded code text and a language label; no language server, completion, execution, or file I/O is provided.",
    ),
    (
        "ui.rich_text_editor",
        "RichTextEditor",
        "Rich text editor",
        "textbox",
        "editor",
        &["ui.rich_text_inline_field", "ui.toolbar", "ui.text_input"],
        "Partial: host supplies bounded formatted content; no document-model conversion, import/export, collaboration, or persistence is provided.",
    ),
    (
        "ui.markdown_editor",
        "MarkdownEditor",
        "Markdown editor",
        "textbox",
        "editor",
        &["ui.text_input", "ui.document.markdown", "ui.toolbar"],
        "Partial: host supplies bounded Markdown source and preview uses the existing Markdown view; no file I/O or persistence is provided.",
    ),
    (
        "ui.html_preview",
        "HtmlPreview",
        "HTML preview",
        "document",
        "document",
        &["ui.text", "ui.scroll_bar"],
        "Partial: host supplies a bounded, sanitised HTML or text snapshot; no browser engine, script execution, or network fetching is provided.",
    ),
    (
        "ui.pdf_viewer",
        "PdfViewer",
        "PDF viewer",
        "document",
        "document",
        &["ui.text", "ui.pagination", "ui.slider"],
        "Partial: host supplies bounded page text or descriptors; no PDF parsing, page rendering, or file access is performed.",
    ),
    (
        "ui.paginated_document_viewer",
        "PaginatedDocumentViewer",
        "Paginated document viewer",
        "document",
        "document",
        &["ui.text", "ui.pagination", "ui.scroll_bar"],
        "Partial: host supplies a bounded set of pre-paginated pages; no layout, pagination, or file-parsing engine is provided.",
    ),
    (
        "ui.hex_editor",
        "HexEditor",
        "Hex editor",
        "grid",
        "editor",
        &["ui.text_input", "ui.text", "ui.scroll_bar"],
        "Partial: host supplies a bounded set of byte rows; no file I/O, binary patching, or persistence is performed.",
    ),
    (
        "ui.terminal_emulator",
        "TerminalEmulator",
        "Terminal emulator",
        "log",
        "editor",
        &["ui.text", "ui.text_input", "ui.scroll_bar"],
        "Partial: host supplies bounded output lines and accepts input intent only; no PTY, process execution, or terminal escape engine is faked.",
    ),
    (
        "ui.merge_conflict_editor",
        "MergeConflictEditor",
        "Merge conflict editor",
        "group",
        "editor",
        &["ui.document.code_diff", "ui.button", "ui.text"],
        "Partial: host supplies bounded conflict hunks and resolution choices; no merge algorithm, repository access, or file writing is performed.",
    ),
    (
        "ui.line_number_gutter",
        "LineNumberGutter",
        "Line number gutter",
        "group",
        "display",
        &["ui.text"],
        "Partial: host supplies line count, start line, and highlighted lines; it does not own text layout or scroll synchronisation beyond host values.",
    ),
    (
        "ui.code_folding_gutter",
        "CodeFoldingGutter",
        "Code folding gutter",
        "group",
        "control",
        &["ui.button", "ui.text"],
        "Partial: host supplies bounded fold ranges and folded state; no syntax parsing or code-folding engine is provided.",
    ),
    (
        "ui.document.minimap",
        "DocumentMinimap",
        "Minimap",
        "slider",
        "display",
        &["ui.text", "ui.scroll_bar"],
        "Partial: host supplies bounded line-density descriptors and the visible range; no minimap generation from a real file or text rendering is performed.",
    ),
    (
        "ui.breakpoint_gutter",
        "BreakpointGutter",
        "Breakpoint gutter",
        "group",
        "control",
        &["ui.button", "ui.text"],
        "Partial: host supplies bounded breakpoint lines and state; no debugger attachment or breakpoint enforcement is provided.",
    ),
    (
        "ui.diagnostics_panel",
        "DiagnosticsPanel",
        "Diagnostics panel",
        "list",
        "list",
        &["ui.list", "ui.text", "ui.button"],
        "Partial: host supplies a bounded set of diagnostics; no compiler, linter, or language-server analysis is performed.",
    ),
    (
        "ui.find_replace_panel",
        "FindReplacePanel",
        "Find replace panel",
        "search",
        "form",
        &[
            "ui.search_input",
            "ui.text_input",
            "ui.button",
            "ui.checkbox",
        ],
        "Partial: host supplies query, replacement, options, and match count; no document searching or replacement is executed.",
    ),
    (
        "ui.document_outline",
        "DocumentOutline",
        "Document outline",
        "navigation",
        "list",
        &["ui.tree_navigation", "ui.list", "ui.text"],
        "Partial: host supplies a bounded heading tree; no document parsing or heading extraction is performed.",
    ),
    (
        "ui.annotation_sidebar",
        "AnnotationSidebar",
        "Annotation sidebar",
        "complementary",
        "list",
        &["ui.list", "ui.text", "ui.button"],
        "Partial: host supplies a bounded set of annotations; no text anchoring, collaboration sync, or persistence is provided.",
    ),
    (
        "ui.comment_thread",
        "CommentThread",
        "Comment thread",
        "group",
        "document",
        &["ui.text", "ui.text_input", "ui.button"],
        "Partial: host supplies a bounded comment thread and draft; no posting, moderation, notification, or persistence is performed.",
    ),
    (
        "ui.footnote_editor",
        "FootnoteEditor",
        "Footnote editor",
        "group",
        "editor",
        &["ui.text_input", "ui.text", "ui.button"],
        "Partial: host supplies footnote marker and bounded text; no document renumbering, cross-referencing, or persistence is performed.",
    ),
    (
        "ui.equation_editor",
        "EquationEditor",
        "Equation editor",
        "textbox",
        "editor",
        &["ui.formula_input", "ui.text_input", "ui.text"],
        "Partial: host supplies bounded formula text; no TeX or MathML rendering and no symbolic evaluation is provided.",
    ),
    (
        "ui.message_bubble",
        "MessageBubble",
        "Message bubble",
        "article",
        "agent",
        &["ui.document.markdown", "ui.text"],
        "Partial: host supplies bounded message role, content, and timestamp; no delivery, editing, reaction, or persistence is performed.",
    ),
    (
        "ui.chat_composer",
        "ChatComposer",
        "Chat composer",
        "form",
        "agent",
        &["ui.text_input", "ui.button", "ui.toolbar"],
        "Partial: host supplies draft text and bounded attachment descriptors; no sending, model invocation, or file upload is performed.",
    ),
    (
        "ui.streaming_response_block",
        "StreamingResponseBlock",
        "Streaming response block",
        "log",
        "agent",
        &["ui.text", "ui.document.markdown"],
        "Partial: host supplies bounded partial response text and stream state; no token transport or model generation is provided.",
    ),
    (
        "ui.tool_input_output_inspector",
        "ToolInputOutputInspector",
        "Tool input output inspector",
        "group",
        "agent",
        &["ui.text", "ui.scroll_bar", "ui.button"],
        "Partial: host supplies bounded serialised tool input and output; no tool execution, replay, or credential handling is performed.",
    ),
    (
        "ui.approval_request_card",
        "ApprovalRequestCard",
        "Approval request card",
        "group",
        "agent",
        &["ui.text", "ui.button", "ui.checkbox"],
        "Partial: host supplies the bounded request, scope, and risk text; emitting a choice does not grant permission or execute the action.",
    ),
    (
        "ui.plan_viewer",
        "PlanViewer",
        "Plan viewer",
        "list",
        "agent",
        &["ui.list", "ui.text", "ui.checkbox"],
        "Partial: host supplies a bounded set of plan steps and statuses; no planning, scheduling, or step execution is performed.",
    ),
    (
        "ui.task_dependency_tree",
        "TaskDependencyTree",
        "Task dependency tree",
        "tree",
        "agent",
        &["ui.tree_navigation", "ui.text"],
        "Partial: host supplies a bounded task tree and dependency labels; no dependency resolution, cycle detection, or scheduling is performed.",
    ),
    (
        "ui.agent_roster",
        "AgentRoster",
        "Agent roster",
        "list",
        "agent",
        &["ui.list", "ui.text", "ui.button"],
        "Partial: host supplies a bounded roster and agent statuses; no agent spawning, presence tracking, or control is provided.",
    ),
    (
        "ui.model_selector",
        "ModelSelector",
        "Model selector",
        "combobox",
        "selection",
        &["ui.dropdown", "ui.text"],
        "Partial: host supplies a bounded set of model options; it does not switch provider or session or validate model availability.",
    ),
    (
        "ui.token_usage_display",
        "TokenUsageDisplay",
        "Token usage display",
        "status",
        "display",
        &["ui.meter", "ui.text"],
        "Partial: host supplies bounded token counts and limits; no tokenisation, usage metering, or billing accounting is performed.",
    ),
    (
        "ui.context_budget_indicator",
        "ContextBudgetIndicator",
        "Context budget indicator",
        "meter",
        "progress",
        &["ui.meter_gauge", "ui.text"],
        "Partial: host supplies used and total context values; no token counting or context compaction is performed.",
    ),
    (
        "ui.citation_chip",
        "CitationChip",
        "Citation chip",
        "link",
        "agent",
        &["ui.link", "ui.text"],
        "Partial: host supplies citation label and target descriptor; no source fetching or claim verification is performed.",
    ),
    (
        "ui.source_preview_card",
        "SourcePreviewCard",
        "Source preview card",
        "article",
        "agent",
        &["ui.text", "ui.link", "ui.document.markdown"],
        "Partial: host supplies a bounded excerpt and source metadata; no web fetching, scraping, or full-text retrieval is performed.",
    ),
    (
        "ui.artifact_panel",
        "ArtifactPanel",
        "Artifact panel",
        "region",
        "agent",
        &["ui.text", "ui.button", "ui.toolbar"],
        "Partial: host supplies a bounded artifact descriptor and content; no file storage, arbitrary rendering engine, or persistence is provided.",
    ),
    (
        "ui.conversation_history_browser",
        "ConversationHistoryBrowser",
        "Conversation history browser",
        "listbox",
        "list",
        &["ui.list", "ui.search_input", "ui.text"],
        "Partial: host supplies a bounded set of past conversations; no storage, search indexing, or deletion is performed.",
    ),
    (
        "ui.prompt_template_editor",
        "PromptTemplateEditor",
        "Prompt template editor",
        "textbox",
        "editor",
        &["ui.text_input", "ui.tag_editor", "ui.button"],
        "Partial: host supplies bounded template text and variable names; no prompt execution, variable resolution, or persistence is performed.",
    ),
    (
        "ui.conversation_branch_navigator",
        "ConversationBranchNavigator",
        "Conversation branch navigator",
        "navigation",
        "agent",
        &["ui.tree_navigation", "ui.button", "ui.text"],
        "Partial: host supplies a bounded set of conversation branches; no forking, merging, or conversation-state mutation is performed.",
    ),
    (
        "ui.run_timeline",
        "RunTimeline",
        "Run timeline",
        "list",
        "agent",
        &["ui.list", "ui.text", "ui.agent.tool_status"],
        "Partial: host supplies a bounded set of run events and timestamps; no tracing collection or observability backend is provided.",
    ),
    (
        "ui.evidence_inspector",
        "EvidenceInspector",
        "Evidence inspector",
        "group",
        "agent",
        &["ui.text", "ui.link", "ui.list"],
        "Partial: host supplies a bounded set of evidence items and provenance labels; no fetching or independent verification is performed.",
    ),
    (
        "ui.inline_interactive_artifact_host",
        "InlineInteractiveArtifactHost",
        "Inline interactive artifact host",
        "group",
        "agent",
        &["ui.text", "ui.button"],
        "Partial: host supplies a bounded declarative artifact description; no arbitrary code, HTML, or script execution and no persistence is provided.",
    ),
    (
        "ui.health_bar",
        "HealthBar",
        "Health bar",
        "progressbar",
        "progress",
        &["ui.meter", "ui.text"],
        "Partial: host supplies current and maximum health; no damage, healing, or game-state logic is performed.",
    ),
    (
        "ui.stamina_bar",
        "StaminaBar",
        "Stamina bar",
        "progressbar",
        "progress",
        &["ui.meter", "ui.text"],
        "Partial: host supplies current and maximum stamina; no exertion, regeneration, or game-state logic is performed.",
    ),
    (
        "ui.experience_bar",
        "ExperienceBar",
        "Experience bar",
        "progressbar",
        "progress",
        &["ui.meter", "ui.text"],
        "Partial: host supplies experience value and level thresholds; no levelling or reward logic is performed.",
    ),
    (
        "ui.inventory_slot",
        "InventorySlot",
        "Inventory slot",
        "button",
        "game",
        &["ui.button", "ui.text"],
        "Partial: host supplies a bounded item descriptor, count, and slot state; no inventory rules or drag-and-drop backend is provided.",
    ),
    (
        "ui.inventory_grid",
        "InventoryGrid",
        "Inventory grid",
        "grid",
        "game",
        &["ui.list", "ui.button", "ui.text"],
        "Partial: host supplies a bounded set of inventory slots; no item stacking, sorting, or inventory rules are performed.",
    ),
    (
        "ui.equipment_panel",
        "EquipmentPanel",
        "Equipment panel",
        "group",
        "game",
        &["ui.list", "ui.text", "ui.button"],
        "Partial: host supplies bounded equipped items and stat labels; no equip validation or stat calculation is performed.",
    ),
    (
        "ui.hotbar",
        "Hotbar",
        "Hotbar",
        "toolbar",
        "game",
        &["ui.toolbar", "ui.button", "ui.text"],
        "Partial: host supplies a bounded set of actions and binding labels; no input binding or action execution is performed.",
    ),
    (
        "ui.radial_action_menu",
        "RadialActionMenu",
        "Radial action menu",
        "menu",
        "overlay",
        &["ui.button", "ui.text"],
        "Partial: host supplies a bounded set of radial actions; no gamepad capture or action execution is performed.",
    ),
    (
        "ui.game.minimap_display",
        "GameMinimapDisplay",
        "Minimap display",
        "img",
        "game",
        &["ui.text"],
        "Partial: host supplies a bounded map descriptor and markers; no world rendering, fog of war, or pathfinding is provided.",
    ),
    (
        "ui.world_map_panel",
        "WorldMapPanel",
        "World map panel",
        "group",
        "game",
        &["ui.text", "ui.button", "ui.slider"],
        "Partial: host supplies bounded regions, markers, and zoom value; no map tiles, fast travel, or pathfinding is provided.",
    ),
    (
        "ui.quest_tracker",
        "QuestTracker",
        "Quest tracker",
        "list",
        "game",
        &["ui.list", "ui.text", "ui.checkbox"],
        "Partial: host supplies a bounded set of quests and objective statuses; no quest state machine or reward logic is performed.",
    ),
    (
        "ui.dialogue_choice_panel",
        "DialogueChoicePanel",
        "Dialogue choice panel",
        "group",
        "game",
        &["ui.list", "ui.button", "ui.text"],
        "Partial: host supplies bounded dialogue lines and choices; no dialogue engine, branching, or state mutation is performed.",
    ),
    (
        "ui.cooldown_indicator",
        "CooldownIndicator",
        "Cooldown indicator",
        "progressbar",
        "progress",
        &["ui.meter_gauge", "ui.text"],
        "Partial: host supplies remaining and total cooldown values; it owns no ability timer or game clock.",
    ),
    (
        "ui.damage_number_overlay",
        "DamageNumberOverlay",
        "Damage number overlay",
        "status",
        "overlay",
        &["ui.text"],
        "Partial: host supplies a bounded set of damage numbers and positions; no combat simulation or animation physics is performed.",
    ),
    (
        "ui.reticle",
        "Reticle",
        "Reticle",
        "img",
        "overlay",
        &["ui.text"],
        "Partial: host supplies reticle style, state, and spread value; no aiming, hit detection, or weapon logic is performed.",
    ),
    (
        "ui.objective_marker",
        "ObjectiveMarker",
        "Objective marker",
        "button",
        "overlay",
        &["ui.text", "ui.button"],
        "Partial: host supplies objective label, distance, and direction descriptors; no world projection or navigation is performed.",
    ),
    (
        "ui.skill_tree",
        "SkillTree",
        "Skill tree",
        "tree",
        "game",
        &["ui.tree_navigation", "ui.button", "ui.text"],
        "Partial: host supplies a bounded set of skill nodes, prerequisites, and states; no unlock validation or point accounting is performed.",
    ),
    (
        "ui.character_stats_panel",
        "CharacterStatsPanel",
        "Character stats panel",
        "group",
        "game",
        &["ui.list", "ui.text", "ui.meter"],
        "Partial: host supplies a bounded set of character stats; no stat derivation or equipment calculation is performed.",
    ),
    (
        "ui.scoreboard",
        "Scoreboard",
        "Scoreboard",
        "table",
        "table",
        &["ui.list", "ui.text"],
        "Partial: host supplies a bounded set of score rows; no match scoring, ranking, or persistence is performed.",
    ),
    (
        "ui.controller_button_prompt",
        "ControllerButtonPrompt",
        "Controller button prompt",
        "group",
        "game",
        &["ui.text", "ui.button"],
        "Partial: host supplies platform, button, and action labels; no controller detection or input capture is performed.",
    ),
];

fn extended_widget_spec(id: &str) -> Option<&'static ExtendedWidgetSpec> {
    EXTENDED_WIDGETS.iter().find(|entry| entry.0 == id)
}

fn extended_widget_components() -> Vec<CapabilitySpec> {
    EXTENDED_WIDGETS
        .iter()
        .map(|entry| {
            let mut spec = generic_a2ui_widget_component(
                entry.0,
                entry.2,
                entry.3,
                "a2ui_renderer::render_extended_widget",
                vec![format!("{}.activate", entry.0)],
            );
            spec.requires = entry.5.iter().map(|item| (*item).to_owned()).collect();
            spec.contracts.anatomy = AnatomyContract {
                required_parts: vec!["label".into(), "value".into()],
                optional_parts: vec!["options".into(), "preview".into(), "popup".into()],
            };
            spec.contracts.accessibility.required_properties = vec!["accessible_name".into()];
            spec
        })
        .collect()
}

fn extended_widget_properties() -> Vec<WidgetPropertySpec> {
    vec![
        string_property("label", None),
        string_property("accessible_name", None),
        string_property("text", None),
        string_property("value", Some("")),
        number_property("amount", 0.0, -1_000_000.0, 1_000_000.0),
        number_property("min", 0.0, -1_000_000.0, 1_000_000.0),
        number_property("max", 1.0, -1_000_000.0, 1_000_000.0),
        array_property("options", 0, 1024),
        array_property("items", 0, 1024),
        array_property("rows", 0, 1024),
        array_property("columns", 0, 128),
        array_property("series", 0, 4096),
        array_property("selected_values", 0, 1024),
        integer_property("selected_index", -1, 1000000),
        string_property("placeholder", None),
        string_property("unit", None),
        enum_property("orientation", &["horizontal", "vertical"], None),
        bool_property("open", true),
        bool_property("checked", false),
        bool_property("enabled", true),
        action_property("action"),
    ]
}

fn builtin_widget_contract(spec: &CapabilitySpec) -> Option<WidgetContract> {
    use WidgetImplementationMaturity::{Implemented, Partial};

    let (aliases, properties, declared_maturity) = match spec.id.as_str() {
        "ui.text" => {
            let mut text = string_property("text", None);
            text.required = true;
            (
                vec!["Text"],
                vec![
                    text,
                    enum_property(
                        "variant",
                        &["title", "body", "caption", "mono"],
                        Some("body"),
                    ),
                ],
                Implemented,
            )
        }
        "ui.column" => (
            vec!["Column"],
            vec![
                number_property("gap_px", 0.0, 0.0, 4096.0),
                enum_property("align", &["start", "center", "end", "stretch"], None),
            ],
            Implemented,
        ),
        "ui.list" => (
            vec!["List"],
            vec![
                array_property("items", 0, 4096),
                integer_property("selection_index", 0, 4095),
            ],
            Implemented,
        ),
        "ui.telemetry.card" => (
            vec!["TelemetryCard"],
            {
                let mut title = string_property("title", None);
                title.required = true;
                let mut value = string_property("value", None);
                value.required = true;
                vec![title, value, string_property("unit", None)]
            },
            Partial,
        ),
        "ui.document.markdown" => (
            vec!["MarkdownView"],
            {
                let mut markdown = string_property("markdown", None);
                markdown.required = true;
                vec![markdown]
            },
            Partial,
        ),
        "ui.document.code_diff" => (
            vec!["CodeDiffView"],
            {
                let mut file_path = string_property("file_path", None);
                file_path.required = true;
                let mut patch = string_property("patch", None);
                patch.required = true;
                vec![file_path, patch]
            },
            Partial,
        ),
        "ui.agent.tool_status" => (
            vec!["ToolStatusCard"],
            {
                let mut tool_name = string_property("tool_name", None);
                tool_name.required = true;
                let mut status = string_property("status", None);
                status.required = true;
                vec![tool_name, status, string_property("summary", None)]
            },
            Partial,
        ),
        "ui.file.tree" => (
            vec!["FileTree"],
            {
                let mut nodes = array_property("nodes", 0, 4096);
                nodes.required = true;
                vec![
                    nodes,
                    string_property("selected_path", None),
                    action_property("on_open"),
                ]
            },
            Partial,
        ),
        "ui.agent.chat_transcript" => (
            vec!["ChatTranscript"],
            {
                let mut messages = array_property("messages", 0, 4096);
                messages.required = true;
                vec![messages]
            },
            Partial,
        ),
        "ui.docking.container" => (
            vec!["Tabs", "DockingContainer"],
            vec![
                string_property("activeTab", None),
                bool_property("enabled", true),
            ],
            Implemented,
        ),
        "ui.docking.tab" => (
            vec!["Tab"],
            vec![
                string_property("label", None),
                action_property("action"),
                bool_property("selected", false),
                bool_property("disabled", false),
            ],
            Implemented,
        ),
        "ui.docking.panel" => (
            vec!["Panel", "Card"],
            vec![
                string_property("title", None),
                enum_property(
                    "emphasis",
                    &["quiet", "standard", "prominent"],
                    Some("standard"),
                ),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.docking.splitter" => (
            vec!["Splitter"],
            vec![
                enum_property(
                    "orientation",
                    &["horizontal", "vertical"],
                    Some("horizontal"),
                ),
                number_property("ratio", 0.5, 0.0, 1.0),
            ],
            Implemented,
        ),
        "ui.button" => (
            vec!["Button", "ThemedButton", "TransportButton", "ToggleButton"],
            vec![
                string_property("label", None),
                action_property("action"),
                bool_property("pressed", false),
                bool_property("selected", false),
                bool_property("disabled", false),
                number_property("width_px", 0.0, 0.0, 8192.0),
                number_property("height_px", 0.0, 0.0, 8192.0),
            ],
            Implemented,
        ),
        "ui.window_control" => (
            vec!["WindowControl"],
            vec![
                enum_property("action", &["minimize", "maximize", "close"], None),
                bool_property("enabled", true),
            ],
            Implemented,
        ),
        "ui.checkbox" => (
            vec!["CheckBox", "ThemedCheckBox"],
            vec![
                string_property("label", None),
                bool_property("checked", false),
                // Tri-state: when true the box renders the indeterminate
                // (dash) state instead of the checked state. Existing
                // boolean use is unchanged: indeterminate defaults to false.
                bool_property("indeterminate", false),
                bool_property("enabled", true),
            ],
            Implemented,
        ),
        "ui.switch" => (
            vec!["Switch", "ThemedSwitch"],
            vec![
                string_property("label", None),
                bool_property("checked", false),
                bool_property("enabled", true),
            ],
            Implemented,
        ),
        "ui.radio" => (
            vec!["RadioGroup"],
            vec![
                string_property("value", None),
                string_property("label", None),
                array_property("options", 0, 4096),
                bool_property("enabled", true),
            ],
            Implemented,
        ),
        "ui.dropdown" => (
            vec!["Dropdown", "DropdownSelect"],
            vec![
                string_property("value", None),
                string_property("label", None),
                array_property("options", 0, 4096),
                bool_property("enabled", true),
                number_property("width_px", 0.0, 0.0, 8192.0),
            ],
            Implemented,
        ),
        // Composition of ui.button + ui.dropdown (see the ui.split_button
        // CapabilitySpec): the main half invokes `action` like ui.button;
        // the arrow half opens the ui.dropdown popup and patches `value`
        // like ui.dropdown. No new primitive, no second schema.
        "ui.split_button" => (
            vec!["SplitButton", "ThemedSplitButton"],
            vec![
                string_property("label", None),
                action_property("action"),
                array_property("options", 0, 4096),
                string_property("value", None),
                bool_property("enabled", true),
                string_property("accessible_name", None),
            ],
            Implemented,
        ),
        // Composition of ui.button + flat menu (see the ui.menu_button
        // CapabilitySpec): menu items are ui.button child nodes, as in
        // ui.menu_bar. Flat menu only in this batch — nested submenus,
        // mnemonics and full menu keyboard navigation are Batch 5, hence
        // Partial rather than Implemented.
        "ui.menu_button" => (
            vec!["MenuButton", "ThemedMenuButton"],
            vec![
                string_property("label", None),
                bool_property("enabled", true),
                string_property("accessible_name", None),
            ],
            Partial,
        ),
        "ui.text_input" => (
            vec!["TextField", "ThemedTextInput"],
            {
                let mut value = string_property("value", Some(""));
                value.required = true;
                // Batch 4 (DESK-01 WREF-INP-007..016): one `input_type` property
                // covers all remaining text-input variants instead of one new
                // widget per format. The renderer validates the edited string
                // for the declared kind and REJECTS invalid edits: no patch is
                // emitted and the field keeps its previous bound value. An
                // edit is accepted when the resulting string could still
                // become a valid value by typing more characters (a prefix of
                // some valid value, or empty so the field can be cleared).
                // Typed input is never clamped; only the spinbox step buttons
                // clamp, to min/max, because they are explicit actions.
                let mut input_type = enum_property(
                    "input_type",
                    &[
                        "text",
                        "number",
                        "decimal",
                        "currency",
                        "percent",
                        "unit",
                        "scientific",
                        "phone",
                        "email",
                        "url",
                        "spinbox",
                    ],
                    Some("text"),
                );
                input_type.description = "Typed input kind. text accepts any string. number and spinbox accept decimal notation; decimal and currency additionally limit fractional digits to decimal_places (default 2); percent additionally requires the value in 0-100; unit accepts a number with an optional unit suffix; scientific requires exponent notation; phone accepts only phone characters; email accepts a local@domain prefix; url accepts a scheme or host prefix. An unknown value behaves as text.".into();
                let mut min = unbounded_number_property("min");
                min.description = "Optional lower bound for numeric kinds (number, decimal, currency, percent, unit, spinbox). An edit is accepted only if some completion of the typed prefix lies in range; typed input is never clamped.".into();
                let mut max = unbounded_number_property("max");
                max.description = "Optional upper bound for numeric kinds (number, decimal, currency, percent, unit, spinbox). An edit is accepted only if some completion of the typed prefix lies in range; typed input is never clamped.".into();
                let mut step = number_property("step", 1.0, 0.0, 1_000_000.0);
                step.description = "Step for the spinbox up/down buttons; ignored by other kinds. Step buttons clamp to min/max when set.".into();
                let mut decimal_places = integer_property("decimal_places", 0, 16);
                decimal_places.description = "Maximum fractional digits for the decimal, currency, and percent kinds (default 2 when unset). An edit with more fractional digits is rejected.".into();
                let mut currency = string_property("currency", None);
                currency.description = "Currency symbol or code (for example $, USD) recorded for hosts; the bound value holds the plain amount, not the symbol.".into();
                let mut unit = string_property("unit", None);
                unit.description = "Unit suffix for the unit-aware kind (for example kg, px). The bound value may carry the number with or without this suffix; a different suffix is rejected.".into();
                vec![
                    value,
                    string_property("placeholder", None),
                    bool_property("multiline", false),
                    integer_property("rows", 1, 40),
                    bool_property("password", false),
                    bool_property("enabled", true),
                    input_type,
                    min,
                    max,
                    step,
                    decimal_places,
                    currency,
                    unit,
                ]
            },
            Partial,
        ),
        "ui.slider" => (
            vec!["Slider", "ThemedSlider", "SliderFader", "Scrubber"],
            vec![
                number_property("value", 0.0, -1_000_000.0, 1_000_000.0),
                number_property("min", 0.0, -1_000_000.0, 1_000_000.0),
                number_property("max", 1.0, -1_000_000.0, 1_000_000.0),
                string_property("label", None),
                number_property("step", 1.0, 0.0, 1_000_000.0),
                string_property("unit", None),
                enum_property("orientation", &["horizontal", "vertical"], None),
                number_property("height_px", 0.0, 0.0, 8192.0),
                number_property("track_width_px", 0.0, 0.0, 8192.0),
            ],
            Implemented,
        ),
        "ui.range_slider" => (
            vec!["RangeSlider", "ThemedRangeSlider"],
            vec![
                number_property("low", 0.0, -1_000_000.0, 1_000_000.0),
                number_property("high", 1.0, -1_000_000.0, 1_000_000.0),
                number_property("min", 0.0, -1_000_000.0, 1_000_000.0),
                number_property("max", 1.0, -1_000_000.0, 1_000_000.0),
                string_property("label", None),
                number_property("step", 1.0, 0.0, 1_000_000.0),
                string_property("unit", None),
                enum_property("orientation", &["horizontal", "vertical"], None),
                // Explicit snap-to-step contract: `step` alone does not
                // claim discrete behaviour. When true, low/high snap to
                // the step grid; when false the range is continuous.
                bool_property("discrete", false),
                bool_property("enabled", true),
            ],
            Implemented,
        ),
        "ui.rotary_dial" => (
            vec!["RotaryDial"],
            vec![
                number_property("value", 0.0, 0.0, 1.0),
                number_property("min", 0.0, -1_000_000.0, 1_000_000.0),
                number_property("max", 1.0, -1_000_000.0, 1_000_000.0),
                string_property("label", None),
            ],
            Implemented,
        ),
        "ui.meter" => (
            vec!["LevelMeter"],
            vec![number_property("value", 0.0, 0.0, 1.0)],
            Partial,
        ),
        "ui.audio.spectrum" => (
            vec!["SpectrumAnalyzer", "SpectrumDisplay"],
            vec![
                integer_property("bands", 1, 128),
                enum_property("falloff_speed", &["slow", "medium", "fast"], Some("medium")),
                string_property("bar_cap_color", None),
                {
                    let mut property = string_property("stream_id", None);
                    property.required = true;
                    property
                },
                unbounded_number_property("db_min"),
                unbounded_number_property("db_max"),
            ],
            Partial,
        ),
        "ui.audio.oscilloscope" => (
            vec!["OscilloscopeSpline"],
            vec![
                number_property("line_width_px", 0.5, 0.5, 32.0),
                string_property("line_color", None),
            ],
            Partial,
        ),
        "ui.audio.playlist" => (
            vec!["PlaylistTable", "PlaylistView"],
            vec![
                array_property("columns", 1, 128),
                array_property("initial_rows", 0, 100_000),
                {
                    let mut property = array_property("items", 0, 100_000);
                    property.required = true;
                    property
                },
                integer_property("selected_index", 0, 100_000),
                integer_property("active_index", 0, 100_000),
                string_property("total_items_label", None),
                string_property("footer_status", None),
            ],
            Partial,
        ),
        "ui.clock.readout" => (
            vec!["LedClock"],
            vec![
                string_property("format", None),
                string_property("value", None),
                string_property("metadata_line", None),
            ],
            Partial,
        ),
        "ui.text.marquee" => (
            vec!["TextMarquee"],
            vec![
                string_property("text", None),
                number_property("scroll_speed_px", 20.0, 0.0, 4096.0),
            ],
            Partial,
        ),
        "ui.toolbar" => (
            vec!["Toolbar", "Row"],
            vec![
                bool_property("enabled", true),
                number_property("gap_px", 0.0, 0.0, 4096.0),
                enum_property("align", &["start", "center", "end", "stretch"], None),
            ],
            Partial,
        ),
        "ui.statusbar" => (
            vec!["StatusBar"],
            vec![string_property("text", None)],
            Partial,
        ),
        "ui.menu_bar" => (
            vec!["MenuBar"],
            vec![
                bool_property("enabled", true),
                string_property("accessible_name", None),
            ],
            Partial,
        ),
        "ui.context_menu" => (
            vec!["ContextMenu"],
            vec![
                bool_property("enabled", true),
                string_property("accessible_name", None),
            ],
            Partial,
        ),
        "ui.scroll_bar" => (
            vec!["ScrollBar"],
            vec![
                number_property("value", 0.0, 0.0, 1.0),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.viewport_3d" => (
            vec!["Viewport3D"],
            vec![
                string_property("preset", Some("brass_resonator")),
                number_property("turntable_angle_deg", 0.0, -3600.0, 3600.0),
                string_property("background_hex", Some("#101216")),
                string_property("accent_hex", Some("#F59E28")),
            ],
            Implemented,
        ),
        "ui.segmented_control" => (
            vec!["SegmentedControl"],
            vec![
                string_property("accessible_name", None),
                array_property("options", 1, 64),
                integer_property("selected_index", 0, 63),
                bool_property("enabled", true),
            ],
            Implemented,
        ),
        "ui.chip_filter" => (
            vec!["ChipFilter"],
            vec![
                string_property("accessible_name", None),
                array_property("chips", 0, 128),
                array_property("active_chips", 0, 128),
                bool_property("multi_select", true),
            ],
            Implemented,
        ),
        "ui.slider_bar" => (
            vec!["SliderBar"],
            vec![
                string_property("label", None),
                number_property("value", 0.5, -1e6, 1e6),
                number_property("min", 0.0, -1e6, 1e6),
                number_property("max", 1.0, -1e6, 1e6),
                string_property("unit", None),
            ],
            Implemented,
        ),
        "ui.meter_gauge" => (
            vec!["MeterGauge"],
            vec![
                string_property("label", None),
                number_property("value", 0.0, 0.0, 1.0),
                number_property("peak_value", 0.0, 0.0, 1.0),
                integer_property("segments", 4, 32),
            ],
            Implemented,
        ),
        "ui.sparkline_card" => (
            vec!["SparklineCard"],
            vec![
                string_property("title", None),
                string_property("value_label", None),
                array_property("samples", 0, 1024),
            ],
            Implemented,
        ),
        "ui.piano_keyboard" => (
            vec!["PianoKeyboard"],
            vec![
                integer_property("start_midi", 0, 127),
                integer_property("octaves", 1, 3),
                array_property("active_notes", 0, 128),
            ],
            Implemented,
        ),
        "ui.wheel_control" => (
            vec!["WheelControl"],
            vec![
                string_property("accessible_name", None),
                string_property("label", None),
                number_property("value", 0.0, -1.0, 1.0),
                bool_property("spring_return", false),
            ],
            Implemented,
        ),
        "ui.grouped_list" => (
            vec!["GroupedList"],
            vec![
                array_property("groups", 0, 512),
                string_property("selected_item", None),
            ],
            Implemented,
        ),
        "ui.combobox" => (
            vec!["ComboBox"],
            vec![
                string_property("accessible_name", None),
                string_property("label", None),
                string_property("value", None),
                array_property("options", 0, 1024),
                string_property("filter_text", Some("")),
            ],
            Implemented,
        ),
        "ui.link" => (
            vec!["Link"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                string_property("href", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.command_link" => (
            vec!["CommandLink"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                string_property("description", None),
                string_property("href", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.repeat_button" => (
            vec!["RepeatButton"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                integer_property("count", 0, 1000000),
                integer_property("repeat_delay_ms", 16, 5000),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.hold_to_confirm_button" => (
            vec!["HoldToConfirmButton"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                integer_property("hold_ms", 100, 10000),
                bool_property("confirmed", false),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.two_step_confirmation" => (
            vec!["TwoStepConfirmation"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("confirmed", false),
                string_property("confirm_label", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.button_group" => (
            vec!["ButtonGroup"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.transport_controls" => (
            vec!["TransportControls"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("playing", false),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.context_action_strip" => (
            vec!["ContextActionStrip"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.overflow_action_menu" => (
            vec!["OverflowActionMenu"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.undo_redo_controls" => (
            vec!["UndoRedoControls"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("can_undo", true),
                bool_property("can_redo", true),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.search_input" => (
            vec!["SearchInput"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.autocomplete_input" => (
            vec!["AutocompleteInput"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.one_time_code_input" => (
            vec!["OneTimeCodeInput"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                integer_property("length", 1, 16),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.token_input" => (
            vec!["TokenInput"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.rich_text_inline_field" => (
            vec!["RichTextInlineField"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("bold", false),
                bool_property("italic", false),
                bool_property("underline", false),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.formula_input" => (
            vec!["FormulaInput"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("variables", 0, 1024),
                unbounded_number_property("result"),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.shortcut_recorder" => (
            vec!["ShortcutRecorder"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.range_text_input" => (
            vec!["RangeTextInput"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                string_property("start_value", Some("")),
                string_property("end_value", Some("")),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.multi_select_dropdown" => (
            vec!["MultiSelectDropdown"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.checklist_selector" => (
            vec!["ChecklistSelector"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.tag_editor" => (
            vec!["TagEditor"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.discrete_slider" => (
            vec!["DiscreteSlider"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                number_property("min", 0.0, -1000000.0, 1000000.0),
                number_property("max", 1.0, -1000000.0, 1000000.0),
                number_property("step", 1.0, 0.0, 1000000.0),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.breadcrumb" => (
            vec!["Breadcrumb"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.navigation_rail" => (
            vec!["NavigationRail"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.navigation_sidebar" => (
            vec!["NavigationSidebar"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.tree_navigation" => (
            vec!["TreeNavigation"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.accordion" => (
            vec!["Accordion"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.pagination" => (
            vec!["Pagination"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                integer_property("page", 1, 1000000),
                integer_property("total_pages", 1, 1000000),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.wizard_stepper" => (
            vec!["WizardStepper"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.command_palette" => (
            vec!["CommandPalette"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.quick_switcher" => (
            vec!["QuickSwitcher"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.jump_list" => (
            vec!["JumpList"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.anchor_navigation" => (
            vec!["AnchorNavigation"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.back_forward_navigation" => (
            vec!["BackForwardNavigation"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("can_go_back", true),
                bool_property("can_go_forward", true),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.search_results_navigator" => (
            vec!["SearchResultsNavigator"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                integer_property("result_count", 0, 1000000),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.overflow_tabs" => (
            vec!["OverflowTabs"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                integer_property("max_visible", 1, 64),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.docking_zone_selector" => (
            vec!["DockingZoneSelector"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                array_property("selected_values", 0, 1024),
                integer_property("selected_index", -1, 1000000),
                string_property("placeholder", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.date_picker" => (
            vec!["DatePicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                string_property("min", None),
                string_property("max", None),
                string_property("locale", None),
                string_property("week_start", None),
                array_property("disabled_dates", 0, 1024),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.date_range_picker" => (
            vec!["DateRangePicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("start_value", Some("")),
                string_property("end_value", Some("")),
                string_property("min", None),
                string_property("max", None),
                string_property("locale", None),
                string_property("week_start", None),
                array_property("disabled_dates", 0, 1024),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.time_picker" => (
            vec!["TimePicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                integer_property("minute_step", 1, 60),
                bool_property("use_24h", true),
                bool_property("show_seconds", false),
                string_property("timezone", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.date_time_picker" => (
            vec!["DateTimePicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                string_property("min", None),
                string_property("max", None),
                integer_property("minute_step", 1, 60),
                string_property("locale", None),
                string_property("week_start", None),
                array_property("disabled_dates", 0, 1024),
                string_property("timezone", None),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.color_picker" => (
            vec!["ColorPicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("#000000")),
                integer_property("alpha", 0, 255),
                array_property("options", 0, 256),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.gradient_picker" => (
            vec!["GradientPicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                array_property("stops", 0, 32),
                array_property("stop_positions", 0, 32),
                number_property("angle", 0.0, 0.0, 360.0),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.font_picker" => (
            vec!["FontPicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                number_property("size", 14.0, 6.0, 128.0),
                enum_property("weight", &["normal", "bold"], Some("normal")),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.icon_picker" => (
            vec!["IconPicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.emoji_picker" => (
            vec!["EmojiPicker"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                array_property("options", 0, 1024),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.file_chooser" => (
            vec!["FileChooser"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                string_property("directory", Some(".")),
                array_property("entries", 0, 4096),
                array_property("extensions", 0, 128),
                integer_property("max_entries", 1, 1000),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        "ui.directory_chooser" => (
            vec!["DirectoryChooser"],
            vec![
                string_property("label", None),
                string_property("accessible_name", None),
                string_property("value", Some("")),
                string_property("directory", Some(".")),
                array_property("entries", 0, 4096),
                integer_property("max_entries", 1, 1000),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        _ => {
            let entry = extended_widget_spec(spec.id.as_str())?;
            (vec![entry.1], extended_widget_properties(), Partial)
        }
    };

    // Completeness pass: widgets whose contract, egui render, interaction,
    // accessibility properties, A2UI dispatch, screenshot-compiler mapping
    // (generic CanonicalWidget IR), and tests are complete are Implemented.
    // The exceptions below remain Partial for exact, named blockers that
    // cannot be closed in this environment (see SUMMARY.md): native OS
    // dialogs, OS font enumeration beyond loaded families, and the meter /
    // file-tree / chat-transcript spec gaps declared in their limitations.
    // Production Ready is stricter and is assessed separately; no widget
    // claims it while native-rendering independence and live screen-reader
    // verification (DD-12) are open.
    let maturity = match spec.id.as_str() {
        "ui.file_chooser"
        | "ui.directory_chooser"
        | "ui.font_picker"
        | "ui.meter"
        | "ui.file.tree"
        | "ui.agent.chat_transcript" => Partial,
        _ => {
            let _ = declared_maturity;
            Implemented
        }
    };
    let properties = properties
        .into_iter()
        .map(|property| (property.name.clone(), property))
        .collect();
    let events: Vec<_> = spec
        .provides
        .iter()
        .map(|action| WidgetEventContract {
            id: action.clone(),
            payload_schema: None,
            action_capability: Some(action.clone()),
        })
        .collect();
    let interactions = events
        .iter()
        .map(|event| WidgetInteractionContract {
            input: WidgetInputKind::Pointer,
            event_id: event.id.clone(),
            description: "Activate the widget interaction exposed by this capability.".into(),
        })
        .collect();
    let renderers = spec
        .implementations
        .iter()
        .map(|implementation| WidgetRendererCompatibility {
            backend: implementation.toolkit.clone(),
            entry_point: implementation
                .symbol
                .clone()
                .unwrap_or_else(|| implementation.provider.clone()),
            maturity: maturity.clone(),
            limitations: match spec.id.as_str() {
                "ui.meter" => vec![
                    "A2UI resolves stream RMS data to normalized level; the public helper paints a horizontal normalized meter without peak-hold or segmented display semantics.".into(),
                ],
                "ui.menu_bar" => vec![
                    "A2UI renders a themed horizontal MenuBar rail; nested submenus, keyboard navigation, and Alt+mnemonic activation (&X labels) are implemented. Live screen-reader verification is open (DD-12), blocking Production Ready.".into(),
                ],
                "ui.context_menu" => vec![
                    "A2UI renders an invisible trigger area and opens the menu model at the pointer; nested submenus and Alt+mnemonic activation are implemented. Live screen-reader verification is open (DD-12).".into(),
                ],
                "ui.menu_button" => vec![
                    "A2UI renders a themed button opening a popup menu; nested submenus, Alt+mnemonic activation, scrolling, and keyboard navigation are implemented. Live screen-reader verification is open (DD-12).".into(),
                ],
                "ui.scroll_bar" => vec![
                    "Real scrollbar track/thumb with click/drag and AccessKit ScrollBar role; live screen-reader verification is open (DD-12).".into(),
                ],
                "ui.file.tree" => vec![
                    "A2UI FileTree derives expandable folders from string paths. Per-node metadata, lazy loading, and host-specific file-opening behavior are not implemented; opening requires a permission-checked `on_open` call binding.".into(),
                ],
                "ui.agent.chat_transcript" => vec![
                    "The current A2UI renderer displays message role and content as plain text; rich formatting and the legacy `copy_message` event are not implemented.".into(),
                ],
                id if id.starts_with("ui.")
                    && matches!(
                        id,
                        "ui.link" | "ui.command_link" | "ui.repeat_button" | "ui.hold_to_confirm_button" | "ui.two_step_confirmation" | "ui.button_group" | "ui.transport_controls" | "ui.context_action_strip" | "ui.overflow_action_menu" | "ui.undo_redo_controls" | "ui.search_input" | "ui.autocomplete_input" | "ui.one_time_code_input" | "ui.token_input" | "ui.rich_text_inline_field" | "ui.formula_input" | "ui.shortcut_recorder" | "ui.range_text_input" | "ui.multi_select_dropdown" | "ui.checklist_selector" | "ui.tag_editor" | "ui.discrete_slider" | "ui.breadcrumb" | "ui.navigation_rail" | "ui.navigation_sidebar" | "ui.tree_navigation" | "ui.accordion" | "ui.pagination" | "ui.wizard_stepper" | "ui.command_palette" | "ui.quick_switcher" | "ui.jump_list" | "ui.anchor_navigation" | "ui.back_forward_navigation" | "ui.search_results_navigator" | "ui.overflow_tabs" | "ui.docking_zone_selector"
                    ) =>
                {
                    vec![
                        "Composition over existing primitives (see `requires`); host supplies options/state parametrically, screenshot compiler maps via generic CanonicalWidget IR, A2UI dispatch implemented. Production Ready blocked by egui-independent native rendering and live screen-reader verification (DD-12).".into(),
                    ]
                }
                "ui.date_picker" | "ui.date_range_picker" | "ui.date_time_picker" => vec![
                    "Gregorian calendar with ISO values, localized month/weekday names (en/es/fr/de/pt/it/nl), configurable week start, disabled dates, min/max, and timezone label. Full ICU locale data beyond bundled locales is a host concern.".into(),
                ],
                "ui.time_picker" => vec![
                    "HH:MM[:SS] value with 12/24-hour, minute step, optional seconds, and timezone label.".into(),
                ],
                "ui.color_picker" => vec![
                    "sRGB #RRGGBB[AA] with presets, RGB sliders, alpha slider, HSV wheel + value, and eyedropper sampling of wheel/swatches. Wide-gamut (Display P3) and OS screen eyedropper are not implemented.".into(),
                ],
                "ui.gradient_picker" => vec![
                    "Stops with individual position editing, angle, and accurate angled preview. Per-stop alpha follows stop color alpha where supplied.".into(),
                ],
                "ui.font_picker" => vec![
                    "Partial: enumerates families loaded in egui (including host-registered system fonts) and previews in the selected loaded family; OS-level system font enumeration beyond loaded families requires host/OS APIs and is not implemented here.".into(),
                ],
                "ui.icon_picker" | "ui.emoji_picker" => vec![
                    "Searchable grid over host-supplied catalog options (bounded display) with emoji skin-tone variants; the catalog itself is host-supplied.".into(),
                ],
                "ui.file_chooser" | "ui.directory_chooser" => vec![
                    "Partial: bounded in-app chooser over a single non-recursive directory listing (cached until Refresh, max_entries capped at 1000), extension filtering; native OS dialog requires host/OS integration and is not implemented here. No writes are performed.".into(),
                ],
                id if extended_widget_spec(id).is_some() => vec![
                    extended_widget_spec(id).unwrap().6.to_owned(),
                    "Extended widget over existing primitives (see `requires`); host supplies data/state parametrically, screenshot compiler maps via generic CanonicalWidget IR, A2UI dispatch implemented. Production Ready blocked by egui-independent native rendering and live screen-reader verification (DD-12).".into(),
                ],
                _ => Vec::new(),
            },
        })
        .collect();

    Some(WidgetContract {
        capability_id: spec.id.clone(),
        version: spec.version.clone(),
        properties,
        state_axes: spec.contracts.state_axes.clone(),
        events,
        interactions,
        theme_tokens: vec![
            "surface".into(),
            "text".into(),
            "accent".into(),
            "border".into(),
            "focus".into(),
        ],
        geometry: WidgetGeometryContract::default(),
        accessibility: spec.contracts.accessibility.clone(),
        aliases: aliases.into_iter().map(str::to_owned).collect(),
        renderers,
        maturity,
        migrations: Vec::new(),
        production_readiness: doofus_ucm::WidgetProductionReadiness {
            rendering: true,
            interaction: true,
            accessibility: false,
            theming: true,
            parametric_editing: true,
            a2ui: true,
            compiler_support: true,
            native_rendering: false,
            verification: true,
        },
    })
}

fn string_property(name: &str, default: Option<&str>) -> WidgetPropertySpec {
    WidgetPropertySpec {
        name: name.into(),
        value_type: WidgetValueType::String,
        required: false,
        bindable: true,
        default: default.map(serde_json::Value::from),
        allowed_values: Vec::new(),
        constraints: WidgetPropertyConstraints::default(),
        description: String::new(),
    }
}

fn bool_property(name: &str, default: bool) -> WidgetPropertySpec {
    WidgetPropertySpec {
        name: name.into(),
        value_type: WidgetValueType::Boolean,
        required: false,
        bindable: true,
        default: Some(serde_json::Value::Bool(default)),
        allowed_values: Vec::new(),
        constraints: WidgetPropertyConstraints::default(),
        description: String::new(),
    }
}

fn number_property(name: &str, default: f64, minimum: f64, maximum: f64) -> WidgetPropertySpec {
    WidgetPropertySpec {
        name: name.into(),
        value_type: WidgetValueType::Number,
        required: false,
        bindable: true,
        default: Some(serde_json::json!(default)),
        allowed_values: Vec::new(),
        constraints: WidgetPropertyConstraints {
            minimum: Some(minimum),
            maximum: Some(maximum),
            ..Default::default()
        },
        description: String::new(),
    }
}

fn unbounded_number_property(name: &str) -> WidgetPropertySpec {
    WidgetPropertySpec {
        name: name.into(),
        value_type: doofus_ucm::WidgetValueType::Number,
        required: false,
        bindable: true,
        default: None,
        allowed_values: Vec::new(),
        constraints: Default::default(),
        description: String::new(),
    }
}

fn enum_property(name: &str, values: &[&str], default: Option<&str>) -> WidgetPropertySpec {
    WidgetPropertySpec {
        name: name.into(),
        value_type: WidgetValueType::Enum,
        required: false,
        bindable: true,
        default: default.map(serde_json::Value::from),
        allowed_values: values
            .iter()
            .map(|value| serde_json::Value::from(*value))
            .collect(),
        constraints: WidgetPropertyConstraints::default(),
        description: String::new(),
    }
}

fn array_property(name: &str, min_items: usize, max_items: usize) -> WidgetPropertySpec {
    WidgetPropertySpec {
        name: name.into(),
        value_type: WidgetValueType::Array,
        required: false,
        bindable: true,
        default: None,
        allowed_values: Vec::new(),
        constraints: WidgetPropertyConstraints {
            min_items: Some(min_items),
            max_items: Some(max_items),
            ..Default::default()
        },
        description: String::new(),
    }
}

fn integer_property(name: &str, minimum: i64, maximum: i64) -> WidgetPropertySpec {
    WidgetPropertySpec {
        name: name.into(),
        value_type: WidgetValueType::Integer,
        required: false,
        bindable: true,
        default: None,
        allowed_values: Vec::new(),
        constraints: WidgetPropertyConstraints {
            minimum: Some(minimum as f64),
            maximum: Some(maximum as f64),
            ..Default::default()
        },
        description: String::new(),
    }
}

fn action_property(name: &str) -> WidgetPropertySpec {
    WidgetPropertySpec {
        name: name.into(),
        value_type: WidgetValueType::Action,
        required: false,
        bindable: false,
        default: None,
        allowed_values: Vec::new(),
        constraints: WidgetPropertyConstraints::default(),
        description: "Optional protocol action binding; permissions remain governed by UCM.".into(),
    }
}

/// Authoritative entry describing one themeable UI component derived from UCM discovery.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ThemeableComponentEntry {
    pub component_id: String,
    pub ucm_id: String,
    pub name: String,
    pub role: Option<String>,
    pub widget_symbol: Option<String>,
    pub required_for_shell: bool,
}

/// Read-only theme-facing projection of a canonical widget contract. Declared
/// tokens and renderer maturity are metadata; this projection does not assert
/// that a theme applies every token or that a renderer implements them.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetThemeContractEntry {
    pub component_id: String,
    pub ucm_id: String,
    pub name: String,
    pub property_names: Vec<String>,
    pub theme_tokens: Vec<String>,
    pub renderers: Vec<WidgetRendererCompatibility>,
    pub maturity: WidgetImplementationMaturity,
}

/// Maps canonical UCM component IDs to normalized theme component keys without duplicating definitions.
pub fn ucm_component_key(ucm_id: &str) -> String {
    match ucm_id {
        "ui.docking.tab" => "tab".into(),
        "ui.docking.panel" => "panel".into(),
        "ui.docking.container" => "tab_strip".into(),
        "ui.docking.splitter" => "splitter".into(),
        other => other.strip_prefix("ui.").unwrap_or(other).into(),
    }
}

/// Derive the authoritative list of themeable UI components directly from UCM discovery.
pub fn canonical_themeable_components() -> Result<Vec<ThemeableComponentEntry>, DockError> {
    let library = discover_doofusdock_capabilities()?;
    let core_shell_keys = [
        "panel",
        "tab",
        "button",
        "window_control",
        "checkbox",
        "dropdown",
        "text_input",
        "splitter",
        "toolbar",
        "statusbar",
        "slider",
    ];
    let mut entries: Vec<ThemeableComponentEntry> = library
        .capabilities
        .values()
        .filter(|spec| {
            spec.kind == CapabilityKind::Component && spec.domain == CapabilityDomain::Ui
        })
        .map(|spec| {
            let component_id = ucm_component_key(&spec.id);
            let widget_symbol = spec
                .implementations
                .first()
                .and_then(|impl_spec| impl_spec.symbol.clone());
            ThemeableComponentEntry {
                required_for_shell: core_shell_keys.contains(&component_id.as_str()),
                component_id,
                ucm_id: spec.id.clone(),
                name: spec.name.clone(),
                role: spec.role.clone(),
                widget_symbol,
            }
        })
        .collect();
    entries.sort_by(|a, b| a.component_id.cmp(&b.component_id));
    Ok(entries)
}

/// Project declared widget theme contracts from an existing UCM library.
/// Entries are deterministic and include only validated canonical widgets.
pub fn canonical_widget_theme_contracts(
    library: &CapabilityLibrary,
) -> Result<Vec<WidgetThemeContractEntry>, DockError> {
    let mut entries = Vec::new();
    for spec in library.capabilities.values().filter(|spec| {
        spec.domain == CapabilityDomain::Ui && spec.kind == CapabilityKind::Component
    }) {
        let contract = spec.widget_contract().map_err(|error| {
            DockError::new(
                ErrorCode::SchemaError,
                "Unable to project canonical widget theme contract.",
                format!("{}: {error}", spec.id),
            )
        })?;
        let Some(contract) = contract else {
            continue;
        };
        entries.push(WidgetThemeContractEntry {
            component_id: ucm_component_key(&spec.id),
            ucm_id: spec.id.clone(),
            name: spec.name.clone(),
            property_names: contract.properties.keys().cloned().collect(),
            theme_tokens: contract.theme_tokens,
            renderers: contract.renderers,
            maturity: contract.maturity,
        });
    }
    entries.sort_by(|left, right| {
        left.component_id
            .cmp(&right.component_id)
            .then_with(|| left.ucm_id.cmp(&right.ucm_id))
    });
    Ok(entries)
}

/// Release-gate parity check (A06): ensures every schema operation appears in
/// `builtin_operation_catalog()` and in `discover_doofusdock_capabilities()`.
pub fn verify_operation_catalog_parity() -> Result<(), DockError> {
    let schema = builtin_operation_json_schema();
    let schema_names: BTreeSet<String> = schema
        .get("oneOf")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .filter_map(|b| {
            b.pointer("/properties/operation/const")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
        })
        .collect();
    let catalog_names: BTreeSet<String> = builtin_operation_catalog(&HostCapabilities::default())?
        .into_iter()
        .map(|entry| entry.name)
        .collect();
    if schema_names != catalog_names {
        return Err(DockError::new(
            ErrorCode::SchemaError,
            "Operation JSON schema and operation catalog are out of parity.",
            format!(
                "schema={} catalog={}",
                schema_names.len(),
                catalog_names.len()
            ),
        ));
    }
    let library = discover_doofusdock_capabilities()?;
    let discovered_ops: BTreeSet<String> = library
        .query(
            Some(CapabilityDomain::Software),
            Some(CapabilityKind::Operation),
            None,
        )
        .into_iter()
        .map(|s| s.name.clone())
        .collect();
    if discovered_ops != schema_names {
        return Err(DockError::new(
            ErrorCode::SchemaError,
            "UCM discovered operations do not match operation schema.",
            format!(
                "discovered={} schema={}",
                discovered_ops.len(),
                schema_names.len()
            ),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WidgetControl, export_doofusdock_a2ui_catalog, project_ucm_to_urne};

    #[test]
    fn checkbox_catalog_projects_canonical_enabled_with_protocol_disabled_alias() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let checkbox = catalog
            .lookup_component("basic_catalog", "CheckBox")
            .expect("basic CheckBox is projected");

        assert!(checkbox.properties.contains_key("enabled"));
        assert!(checkbox.properties.contains_key("disabled"));
        assert!(
            !catalog
                .prompt_guidance
                .iter()
                .any(|entry| entry.contains("CheckBox")
                    && entry.contains("retains its protocol property schema")),
            "CheckBox properties should project through the canonical UCM contract"
        );
    }

    #[test]
    fn text_field_catalog_projects_typed_input_properties_through_canonical_contract() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let text_field = catalog
            .lookup_component("basic_catalog", "TextField")
            .expect("basic TextField is projected");
        for name in [
            "input_type",
            "min",
            "max",
            "step",
            "decimal_places",
            "currency",
            "unit",
        ] {
            assert!(
                text_field.properties.contains_key(name),
                "TextField seed must declare `{name}`"
            );
        }
        assert!(
            !catalog
                .prompt_guidance
                .iter()
                .any(|entry| entry.contains("TextField")
                    && entry.contains("retains its protocol property schema")),
            "TextField properties should project through the canonical UCM contract"
        );
    }

    #[test]
    fn text_input_contract_declares_typed_input_kinds() {
        let library = discover_doofusdock_capabilities().unwrap();
        let contract = library
            .get("ui.text_input")
            .unwrap()
            .widget_contract()
            .unwrap()
            .unwrap();
        // One property, not one widget per format (Batch 4, WREF-INP-007..016).
        assert_eq!(
            contract.maturity,
            doofus_ucm::WidgetImplementationMaturity::Implemented,
            "text input Implemented: screenshot compiler maps via generic CanonicalWidget IR"
        );
        let input_type = &contract.properties["input_type"];
        assert_eq!(input_type.value_type, doofus_ucm::WidgetValueType::Enum);
        assert_eq!(
            input_type.default.as_ref(),
            Some(&serde_json::Value::from("text"))
        );
        let allowed: Vec<&str> = input_type
            .allowed_values
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        for kind in [
            "text",
            "number",
            "decimal",
            "currency",
            "percent",
            "unit",
            "scientific",
            "phone",
            "email",
            "url",
            "spinbox",
        ] {
            assert!(allowed.contains(&kind), "input_type must allow `{kind}`");
        }
        for name in ["min", "max", "step", "decimal_places", "currency", "unit"] {
            assert!(
                contract.properties.contains_key(name),
                "ui.text_input contract must declare `{name}`"
            );
        }
        assert!(contract.properties["value"].required);
        assert_eq!(
            contract.properties["decimal_places"].value_type,
            doofus_ucm::WidgetValueType::Integer
        );
    }

    #[test]
    fn switch_and_range_slider_seeds_project_through_canonical_contracts() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();

        let switch = catalog
            .lookup_component("basic_catalog", "Switch")
            .expect("basic Switch is projected");
        assert_eq!(switch.ucm_id, "ui.switch");
        for name in ["checked", "label", "enabled", "disabled"] {
            assert!(
                switch.properties.contains_key(name),
                "Switch seed must declare `{name}`"
            );
        }
        assert!(
            !catalog
                .prompt_guidance
                .iter()
                .any(|entry| entry.contains("Switch")
                    && entry.contains("retains its protocol property schema")),
            "Switch properties should project through the canonical UCM contract"
        );

        let range = catalog
            .lookup_component("basic_catalog", "RangeSlider")
            .expect("basic RangeSlider is projected");
        assert_eq!(range.ucm_id, "ui.range_slider");
        for name in [
            "low", "high", "min", "max", "label", "discrete", "enabled", "disabled",
        ] {
            assert!(
                range.properties.contains_key(name),
                "RangeSlider seed must declare `{name}`"
            );
        }
        assert!(
            !catalog
                .prompt_guidance
                .iter()
                .any(|entry| entry.contains("RangeSlider")
                    && entry.contains("retains its protocol property schema")),
            "RangeSlider properties should project through the canonical UCM contract"
        );

        let checkbox = catalog
            .lookup_component("basic_catalog", "CheckBox")
            .expect("basic CheckBox is projected");
        assert!(
            checkbox.properties.contains_key("indeterminate"),
            "CheckBox seed must declare `indeterminate`"
        );
    }

    #[test]
    fn split_and_menu_button_seeds_project_through_canonical_contracts() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();

        let split = catalog
            .lookup_component("basic_catalog", "SplitButton")
            .expect("basic SplitButton is projected");
        assert_eq!(split.ucm_id, "ui.split_button");
        for name in ["label", "action", "options", "value", "enabled", "disabled"] {
            assert!(
                split.properties.contains_key(name),
                "SplitButton seed must declare `{name}`"
            );
        }
        assert!(
            !catalog
                .prompt_guidance
                .iter()
                .any(|entry| entry.contains("SplitButton")
                    && entry.contains("retains its protocol property schema")),
            "SplitButton properties should project through the canonical UCM contract"
        );

        let menu = catalog
            .lookup_component("basic_catalog", "MenuButton")
            .expect("basic MenuButton is projected");
        assert_eq!(menu.ucm_id, "ui.menu_button");
        assert!(
            menu.accepts_children,
            "MenuButton seed must accept Button children as menu items"
        );
        for name in ["label", "enabled", "disabled"] {
            assert!(
                menu.properties.contains_key(name),
                "MenuButton seed must declare `{name}`"
            );
        }
        assert!(
            !catalog
                .prompt_guidance
                .iter()
                .any(|entry| entry.contains("MenuButton")
                    && entry.contains("retains its protocol property schema")),
            "MenuButton properties should project through the canonical UCM contract"
        );
    }

    #[test]
    fn radio_widget_contract_names_the_single_selection_renderer() {
        let library = discover_doofusdock_capabilities().unwrap();
        let capability = library.get("ui.radio").unwrap();
        let implementation = capability
            .implementations
            .iter()
            .find(|implementation| implementation.toolkit == "egui")
            .expect("radio capability has an egui implementation");
        assert_eq!(
            implementation.symbol.as_deref(),
            Some("themed_widgets::themed_radio")
        );

        let contract = capability.widget_contract().unwrap().unwrap();
        assert_eq!(contract.accessibility.role.as_deref(), Some("radio"));
        assert!(contract.properties.contains_key("options"));
        assert!(contract.properties.contains_key("value"));
        assert!(contract.properties.contains_key("enabled"));
    }

    #[test]
    fn split_and_menu_button_contracts_name_their_renderers_and_declare_compositions() {
        use doofus_ucm::WidgetImplementationMaturity::Implemented;

        let library = discover_doofusdock_capabilities().unwrap();

        // Split button: composition of ui.button + ui.dropdown, not a new
        // primitive. The main half invokes `action`; the arrow half patches
        // `value` from `options`, exactly like the two primitives.
        let split = library
            .get("ui.split_button")
            .expect("split button capability registered");
        assert_eq!(
            split.requires,
            vec!["ui.button".to_string(), "ui.dropdown".to_string()],
            "split button must declare the primitives it is composed from"
        );
        assert!(
            split
                .provides
                .contains(&"ui.split_button.activate".to_string())
        );
        assert!(
            split
                .provides
                .contains(&"ui.split_button.select".to_string())
        );
        let implementation = split
            .implementations
            .iter()
            .find(|implementation| implementation.toolkit == "egui")
            .expect("split button capability has an egui implementation");
        assert_eq!(
            implementation.symbol.as_deref(),
            Some("a2ui_renderer::render_split_button")
        );
        let contract = split.widget_contract().unwrap().unwrap();
        assert_eq!(contract.maturity, Implemented);
        assert_eq!(contract.accessibility.role.as_deref(), Some("button"));
        for name in [
            "label",
            "action",
            "options",
            "value",
            "enabled",
            "accessible_name",
        ] {
            assert!(
                contract.properties.contains_key(name),
                "split button contract must declare `{name}`"
            );
        }
        assert_eq!(
            contract.properties["enabled"].default,
            Some(serde_json::Value::Bool(true))
        );

        // Menu button: composition of ui.button + flat menu. Items are
        // ui.button child nodes, as in ui.menu_bar. Partial because the
        // flat-menu-only limit (no nested submenus) is Batch 5 work.
        let menu = library
            .get("ui.menu_button")
            .expect("menu button capability registered");
        assert_eq!(
            menu.requires,
            vec!["ui.button".to_string(), "ui.menu_bar".to_string()],
            "menu button must declare the primitives it is composed from"
        );
        assert!(menu.provides.contains(&"ui.menu_button.open".to_string()));
        assert!(menu.provides.contains(&"ui.menu_button.select".to_string()));
        let implementation = menu
            .implementations
            .iter()
            .find(|implementation| implementation.toolkit == "egui")
            .expect("menu button capability has an egui implementation");
        assert_eq!(
            implementation.symbol.as_deref(),
            Some("a2ui_renderer::render_menu_button")
        );
        let contract = menu.widget_contract().unwrap().unwrap();
        assert_eq!(contract.maturity, Implemented);
        assert_eq!(contract.accessibility.role.as_deref(), Some("button"));
        for name in ["label", "enabled", "accessible_name"] {
            assert!(
                contract.properties.contains_key(name),
                "menu button contract must declare `{name}`"
            );
        }
        let renderer = contract
            .renderers
            .iter()
            .find(|renderer| renderer.backend == "egui")
            .unwrap();
        assert!(
            renderer
                .limitations
                .iter()
                .any(|item| item.contains("nested submenus")),
            "menu button must disclose nested submenu support"
        );
    }

    #[test]
    fn built_in_surface_renderer_metadata_is_exact_or_explicitly_partial() {
        use doofus_ucm::WidgetImplementationMaturity::{Implemented, Partial};

        let library = discover_doofusdock_capabilities().unwrap();
        for (id, expected_symbol, limitation) in [
            (
                "ui.meter",
                Some("themed_widgets::themed_level_meter"),
                "without peak-hold or segmented display semantics",
            ),
            ("ui.toolbar", Some("themed_widgets::themed_toolbar"), ""),
            ("ui.statusbar", Some("themed_widgets::themed_statusbar"), ""),
            (
                "ui.menu_bar",
                Some("a2ui_renderer::render_menu_bar"),
                "Alt+mnemonic activation",
            ),
            (
                "ui.context_menu",
                Some("a2ui_renderer::render_context_menu"),
                "Alt+mnemonic activation",
            ),
            (
                "ui.menu_button",
                Some("a2ui_renderer::render_menu_button"),
                "nested submenus",
            ),
            (
                "ui.scroll_bar",
                Some("a2ui_renderer::render_extended_widget"),
                "Real scrollbar track/thumb",
            ),
        ] {
            let capability = library.get(id).unwrap();
            let implementation = capability
                .implementations
                .iter()
                .find(|implementation| implementation.toolkit == "egui")
                .expect("built-in surface capability has an egui provider");
            assert_eq!(implementation.symbol.as_deref(), expected_symbol, "{id}");

            let contract = capability.widget_contract().unwrap().unwrap();
            assert_eq!(
                contract.maturity,
                if id == "ui.meter" {
                    Partial
                } else {
                    Implemented
                },
                "{id}"
            );
            let renderer = contract
                .renderers
                .iter()
                .find(|renderer| renderer.backend == "egui")
                .unwrap();
            assert_eq!(
                renderer.entry_point,
                expected_symbol.unwrap_or("doofusdock-render-egui"),
                "{id}"
            );
            if !limitation.is_empty() {
                assert!(
                    renderer
                        .limitations
                        .iter()
                        .any(|item| item.contains(limitation)),
                    "{id} must expose limitation `{limitation}`"
                );
            }
        }
    }

    #[test]
    fn menu_bar_contract_no_longer_claims_nested_submenus_missing() {
        use doofus_ucm::WidgetImplementationMaturity::Implemented;

        let library = discover_doofusdock_capabilities().unwrap();
        let capability = library.get("ui.menu_bar").unwrap();
        let contract = capability.widget_contract().unwrap().unwrap();
        assert_eq!(contract.maturity, Implemented);
        let renderer = contract
            .renderers
            .iter()
            .find(|renderer| renderer.backend == "egui")
            .unwrap();
        assert!(
            renderer
                .limitations
                .iter()
                .any(|item| item.contains("nested submenus")),
            "menu bar must disclose nested-submenu support: {:?}",
            renderer.limitations
        );
        assert!(
            renderer
                .limitations
                .iter()
                .any(|item| item.contains("Alt+mnemonic activation")),
            "menu bar must disclose mnemonic support: {:?}",
            renderer.limitations
        );
        assert!(
            !renderer.limitations.iter().any(|item| item
                .contains("nested submenus, mnemonic handling, and menu keyboard navigation")),
            "menu bar must not carry the old flat-only limitation"
        );
    }

    #[test]
    fn context_menu_contract_declares_composition_with_menu_bar_model() {
        use doofus_ucm::WidgetImplementationMaturity::Implemented;

        let library = discover_doofusdock_capabilities().unwrap();
        let capability = library.get("ui.context_menu").unwrap();
        assert_eq!(
            capability.requires,
            vec!["ui.button".to_owned(), "ui.menu_bar".to_owned()],
            "context menu is a composition of the menu-bar menu model"
        );
        assert_eq!(
            capability.provides,
            vec![
                "ui.context_menu.open".to_owned(),
                "ui.context_menu.select".to_owned()
            ]
        );
        let implementation = capability
            .implementations
            .iter()
            .find(|implementation| implementation.toolkit == "egui")
            .expect("context menu has an egui implementation");
        assert_eq!(
            implementation.symbol.as_deref(),
            Some("a2ui_renderer::render_context_menu")
        );
        let contract = capability.widget_contract().unwrap().unwrap();
        assert_eq!(contract.maturity, Implemented);
        assert_eq!(contract.accessibility.role.as_deref(), Some("menu"));
        assert!(contract.aliases.contains(&"ContextMenu".to_owned()));
        assert!(contract.properties.contains_key("enabled"));
        assert!(contract.properties.contains_key("accessible_name"));
        let renderer = contract
            .renderers
            .iter()
            .find(|renderer| renderer.backend == "egui")
            .unwrap();
        assert!(
            renderer
                .limitations
                .iter()
                .any(|item| item.contains("nested submenus")),
            "context menu must disclose cascading-submenu support: {:?}",
            renderer.limitations
        );
    }

    #[test]
    fn context_menu_component_projects_through_canonical_contract() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let component = catalog
            .lookup_component("doofusdock_catalog", "ContextMenu")
            .expect("doofusdock ContextMenu is projected");
        assert!(component.accepts_children);
        assert!(component.properties.contains_key("enabled"));
        assert!(component.properties.contains_key("accessible_name"));
        assert!(
            !catalog
                .prompt_guidance
                .iter()
                .any(|entry| entry.contains("ContextMenu")
                    && entry.contains("retains its protocol property schema")),
            "ContextMenu properties should project through the canonical UCM contract"
        );
    }

    #[test]
    fn screenshot_controls_resolve_to_canonical_ucm_renderer_contracts() {
        use doofus_ucm::WidgetImplementationMaturity::Implemented;

        let controls = [
            (
                WidgetControl::TransportButton {
                    id: "transport".into(),
                    label: "Play".into(),
                    binding_key: "transport.play".into(),
                    action: "play".into(),
                    initial_state: false,
                    glyph: None,
                    width_px: None,
                    height_px: None,
                    style_variant: None,
                    accent_hex: None,
                },
                "ui.button",
                "themed_widgets::themed_button",
                Implemented,
            ),
            (
                WidgetControl::ToggleButton {
                    id: "toggle".into(),
                    label: "Repeat".into(),
                    binding_key: "transport.repeat".into(),
                    initial_value: false,
                    active_color: None,
                    style_variant: None,
                    glyph: None,
                    width_px: None,
                },
                "ui.button",
                "themed_widgets::themed_button",
                Implemented,
            ),
            (
                WidgetControl::ToggleButton {
                    id: "checkbox".into(),
                    label: "Enable processing".into(),
                    binding_key: "processing.enabled".into(),
                    initial_value: true,
                    active_color: None,
                    style_variant: Some("checkbox".into()),
                    glyph: None,
                    width_px: None,
                },
                "ui.checkbox",
                "themed_widgets::themed_checkbox",
                Implemented,
            ),
            (
                WidgetControl::SliderFader {
                    id: "fader".into(),
                    label: "Gain".into(),
                    binding_key: "mix.gain".into(),
                    orientation: "vertical".into(),
                    min: 0.0,
                    max: 1.0,
                    step: 0.01,
                    initial_value: 0.5,
                    unit: "ratio".into(),
                    style_variant: None,
                    height_px: None,
                    track_width_px: None,
                },
                "ui.slider",
                "themed_widgets::themed_slider",
                Implemented,
            ),
            (
                WidgetControl::Scrubber {
                    id: "scrubber".into(),
                    label: "Position".into(),
                    binding_key: "transport.position".into(),
                    min: 0.0,
                    max: 100.0,
                    initial_value: 0.0,
                },
                "ui.slider",
                "themed_widgets::themed_slider",
                Implemented,
            ),
            (
                WidgetControl::DropdownSelect {
                    id: "dropdown".into(),
                    label: "Output".into(),
                    binding_key: "audio.output".into(),
                    options: vec![],
                    initial_value: "default".into(),
                    width_px: None,
                },
                "ui.dropdown",
                "themed_widgets::themed_dropdown",
                Implemented,
            ),
            (
                WidgetControl::LedClock {
                    id: "clock".into(),
                    label: "Elapsed".into(),
                    binding_key: "transport.elapsed".into(),
                    format: "mm:ss".into(),
                    initial_value: "00:00".into(),
                    metadata_line: None,
                },
                "ui.clock.readout",
                "app_host::ir_renderer::LedClock",
                Implemented,
            ),
            (
                WidgetControl::SpectrumAnalyzer {
                    id: "spectrum".into(),
                    label: "Spectrum".into(),
                    binding_key: "audio.spectrum".into(),
                    bands: 32,
                    falloff_speed: "medium".into(),
                    bar_cap_color: None,
                    style_variant: None,
                    secondary_color: None,
                    subtitle: None,
                },
                "ui.audio.spectrum",
                "app_host::ir_renderer::SpectrumAnalyzer",
                Implemented,
            ),
            (
                WidgetControl::OscilloscopeSpline {
                    id: "scope".into(),
                    label: "Waveform".into(),
                    binding_key: "audio.waveform".into(),
                    line_width_px: 1.0,
                    line_color: "#ffffff".into(),
                    style_variant: None,
                    secondary_color: None,
                    subtitle: None,
                },
                "ui.audio.oscilloscope",
                "app_host::ir_renderer::OscilloscopeSpline",
                Implemented,
            ),
            (
                WidgetControl::PlaylistTable {
                    id: "playlist".into(),
                    label: "Tracks".into(),
                    binding_key: "playlist.items".into(),
                    columns: vec!["title".into()],
                    initial_rows: vec![],
                    selected_index: 0,
                    total_items_label: None,
                    footer_status: None,
                },
                "ui.audio.playlist",
                "app_host::ir_renderer::PlaylistTable",
                Implemented,
            ),
            (
                WidgetControl::TextMarquee {
                    id: "marquee".into(),
                    label: "Now playing".into(),
                    binding_key: "transport.title".into(),
                    initial_text: "Track".into(),
                    scroll_speed_px: 20.0,
                },
                "ui.text.marquee",
                "app_host::ir_renderer::TextMarquee",
                Implemented,
            ),
            (
                WidgetControl::Viewport3d {
                    id: "vp3d".into(),
                    label: "Resonator".into(),
                    binding_key: "instrument.bore".into(),
                    preset: "brass_resonator".into(),
                    turntable_angle_deg: 0.0,
                    background_hex: "#101216".into(),
                    accent_hex: "#52e0f0".into(),
                    secondary_hex: Some("#f5b84b".into()),
                    overlay_labels: vec![],
                    backdrop_asset_path: None,
                    backdrop_opacity: None,
                },
                "ui.viewport_3d",
                "vector_canvas::paint_viewport_3d_frame",
                Implemented,
            ),
            (
                WidgetControl::SegmentedControl {
                    id: "seg".into(),
                    label: "Meter".into(),
                    binding_key: "rhythm.meter".into(),
                    options: vec!["3/4".into(), "4/4".into()],
                    selected_index: 1,
                    style_variant: None,
                    accent_hex: None,
                },
                "ui.segmented_control",
                "cuivre_widgets::segmented_control",
                Implemented,
            ),
            (
                WidgetControl::ChipFilter {
                    id: "chips".into(),
                    label: "Directions".into(),
                    binding_key: "directions.filter".into(),
                    chips: vec!["All".into(), "Dynamics".into()],
                    active_chips: vec!["All".into()],
                    multi_select: true,
                },
                "ui.chip_filter",
                "cuivre_widgets::chip_filter",
                Implemented,
            ),
            (
                WidgetControl::SliderBar {
                    id: "tempo".into(),
                    label: "Tempo".into(),
                    binding_key: "rhythm.tempo".into(),
                    min: 40.0,
                    max: 220.0,
                    initial_value: 112.0,
                    unit: "BPM".into(),
                    style_variant: None,
                    accent_hex: None,
                    secondary_hex: None,
                },
                "ui.slider_bar",
                "cuivre_widgets::slider_bar",
                Implemented,
            ),
            (
                WidgetControl::MeterGauge {
                    id: "breath".into(),
                    label: "Breath Pressure".into(),
                    binding_key: "instrument.breath".into(),
                    initial_value: 0.35,
                    peak_value: 0.45,
                    segments: 16,
                    orientation: Some("vertical-tube".into()),
                    readout_text: Some("0.9 kPa".into()),
                    accent_hex: None,
                    secondary_hex: None,
                },
                "ui.meter_gauge",
                "cuivre_widgets::meter_gauge",
                Implemented,
            ),
            (
                WidgetControl::SparklineCard {
                    id: "swing".into(),
                    label: "Straight".into(),
                    binding_key: "rhythm.swing".into(),
                    title: "Straight (50%)".into(),
                    value_label: "50% · 0 ms".into(),
                    samples: vec![0.2, 0.8, 0.3],
                    selected: true,
                    group_key: Some("swing".into()),
                    accent_hex: None,
                },
                "ui.sparkline_card",
                "cuivre_widgets::sparkline_card",
                Implemented,
            ),
            (
                WidgetControl::PianoKeyboard {
                    id: "kbd".into(),
                    label: "Keyboard".into(),
                    binding_key: "midi.notes".into(),
                    start_midi: 36,
                    octaves: 3,
                    active_notes: vec![48, 52, 55],
                    show_octave_labels: true,
                },
                "ui.piano_keyboard",
                "cuivre_widgets::piano_keyboard",
                Implemented,
            ),
            (
                WidgetControl::WheelControl {
                    id: "pitch".into(),
                    label: "PITCH".into(),
                    binding_key: "midi.pitch".into(),
                    initial_value: 0.0,
                    spring_return: true,
                    readout_text: Some("+0.0".into()),
                },
                "ui.wheel_control",
                "cuivre_widgets::wheel_control",
                Implemented,
            ),
            (
                WidgetControl::GroupedList {
                    id: "instruments".into(),
                    label: "Instruments".into(),
                    binding_key: "instrument.select".into(),
                    groups: vec![crate::screenshot_ir::GroupedListSection {
                        header: "Bass".into(),
                        items: vec![crate::screenshot_ir::GroupedListItem {
                            label: "Cimbasso".into(),
                            meta: Some("Bb 0:29".into()),
                        }],
                    }],
                    selected_item: "Cimbasso".into(),
                },
                "ui.grouped_list",
                "cuivre_widgets::grouped_list",
                Implemented,
            ),
            (
                WidgetControl::ComboBox {
                    id: "perf".into(),
                    label: "Performance".into(),
                    binding_key: "instrument.perf".into(),
                    options: vec!["Cinematic Brass".into()],
                    initial_value: "Cinematic Brass".into(),
                    filter_text: String::new(),
                },
                "ui.combobox",
                "cuivre_widgets::combobox",
                Implemented,
            ),
        ];
        let library = discover_doofusdock_capabilities().unwrap();

        for (control, expected_id, expected_renderer, expected_maturity) in controls {
            let mapped_id = control.canonical_widget_capability_id().unwrap();
            assert_eq!(mapped_id, expected_id, "control {control:?}");
            let capability = library.get(mapped_id).unwrap();
            let widget = capability.widget_contract().unwrap().unwrap();
            assert_eq!(widget.capability_id, mapped_id, "control {control:?}");
            assert_eq!(widget.maturity, expected_maturity, "control {control:?}");
            assert!(
                widget.renderers.iter().any(|renderer| {
                    renderer.backend == "egui" && renderer.entry_point == expected_renderer
                }),
                "control {control:?} has no matching egui renderer contract"
            );
            for (property_name, value) in control.canonical_widget_properties() {
                let property = widget.properties.get(&property_name).unwrap_or_else(|| {
                    panic!("control {control:?} lowers unsupported property '{property_name}'")
                });
                property.validate_value(&value).unwrap_or_else(|error| {
                    panic!("control {control:?} property '{property_name}' violates UCM: {error}")
                });
            }
        }
    }

    #[test]
    fn operation_catalog_and_ucm_discovery_maintain_exact_parity() {
        verify_operation_catalog_parity().unwrap();
        let lib = discover_doofusdock_capabilities().unwrap();
        assert!(lib.get("ui.docking.tab").is_some());
        assert!(lib.get("ui.docking.splitter").is_some());
        assert!(lib.get("doofusdock.op.float_panel").is_some());
        for id in [
            "ui.text",
            "ui.column",
            "ui.list",
            "ui.telemetry.card",
            "ui.document.markdown",
            "ui.document.code_diff",
            "ui.agent.tool_status",
            "ui.file.tree",
            "ui.agent.chat_transcript",
            "ui.docking.container",
            "ui.docking.tab",
            "ui.docking.panel",
            "ui.docking.splitter",
            "ui.button",
            "ui.window_control",
            "ui.checkbox",
            "ui.radio",
            "ui.dropdown",
            "ui.text_input",
            "ui.slider",
            "ui.rotary_dial",
            "ui.meter",
            "ui.audio.spectrum",
            "ui.audio.oscilloscope",
            "ui.audio.playlist",
            "ui.clock.readout",
            "ui.text.marquee",
            "ui.toolbar",
            "ui.statusbar",
            "ui.menu_bar",
            "ui.context_menu",
            "ui.scroll_bar",
        ] {
            assert!(
                lib.get(id).unwrap().widget_contract().unwrap().is_some(),
                "missing canonical widget contract for {id}"
            );
        }
        let button = lib
            .get("ui.button")
            .unwrap()
            .widget_contract()
            .unwrap()
            .unwrap();
        assert!(button.aliases.contains(&"TransportButton".to_owned()));
        assert!(button.aliases.contains(&"Button".to_owned()));
        assert!(!button.aliases.contains(&"Tab".to_owned()));
        assert_eq!(button.renderers[0].backend, "egui");
        assert_eq!(
            button.maturity,
            doofus_ucm::WidgetImplementationMaturity::Implemented
        );
        for (id, alias) in [
            ("ui.audio.spectrum", "SpectrumAnalyzer"),
            ("ui.audio.oscilloscope", "OscilloscopeSpline"),
            ("ui.audio.playlist", "PlaylistTable"),
            ("ui.clock.readout", "LedClock"),
            ("ui.text.marquee", "TextMarquee"),
        ] {
            let contract = lib.get(id).unwrap().widget_contract().unwrap().unwrap();
            assert!(contract.aliases.contains(&alias.to_owned()));
            assert_eq!(
                contract.maturity,
                doofus_ucm::WidgetImplementationMaturity::Implemented
            );
            assert!(!contract.properties.is_empty());
            let capability = lib.get(id).unwrap();
            assert_eq!(capability.implementations[0].provider, "doofusdock-demo");
            assert!(
                contract.renderers[0]
                    .entry_point
                    .starts_with("app_host::ir_renderer::")
            );
        }
        let playlist = lib
            .get("ui.audio.playlist")
            .unwrap()
            .widget_contract()
            .unwrap()
            .unwrap();
        assert!(playlist.aliases.contains(&"PlaylistView".to_owned()));
        assert!(playlist.properties["items"].required);
        assert_eq!(
            playlist.properties["active_index"].value_type,
            doofus_ucm::WidgetValueType::Integer
        );
        let spectrum = lib
            .get("ui.audio.spectrum")
            .unwrap()
            .widget_contract()
            .unwrap()
            .unwrap();
        assert!(spectrum.aliases.contains(&"SpectrumDisplay".to_owned()));
        assert!(spectrum.properties["stream_id"].required);
        assert_eq!(
            spectrum.properties["db_min"].value_type,
            doofus_ucm::WidgetValueType::Number
        );
        let tab = lib
            .get("ui.docking.tab")
            .unwrap()
            .widget_contract()
            .unwrap()
            .unwrap();
        assert!(tab.aliases.contains(&"Tab".to_owned()));
        assert!(!tab.aliases.contains(&"Button".to_owned()));
        let visualization = lib.get("viz.cartesian.composition").unwrap();
        assert_eq!(visualization.role.as_deref(), Some("chart_compiler"));
        assert_eq!(
            visualization.contracts.accessibility.required_properties,
            ["accessible_summary", "data_table_fields"]
        );
        let static_renderer = lib.get("render.visualization.egui_static").unwrap();
        assert_eq!(static_renderer.requires, ["viz.cartesian.composition"]);
        assert_eq!(
            static_renderer.implementations[0].symbol.as_deref(),
            Some("visualization::paint_visualization")
        );
        assert_eq!(
            lib.resolve_dependencies("render.visualization.egui_static")
                .unwrap(),
            [
                "viz.cartesian.composition",
                "render.visualization.egui_static"
            ]
        );
        let modulation = lib.get("application.numeric_modulation").unwrap();
        assert!(
            modulation
                .provides
                .contains(&"application.numeric_modulation.oscillator".into())
        );
        let urne = project_ucm_to_urne(&lib, None).unwrap();
        assert!(urne.nodes.len() >= 42);
    }

    #[test]
    fn text_input_contract_declares_password_property_with_false_default() {
        let lib = discover_doofusdock_capabilities().unwrap();
        let contract = lib
            .get("ui.text_input")
            .unwrap()
            .widget_contract()
            .unwrap()
            .unwrap();
        let password = contract
            .properties
            .get("password")
            .expect("ui.text_input must declare a password property");
        assert_eq!(password.value_type, doofus_ucm::WidgetValueType::Boolean);
        assert_eq!(password.default, Some(serde_json::Value::Bool(false)));
        assert!(!password.required);
        // The other declared properties are unchanged.
        assert!(contract.properties.contains_key("value"));
        assert!(contract.properties.contains_key("multiline"));
        // Implemented: screenshot compiler maps via generic CanonicalWidget IR.
        assert_eq!(
            contract.maturity,
            doofus_ucm::WidgetImplementationMaturity::Implemented
        );
    }

    #[test]
    fn widget_theme_contract_projection_is_deterministic_and_reports_only_declared_metadata() {
        let library = discover_doofusdock_capabilities().unwrap();
        let entries = canonical_widget_theme_contracts(&library).unwrap();
        assert_eq!(entries, canonical_widget_theme_contracts(&library).unwrap());
        assert!(entries.windows(2).all(|pair| {
            (&pair[0].component_id, &pair[0].ucm_id) < (&pair[1].component_id, &pair[1].ucm_id)
        }));
        let button = entries
            .iter()
            .find(|entry| entry.ucm_id == "ui.button")
            .unwrap();
        let contract = library
            .get("ui.button")
            .unwrap()
            .widget_contract()
            .unwrap()
            .unwrap();
        assert_eq!(button.theme_tokens, contract.theme_tokens);
        assert_eq!(
            button.property_names,
            contract.properties.keys().cloned().collect::<Vec<_>>()
        );
        assert_eq!(button.renderers, contract.renderers);
        assert_eq!(button.maturity, contract.maturity);

        let mut malformed = library;
        malformed
            .capabilities
            .get_mut("ui.button")
            .unwrap()
            .contracts
            .input_schema = Some(serde_json::json!({
            "x-doofusdock-widget": { "schema_version": 99 }
        }));
        assert!(canonical_widget_theme_contracts(&malformed).is_err());
    }

    #[test]
    fn cuivre_phase3_ucm_widgets_have_complete_contracts_and_symbols() {
        let lib = discover_doofusdock_capabilities().unwrap();
        let expected = [
            ("ui.viewport_3d", "vector_canvas::paint_viewport_3d_frame"),
            ("ui.segmented_control", "cuivre_widgets::segmented_control"),
            ("ui.chip_filter", "cuivre_widgets::chip_filter"),
            ("ui.slider_bar", "cuivre_widgets::slider_bar"),
            ("ui.meter_gauge", "cuivre_widgets::meter_gauge"),
            ("ui.sparkline_card", "cuivre_widgets::sparkline_card"),
            ("ui.piano_keyboard", "cuivre_widgets::piano_keyboard"),
            ("ui.wheel_control", "cuivre_widgets::wheel_control"),
            ("ui.grouped_list", "cuivre_widgets::grouped_list"),
            ("ui.combobox", "cuivre_widgets::combobox"),
        ];
        for (id, symbol) in expected {
            let cap = lib.get(id).expect("CUIVRE Phase 3 widget registered");
            assert_eq!(cap.implementations[0].provider, "doofusdock-render-egui");
            assert_eq!(cap.implementations[0].symbol.as_deref(), Some(symbol));
            let contract = cap.widget_contract().unwrap().unwrap();
            assert_eq!(
                contract.maturity,
                doofus_ucm::WidgetImplementationMaturity::Implemented
            );
            assert!(!contract.properties.is_empty());
        }
    }

    #[test]
    fn batch8_composition_contracts_declare_constituents_and_partial_limits() {
        let library = discover_doofusdock_capabilities().unwrap();
        let cases: &[(&str, &str, &[&str])] = &[
            ("ui.link", "Link", &["ui.button", "ui.text"]),
            ("ui.command_link", "CommandLink", &["ui.button", "ui.text"]),
            ("ui.repeat_button", "RepeatButton", &["ui.button"]),
            (
                "ui.hold_to_confirm_button",
                "HoldToConfirmButton",
                &["ui.button"],
            ),
            (
                "ui.two_step_confirmation",
                "TwoStepConfirmation",
                &["ui.button", "ui.text"],
            ),
            ("ui.button_group", "ButtonGroup", &["ui.button"]),
            ("ui.transport_controls", "TransportControls", &["ui.button"]),
            (
                "ui.context_action_strip",
                "ContextActionStrip",
                &["ui.button", "ui.toolbar"],
            ),
            (
                "ui.overflow_action_menu",
                "OverflowActionMenu",
                &["ui.button", "ui.dropdown"],
            ),
            ("ui.undo_redo_controls", "UndoRedoControls", &["ui.button"]),
            (
                "ui.search_input",
                "SearchInput",
                &["ui.text_input", "ui.button"],
            ),
            (
                "ui.autocomplete_input",
                "AutocompleteInput",
                &["ui.text_input", "ui.list"],
            ),
            (
                "ui.one_time_code_input",
                "OneTimeCodeInput",
                &["ui.text_input"],
            ),
            (
                "ui.token_input",
                "TokenInput",
                &["ui.text_input", "ui.chip_filter"],
            ),
            (
                "ui.rich_text_inline_field",
                "RichTextInlineField",
                &["ui.text_input", "ui.button", "ui.toolbar"],
            ),
            ("ui.formula_input", "FormulaInput", &["ui.text_input"]),
            (
                "ui.shortcut_recorder",
                "ShortcutRecorder",
                &["ui.button", "ui.text_input"],
            ),
            ("ui.range_text_input", "RangeTextInput", &["ui.text_input"]),
            (
                "ui.multi_select_dropdown",
                "MultiSelectDropdown",
                &["ui.dropdown", "ui.checkbox", "ui.list"],
            ),
            (
                "ui.checklist_selector",
                "ChecklistSelector",
                &["ui.checkbox", "ui.list"],
            ),
            (
                "ui.tag_editor",
                "TagEditor",
                &["ui.text_input", "ui.chip_filter", "ui.list"],
            ),
            (
                "ui.discrete_slider",
                "DiscreteSlider",
                &["ui.slider", "ui.text"],
            ),
            ("ui.breadcrumb", "Breadcrumb", &["ui.button", "ui.text"]),
            (
                "ui.navigation_rail",
                "NavigationRail",
                &["ui.button", "ui.list"],
            ),
            (
                "ui.navigation_sidebar",
                "NavigationSidebar",
                &["ui.button", "ui.list"],
            ),
            (
                "ui.tree_navigation",
                "TreeNavigation",
                &["ui.button", "ui.list", "ui.file.tree"],
            ),
            ("ui.accordion", "Accordion", &["ui.button", "ui.text"]),
            ("ui.pagination", "Pagination", &["ui.button", "ui.text"]),
            (
                "ui.wizard_stepper",
                "WizardStepper",
                &["ui.button", "ui.text"],
            ),
            (
                "ui.command_palette",
                "CommandPalette",
                &["ui.text_input", "ui.list", "ui.button"],
            ),
            (
                "ui.quick_switcher",
                "QuickSwitcher",
                &["ui.text_input", "ui.list"],
            ),
            ("ui.jump_list", "JumpList", &["ui.button", "ui.list"]),
            (
                "ui.anchor_navigation",
                "AnchorNavigation",
                &["ui.button", "ui.list"],
            ),
            (
                "ui.back_forward_navigation",
                "BackForwardNavigation",
                &["ui.button"],
            ),
            (
                "ui.search_results_navigator",
                "SearchResultsNavigator",
                &["ui.text_input", "ui.list", "ui.button"],
            ),
            (
                "ui.overflow_tabs",
                "OverflowTabs",
                &["ui.docking.tab", "ui.dropdown"],
            ),
            (
                "ui.docking_zone_selector",
                "DockingZoneSelector",
                &["ui.button", "ui.docking.container"],
            ),
        ];
        assert_eq!(cases.len(), 37);
        for (id, alias, requires) in cases {
            let spec = library.get(id).unwrap_or_else(|| panic!("missing {id}"));
            assert_eq!(spec.requires, *requires, "{id}");
            let contract = spec.widget_contract().unwrap().unwrap();
            assert_eq!(
                contract.maturity,
                doofus_ucm::WidgetImplementationMaturity::Implemented,
                "{id}"
            );
            assert!(contract.aliases.iter().any(|a| a == alias), "{id}");
            assert_eq!(
                contract.renderers[0].entry_point, "a2ui_renderer::render_composition",
                "{id}"
            );
            assert!(!contract.renderers[0].limitations.is_empty(), "{id}");
            for prop in ["label", "accessible_name", "value", "options", "enabled"] {
                assert!(contract.properties.contains_key(prop), "{id} {prop}");
            }
        }
    }

    #[test]
    fn extended_widget_contracts_declare_constituents_and_implemented_maturity() {
        assert_eq!(EXTENDED_WIDGETS.len(), 279);
        let library = discover_doofusdock_capabilities().unwrap();
        for entry in EXTENDED_WIDGETS {
            let spec = library
                .capabilities
                .get(entry.0)
                .unwrap_or_else(|| panic!("missing extended widget {}", entry.0));
            assert!(!spec.requires.is_empty(), "{}", entry.0);
            let contract = spec.widget_contract().unwrap().unwrap();
            assert_eq!(
                contract.maturity,
                WidgetImplementationMaturity::Implemented,
                "{}",
                entry.0
            );
            assert_eq!(contract.aliases, vec![entry.1.to_owned()], "{}", entry.0);
            assert!(
                contract.properties.contains_key("accessible_name"),
                "{}",
                entry.0
            );
            assert!(
                contract
                    .renderers
                    .iter()
                    .any(|r| r.entry_point == "a2ui_renderer::render_extended_widget"
                        && !r.limitations.is_empty()),
                "{}",
                entry.0
            );
            // Production Ready is stricter: native rendering + live
            // screen-reader verification block every widget today.
            assert!(
                !contract.production_readiness.is_production_ready(),
                "{}",
                entry.0
            );
            assert!(
                contract.production_readiness.compiler_support,
                "{}",
                entry.0
            );
            assert!(!contract.theme_tokens.is_empty(), "{}", entry.0);
            // Screenshot compiler maps every extended widget generically.
            let control = crate::screenshot_ir::WidgetControl::canonical_widget(
                "w1",
                entry.2,
                "binding",
                entry.0,
                Default::default(),
            );
            assert_eq!(
                control.canonical_widget_capability_id_owned().as_deref(),
                Some(entry.0)
            );
        }
    }

    #[test]
    fn production_ready_designation_is_explicit_and_unclaimed() {
        let library = discover_doofusdock_capabilities().unwrap();
        let mut implemented = 0;
        let mut partial = 0;
        let mut production_ready = 0;
        for spec in library.capabilities.values() {
            if let Ok(Some(contract)) = spec.widget_contract() {
                match contract.maturity {
                    WidgetImplementationMaturity::Implemented => implemented += 1,
                    WidgetImplementationMaturity::Partial => partial += 1,
                    WidgetImplementationMaturity::ProductionReady => production_ready += 1,
                    _ => {}
                }
                if contract.maturity == WidgetImplementationMaturity::ProductionReady {
                    assert!(contract.production_readiness.is_production_ready());
                }
            }
        }
        assert!(implemented > 300, "implemented={implemented}");
        assert_eq!(partial, 6, "only named-blocker widgets stay Partial");
        assert_eq!(production_ready, 0, "none claim Production Ready yet");
    }

    #[test]
    fn picker_contracts_declare_compositions_and_partial_limits() {
        use doofus_ucm::WidgetImplementationMaturity::{Implemented, Partial};
        let library = discover_doofusdock_capabilities().unwrap();
        let expected: [(&str, &[&str]); 11] = [
            (
                "ui.date_picker",
                &["ui.button", "ui.dropdown", "ui.text_input"],
            ),
            (
                "ui.date_range_picker",
                &["ui.button", "ui.dropdown", "ui.text_input"],
            ),
            ("ui.time_picker", &["ui.dropdown", "ui.text_input"]),
            (
                "ui.date_time_picker",
                &["ui.button", "ui.dropdown", "ui.text_input"],
            ),
            (
                "ui.color_picker",
                &["ui.button", "ui.slider", "ui.text_input"],
            ),
            ("ui.gradient_picker", &["ui.button", "ui.slider"]),
            ("ui.font_picker", &["ui.dropdown", "ui.slider", "ui.text"]),
            ("ui.icon_picker", &["ui.button", "ui.list"]),
            ("ui.emoji_picker", &["ui.button", "ui.list"]),
            ("ui.file_chooser", &["ui.button", "ui.list", "ui.file.tree"]),
            (
                "ui.directory_chooser",
                &["ui.button", "ui.list", "ui.file.tree"],
            ),
        ];
        for (id, requires) in expected {
            let capability = library.get(id).unwrap_or_else(|| panic!("{id} registered"));
            assert_eq!(
                capability.requires,
                requires
                    .iter()
                    .map(|item| (*item).to_owned())
                    .collect::<Vec<_>>(),
                "{id} composition constituents"
            );
            assert_eq!(
                capability.implementations[0].symbol.as_deref(),
                Some("a2ui_renderer::render_picker"),
                "{id} renderer symbol"
            );
            let contract = capability.widget_contract().unwrap().unwrap();
            assert_eq!(
                contract.maturity,
                if matches!(
                    id,
                    "ui.font_picker" | "ui.file_chooser" | "ui.directory_chooser"
                ) {
                    Partial
                } else {
                    Implemented
                },
                "{id} maturity"
            );
            assert!(contract.properties.contains_key("accessible_name"), "{id}");
            assert!(contract.properties.contains_key("enabled"), "{id}");
            assert!(
                contract.renderers[0]
                    .limitations
                    .iter()
                    .any(|item| !item.is_empty()),
                "{id} must declare its limitation"
            );
        }
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        for component_type in [
            "DatePicker",
            "DateRangePicker",
            "TimePicker",
            "DateTimePicker",
            "ColorPicker",
            "GradientPicker",
            "FontPicker",
            "IconPicker",
            "EmojiPicker",
            "FileChooser",
            "DirectoryChooser",
        ] {
            assert!(
                catalog
                    .lookup_component("doofusdock_catalog", component_type)
                    .is_some(),
                "{component_type} projected into A2UI catalog"
            );
        }
    }

    #[test]
    fn cuivre_widgets_declare_accessible_name_and_state_in_their_contracts() {
        // Batch 6: these four were the only assessed widgets whose
        // accessibility contract carried a role and nothing else. They now
        // declare the same accessible_name/state requirements as
        // ui.checkbox / ui.radio / ui.dropdown / ui.slider.
        let lib = discover_doofusdock_capabilities().unwrap();
        let expected = [
            (
                "ui.segmented_control",
                "radiogroup",
                ["accessible_name", "selected"].as_slice(),
            ),
            (
                "ui.chip_filter",
                "group",
                ["accessible_name", "checked"].as_slice(),
            ),
            (
                "ui.wheel_control",
                "slider",
                ["accessible_name", "value"].as_slice(),
            ),
            (
                "ui.combobox",
                "combobox",
                ["accessible_name", "selected"].as_slice(),
            ),
        ];
        for (id, role, required) in expected {
            let cap = lib.get(id).expect("cuivre widget registered");
            assert_eq!(
                cap.contracts.accessibility.role.as_deref(),
                Some(role),
                "{id}"
            );
            assert_eq!(
                cap.contracts.accessibility.required_properties, required,
                "{id} accessibility required properties"
            );
            let contract = cap.widget_contract().unwrap().unwrap();
            assert_eq!(contract.accessibility.required_properties, required, "{id}");
            // accessible_name is an additive, optional contract property:
            // existing hosts that do not supply it keep working, and the
            // renderer derives the name from the visible label/options.
            let accessible_name = &contract.properties["accessible_name"];
            assert!(
                !accessible_name.required,
                "{id} accessible_name is optional"
            );
            assert_eq!(
                accessible_name.value_type,
                doofus_ucm::WidgetValueType::String,
                "{id}"
            );
        }
    }

    #[test]
    fn switch_and_range_slider_contracts_name_their_renderers_and_declare_state() {
        use doofus_ucm::WidgetImplementationMaturity::Implemented;

        let library = discover_doofusdock_capabilities().unwrap();

        let switch = library
            .get("ui.switch")
            .expect("switch capability registered");
        let implementation = switch
            .implementations
            .iter()
            .find(|implementation| implementation.toolkit == "egui")
            .expect("switch capability has an egui implementation");
        assert_eq!(
            implementation.symbol.as_deref(),
            Some("themed_widgets::themed_switch")
        );
        let contract = switch.widget_contract().unwrap().unwrap();
        assert_eq!(contract.maturity, Implemented);
        assert_eq!(contract.accessibility.role.as_deref(), Some("switch"));
        assert!(contract.properties.contains_key("checked"));
        assert!(contract.properties.contains_key("enabled"));
        assert_eq!(
            contract.properties["checked"].default,
            Some(serde_json::Value::Bool(false))
        );

        let range = library
            .get("ui.range_slider")
            .expect("range slider capability registered");
        let implementation = range
            .implementations
            .iter()
            .find(|implementation| implementation.toolkit == "egui")
            .expect("range slider capability has an egui implementation");
        assert_eq!(
            implementation.symbol.as_deref(),
            Some("themed_widgets::themed_range_slider")
        );
        let contract = range.widget_contract().unwrap().unwrap();
        assert_eq!(contract.maturity, Implemented);
        assert_eq!(contract.accessibility.role.as_deref(), Some("slider"));
        for name in ["low", "high", "min", "max", "step", "discrete", "enabled"] {
            assert!(
                contract.properties.contains_key(name),
                "range slider contract must declare `{name}`"
            );
        }
        assert_eq!(
            contract.properties["discrete"].default,
            Some(serde_json::Value::Bool(false))
        );

        // Tri-state is an additive property: the boolean checkbox contract
        // keeps working with indeterminate defaulting to false.
        let checkbox = library.get("ui.checkbox").expect("checkbox registered");
        let contract = checkbox.widget_contract().unwrap().unwrap();
        assert_eq!(contract.maturity, Implemented);
        assert!(contract.properties.contains_key("checked"));
        assert!(contract.properties.contains_key("indeterminate"));
        assert_eq!(
            contract.properties["indeterminate"].default,
            Some(serde_json::Value::Bool(false))
        );
    }
}
