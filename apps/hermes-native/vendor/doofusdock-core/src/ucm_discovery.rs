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
    Ok(library)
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
                symbol: None,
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
    ]);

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

fn generic_a2ui_widget_component(
    id: &str,
    name: &str,
    role: &str,
    symbol: &str,
    provides: Vec<String>,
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
                required_properties: Vec::new(),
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

fn builtin_widget_contract(spec: &CapabilitySpec) -> Option<WidgetContract> {
    use WidgetImplementationMaturity::{Implemented, Partial};

    let (aliases, properties, maturity) = match spec.id.as_str() {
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
        "ui.text_input" => (
            vec!["TextField", "ThemedTextInput"],
            {
                let mut value = string_property("value", Some(""));
                value.required = true;
                vec![
                    value,
                    string_property("placeholder", None),
                    bool_property("multiline", false),
                    bool_property("enabled", true),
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
        "ui.scroll_bar" => (
            vec!["ScrollBar"],
            vec![
                number_property("value", 0.0, 0.0, 1.0),
                bool_property("enabled", true),
            ],
            Partial,
        ),
        _ => return None,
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
                    "A2UI renders a themed horizontal MenuBar rail and preserves child interactions; nested submenus, mnemonic handling, and menu keyboard navigation are not implemented.".into(),
                ],
                "ui.scroll_bar" => vec![
                    "A2UI currently dispatches ScrollBar to generic vertical-column layout; this does not render or operate a scrollbar.".into(),
                ],
                "ui.file.tree" => vec![
                    "A2UI FileTree derives expandable folders from string paths. Per-node metadata, lazy loading, and host-specific file-opening behavior are not implemented; opening requires a permission-checked `on_open` call binding.".into(),
                ],
                "ui.agent.chat_transcript" => vec![
                    "The current A2UI renderer displays message role and content as plain text; rich formatting and the legacy `copy_message` event are not implemented.".into(),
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
        theme_tokens: Vec::new(),
        geometry: WidgetGeometryContract::default(),
        accessibility: spec.contracts.accessibility.clone(),
        aliases: aliases.into_iter().map(str::to_owned).collect(),
        renderers,
        maturity,
        migrations: Vec::new(),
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
    fn built_in_surface_renderer_metadata_is_exact_or_explicitly_partial() {
        use doofus_ucm::WidgetImplementationMaturity::Partial;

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
                "nested submenus",
            ),
            (
                "ui.scroll_bar",
                None,
                "does not render or operate a scrollbar",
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
            assert_eq!(contract.maturity, Partial, "{id}");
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
    fn screenshot_controls_resolve_to_canonical_ucm_renderer_contracts() {
        use doofus_ucm::WidgetImplementationMaturity::{Implemented, Partial};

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
                Partial,
            ),
            (
                WidgetControl::SpectrumAnalyzer {
                    id: "spectrum".into(),
                    label: "Spectrum".into(),
                    binding_key: "audio.spectrum".into(),
                    bands: 32,
                    falloff_speed: "medium".into(),
                    bar_cap_color: None,
                },
                "ui.audio.spectrum",
                "app_host::ir_renderer::SpectrumAnalyzer",
                Partial,
            ),
            (
                WidgetControl::OscilloscopeSpline {
                    id: "scope".into(),
                    label: "Waveform".into(),
                    binding_key: "audio.waveform".into(),
                    line_width_px: 1.0,
                    line_color: "#ffffff".into(),
                },
                "ui.audio.oscilloscope",
                "app_host::ir_renderer::OscilloscopeSpline",
                Partial,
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
                Partial,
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
                Partial,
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
                doofus_ucm::WidgetImplementationMaturity::Partial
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
}
