//! Backward-compatible URNE v2 projection bridge for `doofus-ucm`.
//!
//! Projects universal capability specifications, dependency edges, and
//! generalized evidence claims into `UrneProjection` (`URNE_VERSION = 2`)
//! without altering existing layout/theme/host node shapes.

use crate::{
    ApplicationIr, DockError, ErrorCode, ThemeIr, URNE_VERSION, UrneEdge, UrneNode, UrneProjection,
};
use doofus_ucm::{CapabilityLibrary, EvidenceLedger, WIDGET_CONTRACT_SCHEMA_VERSION};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Project a validated `CapabilityLibrary` and optional `EvidenceLedger` into
/// a deterministic, acyclic URNE v2 graph.
pub fn project_ucm_to_urne(
    library: &CapabilityLibrary,
    ledger: Option<&EvidenceLedger>,
) -> Result<UrneProjection, DockError> {
    if let Some(ledger) = ledger {
        ledger
            .validate()
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, "ucm.evidence"))?;
    }

    let mut projection = UrneProjection {
        version: URNE_VERSION,
        nodes: Vec::new(),
        edges: Vec::new(),
        diagnostics: Vec::new(),
        sources: BTreeMap::from([(
            "doofus.ucm".into(),
            "Universal Capability Library (read-only projection)".into(),
        )]),
    };

    let library_id = format!("ucm_library:v{}", library.schema_version);
    projection.nodes.push(UrneNode {
        id: library_id.clone(),
        node_type: "ucm_library".into(),
        label: "Universal Capability Library".into(),
        state: "declared".into(),
        source: "doofus.ucm".into(),
        source_ref: format!("v{}", library.schema_version),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        metadata: serde_json::json!({
            "schema_version": library.schema_version,
            "capability_count": library.capabilities.len(),
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
        provenance: Map::new(),
    });

    let mut capability_node_ids = BTreeMap::<String, String>::new();
    for (id, spec) in &library.capabilities {
        spec.validate()
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, id.as_str()))?;
        let node_id = format!("ucm_capability:{}", hex_key(id));
        capability_node_ids.insert(id.clone(), node_id.clone());

        let mut metadata = Map::new();
        metadata.insert("capability_id".into(), Value::String(spec.id.clone()));
        metadata.insert("version".into(), Value::String(spec.version.clone()));
        metadata.insert(
            "domain".into(),
            serde_json::to_value(spec.domain).unwrap_or(Value::Null),
        );
        metadata.insert(
            "kind".into(),
            serde_json::to_value(spec.kind).unwrap_or(Value::Null),
        );
        metadata.insert("provides".into(), serde_json::json!(spec.provides));
        metadata.insert("requires".into(), serde_json::json!(spec.requires));
        metadata.insert(
            "implementations".into(),
            serde_json::to_value(&spec.implementations).unwrap_or(Value::Null),
        );
        let widget_contract = spec.widget_contract().map_err(|msg| {
            DockError::new(ErrorCode::SchemaError, msg, format!("{id}.widget_contract"))
        })?;
        if let Some(contract) = widget_contract {
            let contract_value = serde_json::to_value(contract).map_err(|error| {
                DockError::new(
                    ErrorCode::SchemaError,
                    format!("Unable to serialize canonical widget contract: {error}"),
                    format!("{id}.widget_contract"),
                )
            })?;
            metadata.insert(
                "ucm_widget_contract".into(),
                serde_json::json!({
                    "schema_version": WIDGET_CONTRACT_SCHEMA_VERSION,
                    "contract": contract_value,
                }),
            );
        }
        if let Ok(sha) = spec.content_sha256() {
            metadata.insert("content_sha256".into(), Value::String(sha));
        }

        let mut provenance = Map::new();
        if let Some(prov) = &spec.provenance
            && let Ok(val) = serde_json::to_value(prov)
            && let Some(obj) = val.as_object()
        {
            provenance = obj.clone();
        }

        let state = ledger
            .map(|l| l.status_of(&spec.id))
            .or_else(|| spec.evidence.first().map(|e| e.status))
            .map(|s| {
                serde_json::to_value(s)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_else(|| "unknown".into())
            })
            .unwrap_or_else(|| "declared".into());

        projection.nodes.push(UrneNode {
            id: node_id.clone(),
            node_type: "ucm_capability".into(),
            label: spec.name.clone(),
            state,
            source: "doofus.ucm".into(),
            source_ref: spec.id.clone(),
            parent_ids: vec![library_id.clone()],
            child_ids: Vec::new(),
            metadata,
            provenance,
        });
        projection.edges.push(UrneEdge {
            source: library_id.clone(),
            target: node_id,
            edge_type: "contains_capability".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
    }

    for (id, spec) in &library.capabilities {
        let source_node = &capability_node_ids[id];
        for req in &spec.requires {
            if let Some(target_node) = capability_node_ids.get(req) {
                projection.edges.push(UrneEdge {
                    source: source_node.clone(),
                    target: target_node.clone(),
                    edge_type: "requires_capability".into(),
                    metadata: Map::new(),
                    provenance: Map::new(),
                });
            }
        }
    }

    normalize_ucm_links(&mut projection);
    Ok(projection)
}

/// Project a validated `ThemeIr` alongside the discovered UCM `CapabilityLibrary`
/// into an acyclic URNE v2 graph covering components, layers, materials, strategy
/// decisions, and unresolved capabilities.
pub fn project_theme_ir_to_urne(
    theme_ir: &ThemeIr,
    library: Option<&CapabilityLibrary>,
) -> Result<UrneProjection, DockError> {
    theme_ir
        .validate()
        .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, "theme_ir"))?;

    let mut projection = match library {
        Some(lib) => project_ucm_to_urne(lib, None)?,
        None => UrneProjection {
            version: URNE_VERSION,
            nodes: Vec::new(),
            edges: Vec::new(),
            diagnostics: Vec::new(),
            sources: BTreeMap::new(),
        },
    };
    projection.sources.insert(
        "doofus.theme_ir".into(),
        format!("Compiled ThemeIr ({})", theme_ir.theme_id),
    );

    let cap_node_lookup: BTreeMap<String, String> = library
        .map(|lib| {
            lib.capabilities
                .keys()
                .map(|id| (id.clone(), format!("ucm_capability:{}", hex_key(id))))
                .collect()
        })
        .unwrap_or_default();

    let theme_node_id = format!("theme_ir:{}", hex_key(&theme_ir.theme_id));
    projection.nodes.push(UrneNode {
        id: theme_node_id.clone(),
        node_type: "theme_ir".into(),
        label: theme_ir.name.clone(),
        state: "compiled".into(),
        source: "doofus.theme_ir".into(),
        source_ref: theme_ir.theme_id.clone(),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        metadata: serde_json::json!({
            "theme_id": theme_ir.theme_id,
            "schema_version": theme_ir.schema_version,
            "component_count": theme_ir.components.len(),
            "material_count": theme_ir.materials.len(),
            "strategy_count": theme_ir.strategy_decisions.len(),
            "unresolved_capabilities": theme_ir.unresolved_capabilities,
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
        provenance: Map::new(),
    });

    let mut material_nodes = BTreeMap::<String, String>::new();
    for (mat_id, mat) in &theme_ir.materials {
        let node_id = format!("theme_material:{}", hex_key(mat_id));
        material_nodes.insert(mat_id.clone(), node_id.clone());
        projection.nodes.push(UrneNode {
            id: node_id.clone(),
            node_type: "theme_material".into(),
            label: mat_id.clone(),
            state: "compiled".into(),
            source: "doofus.theme_ir".into(),
            source_ref: mat_id.clone(),
            parent_ids: vec![theme_node_id.clone()],
            child_ids: Vec::new(),
            metadata: serde_json::json!({
                "update_policy": mat.update_policy,
                "required_capabilities": mat.required_capabilities,
                "fallback_material_id": mat.fallback_material_id,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: theme_node_id.clone(),
            target: node_id,
            edge_type: "defines_material".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
    }

    for (comp_id, comp) in &theme_ir.components {
        let comp_node_id = format!("theme_component:{}", hex_key(comp_id));
        let strategy = theme_ir
            .strategy_decisions
            .iter()
            .find(|s| s.component_id == *comp_id)
            .map(|s| serde_json::to_value(s.selected).unwrap_or(Value::Null))
            .unwrap_or(Value::Null);
        projection.nodes.push(UrneNode {
            id: comp_node_id.clone(),
            node_type: "theme_component".into(),
            label: comp.component_id.clone(),
            state: "compiled".into(),
            source: "doofus.theme_ir".into(),
            source_ref: comp.ucm_id.clone(),
            parent_ids: vec![theme_node_id.clone()],
            child_ids: Vec::new(),
            metadata: serde_json::json!({
                "component_id": comp.component_id,
                "ucm_id": comp.ucm_id,
                "role": comp.role,
                "layer_count": comp.layers.len(),
                "state_count": comp.state_layers.len(),
                "selected_strategy": strategy,
                "reference_regions": comp.reference_regions.len(),
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: theme_node_id.clone(),
            target: comp_node_id.clone(),
            edge_type: "contains_component".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
        if let Some(ucm_node_id) = cap_node_lookup.get(&comp.ucm_id) {
            projection.edges.push(UrneEdge {
                source: comp_node_id.clone(),
                target: ucm_node_id.clone(),
                edge_type: "implements_ucm_component".into(),
                metadata: Map::new(),
                provenance: Map::new(),
            });
        }
        for layer in comp
            .layers
            .iter()
            .chain(comp.state_layers.values().flatten())
        {
            if let Some(mat_id) = &layer.material_id
                && let Some(mat_node_id) = material_nodes.get(mat_id)
            {
                projection.edges.push(UrneEdge {
                    source: comp_node_id.clone(),
                    target: mat_node_id.clone(),
                    edge_type: "uses_material".into(),
                    metadata: serde_json::json!({
                        "layer_id": layer.id,
                        "anatomy_slot": layer.anatomy_slot,
                    })
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
                    provenance: Map::new(),
                });
            }
        }
    }

    normalize_ucm_links(&mut projection);
    Ok(projection)
}

/// Project a validated `ApplicationIr` into an acyclic URNE v2 graph covering layout,
/// typed state, finite state machines, commands, data-flow pipelines, control bindings,
/// and permission boundaries (`P15-11`).
pub fn project_application_ir_to_urne(app: &ApplicationIr) -> Result<UrneProjection, DockError> {
    app.validate()
        .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, app.app_id.as_str()))?;

    let mut projection = UrneProjection {
        version: URNE_VERSION,
        nodes: Vec::new(),
        edges: Vec::new(),
        diagnostics: Vec::new(),
        sources: BTreeMap::from([(
            "doofus.app".into(),
            "Compiled ApplicationIR Projection".into(),
        )]),
    };

    let root_id = format!("app_root:{}", hex_key(&app.app_id));
    projection.nodes.push(UrneNode {
        id: root_id.clone(),
        node_type: "app_root".into(),
        label: app.name.clone(),
        state: "compiled".into(),
        source: "doofus.app".into(),
        source_ref: app.app_id.clone(),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        metadata: serde_json::json!({
            "theme_id": app.theme_id,
            "domain": app.semantic_spec.inferred_domain,
            "version": app.version,
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
        provenance: Map::new(),
    });

    let layout_id = format!("app_layout:{}", hex_key(&app.layout_ir.layout_id));
    projection.nodes.push(UrneNode {
        id: layout_id.clone(),
        node_type: "app_layout".into(),
        label: app.layout_ir.workspace_title.clone(),
        state: "validated".into(),
        source: "doofus.app".into(),
        source_ref: app.layout_ir.layout_id.clone(),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        metadata: Map::new(),
        provenance: Map::new(),
    });
    projection.edges.push(UrneEdge {
        source: root_id.clone(),
        target: layout_id,
        edge_type: "owns_layout".into(),
        metadata: Map::new(),
        provenance: Map::new(),
    });

    let mut state_nodes = BTreeMap::new();
    for field in &app.state_fields {
        let nid = format!("app_state_field:{}", hex_key(&field.id));
        state_nodes.insert(field.id.clone(), nid.clone());
        projection.nodes.push(UrneNode {
            id: nid.clone(),
            node_type: "app_state_field".into(),
            label: field.id.clone(),
            state: if field.persistent {
                "persistent"
            } else {
                "transient"
            }
            .into(),
            source: "doofus.app".into(),
            source_ref: field.id.clone(),
            parent_ids: Vec::new(),
            child_ids: Vec::new(),
            metadata: serde_json::json!({ "unit": field.unit })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: root_id.clone(),
            target: nid,
            edge_type: "defines_state".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
    }

    for fsm in &app.state_machines {
        let nid = format!("app_state_machine:{}", hex_key(&fsm.id));
        projection.nodes.push(UrneNode {
            id: nid.clone(),
            node_type: "app_state_machine".into(),
            label: fsm.id.clone(),
            state: fsm.initial_state.clone(),
            source: "doofus.app".into(),
            source_ref: fsm.id.clone(),
            parent_ids: Vec::new(),
            child_ids: Vec::new(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: root_id.clone(),
            target: nid,
            edge_type: "defines_machine".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
    }

    let mut cmd_nodes = BTreeMap::new();
    for cmd in &app.commands {
        let nid = format!("app_command:{}", hex_key(&cmd.id));
        cmd_nodes.insert(cmd.id.clone(), nid.clone());
        projection.nodes.push(UrneNode {
            id: nid.clone(),
            node_type: "app_command".into(),
            label: cmd.id.clone(),
            state: "declared".into(),
            source: "doofus.app".into(),
            source_ref: cmd.id.clone(),
            parent_ids: Vec::new(),
            child_ids: Vec::new(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: root_id.clone(),
            target: nid,
            edge_type: "handles_command".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
    }

    let mut df_nodes = BTreeMap::new();
    for node in &app.data_flow_nodes {
        let nid = format!("app_dataflow_node:{}", hex_key(&node.id));
        df_nodes.insert(node.id.clone(), nid.clone());
        projection.nodes.push(UrneNode {
            id: nid.clone(),
            node_type: "app_dataflow_node".into(),
            label: node.id.clone(),
            state: if node.streaming { "streaming" } else { "batch" }.into(),
            source: "doofus.app".into(),
            source_ref: node.id.clone(),
            parent_ids: Vec::new(),
            child_ids: Vec::new(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: root_id.clone(),
            target: nid,
            edge_type: "contains_dataflow_node".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
    }
    for edge in &app.data_flow_edges {
        if let (Some(src), Some(dst)) = (df_nodes.get(&edge.from_node), df_nodes.get(&edge.to_node))
        {
            projection.edges.push(UrneEdge {
                source: src.clone(),
                target: dst.clone(),
                edge_type: "flows_to".into(),
                metadata: serde_json::json!({ "unit": edge.unit })
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
                provenance: Map::new(),
            });
        }
    }

    for binding in &app.bindings {
        let nid = format!("app_binding:{}", hex_key(&binding.control_id));
        projection.nodes.push(UrneNode {
            id: nid.clone(),
            node_type: "app_binding".into(),
            label: binding.label.clone(),
            state: "bound".into(),
            source: "doofus.app".into(),
            source_ref: binding.control_id.clone(),
            parent_ids: Vec::new(),
            child_ids: Vec::new(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: root_id.clone(),
            target: nid.clone(),
            edge_type: "binds_control".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
        if let Some(fid) = &binding.state_field_id
            && let Some(fnid) = state_nodes.get(fid)
        {
            projection.edges.push(UrneEdge {
                source: nid.clone(),
                target: fnid.clone(),
                edge_type: "reads_writes_state".into(),
                metadata: Map::new(),
                provenance: Map::new(),
            });
        }
        if let Some(cid) = &binding.on_trigger_command
            && let Some(cnid) = cmd_nodes.get(cid)
        {
            projection.edges.push(UrneEdge {
                source: nid,
                target: cnid.clone(),
                edge_type: "invokes_command".into(),
                metadata: Map::new(),
                provenance: Map::new(),
            });
        }
    }

    for perm in &app.permissions {
        let nid = format!("app_permission:{}", hex_key(&perm.permission_id));
        projection.nodes.push(UrneNode {
            id: nid.clone(),
            node_type: "app_permission".into(),
            label: perm.permission_id.clone(),
            state: serde_json::to_value(perm.policy)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_else(|| "denied".into()),
            source: "doofus.app".into(),
            source_ref: perm.permission_id.clone(),
            parent_ids: Vec::new(),
            child_ids: Vec::new(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: root_id.clone(),
            target: nid,
            edge_type: "declares_permission".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
    }

    normalize_ucm_links(&mut projection);
    Ok(projection)
}

fn normalize_ucm_links(projection: &mut UrneProjection) {
    let mut parents: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut children: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for edge in &projection.edges {
        children
            .entry(edge.source.clone())
            .or_default()
            .insert(edge.target.clone());
        parents
            .entry(edge.target.clone())
            .or_default()
            .insert(edge.source.clone());
    }
    for node in &mut projection.nodes {
        node.parent_ids = parents
            .remove(&node.id)
            .map(|s| s.into_iter().collect())
            .unwrap_or_default();
        node.child_ids = children
            .remove(&node.id)
            .map(|s| s.into_iter().collect())
            .unwrap_or_default();
    }
    projection.nodes.sort_by(|a, b| a.id.cmp(&b.id));
    projection.edges.sort_by(|a, b| {
        (&a.edge_type, &a.source, &a.target).cmp(&(&b.edge_type, &b.source, &b.target))
    });
}

fn hex_key(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofus_ucm::{
        CapabilityContracts, CapabilityDomain, CapabilityKind, CapabilitySpec, EvidenceClaim,
        EvidenceRecord, EvidenceSourceKind, EvidenceStatus, UCM_SCHEMA_VERSION,
        WIDGET_SCHEMA_EXTENSION_KEY,
    };

    #[test]
    fn projects_ucm_library_and_evidence_into_urne_v2() {
        let mut lib = CapabilityLibrary::new();
        lib.register(CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.tab".into(),
            version: "1.0.0".into(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Docking Tab".into(),
            role: Some("tab".into()),
            provides: vec!["ui.tab.activate".into()],
            requires: vec![],
            implementations: vec![],
            contracts: CapabilityContracts::default(),
            evidence: vec![],
            provenance: None,
        })
        .unwrap();
        let widget = crate::discover_doofusdock_capabilities()
            .unwrap()
            .get("ui.slider")
            .unwrap()
            .clone();
        lib.register(widget).unwrap();

        let mut ledger = EvidenceLedger::default();
        ledger
            .record(EvidenceClaim {
                claim: "ui.docking.tab".into(),
                status: EvidenceStatus::Verified,
                confidence: Some(1.0),
                evidence: vec![EvidenceRecord {
                    kind: EvidenceSourceKind::ImplementationTest,
                    asset_digest: None,
                    bounds: None,
                    detector: None,
                    detector_version: None,
                    license: None,
                    detail: "tab_strip_contract".into(),
                }],
            })
            .unwrap();

        let urne = project_ucm_to_urne(&lib, Some(&ledger)).unwrap();
        assert_eq!(urne.version, URNE_VERSION);
        let tab_node = urne
            .nodes
            .iter()
            .find(|n| n.source_ref == "ui.docking.tab")
            .unwrap();
        assert_eq!(tab_node.state, "verified");
        assert!(tab_node.metadata.contains_key("content_sha256"));
        assert!(!tab_node.metadata.contains_key("ucm_widget_contract"));
        let slider_node = urne
            .nodes
            .iter()
            .find(|node| node.source_ref == "ui.slider")
            .unwrap();
        let widget = &slider_node.metadata["ucm_widget_contract"];
        assert_eq!(widget["schema_version"], WIDGET_CONTRACT_SCHEMA_VERSION);
        assert_eq!(widget["contract"]["capability_id"], "ui.slider");
        assert_eq!(
            widget["contract"]["properties"]["track_width_px"]["value_type"],
            "number"
        );
        assert_eq!(
            widget["contract"]["properties"]["track_width_px"]["constraints"]["maximum"],
            8192.0
        );
        assert_eq!(
            widget["contract"]["state_axes"][0]["dimension"],
            "interaction"
        );
        assert!(
            widget["contract"]["events"]
                .as_array()
                .unwrap()
                .iter()
                .any(|event| event["id"] == "ui.slider.adjust")
        );
        assert!(
            widget["contract"]["aliases"]
                .as_array()
                .unwrap()
                .iter()
                .any(|alias| alias == "SliderFader")
        );
        assert_eq!(widget["contract"]["renderers"][0]["backend"], "egui");
        assert_eq!(widget["contract"]["maturity"], "implemented");
        assert_eq!(widget["contract"]["accessibility"]["role"], "slider");
        let serialized = serde_json::to_value(&urne).unwrap();
        let top_level = serialized.as_object().unwrap();
        assert_eq!(top_level.len(), 5);
        assert!(top_level.contains_key("version"));
        assert_eq!(urne, project_ucm_to_urne(&lib, Some(&ledger)).unwrap());

        let mut malformed = crate::discover_doofusdock_capabilities().unwrap();
        let mut slider = malformed.get("ui.slider").unwrap().clone();
        let schema = slider.contracts.input_schema.as_mut().unwrap();
        schema[WIDGET_SCHEMA_EXTENSION_KEY]["aliases"] = serde_json::json!(["Slider", "Slider"]);
        malformed.capabilities.insert("ui.slider".into(), slider);
        let error = project_ucm_to_urne(&malformed, None).unwrap_err();
        assert!(error.message.contains("aliases must be valid and unique"));
        assert!(error.context.contains("ui.slider"));
    }
}
