//! Read-only URNE v2 projection for active A2UI v1.0 surfaces.

use crate::a2ui::protocol::A2uiPlacement;
use crate::a2ui::surface::A2uiSurfaceAdapter;
use crate::{URNE_VERSION, UrneEdge, UrneNode, UrneProjection};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

const A2UI_URNE_SOURCE: &str = "doofusdock.a2ui";

/// Project all active A2UI surfaces and catalog metadata into a deterministic URNE v2 graph.
pub fn project_a2ui_surfaces_to_urne(adapter: &A2uiSurfaceAdapter) -> UrneProjection {
    let catalog = adapter.catalog();
    let catalog_node_id = format!("a2ui.catalog:{}", catalog.protocol_version);

    let mut projection = UrneProjection {
        version: URNE_VERSION,
        nodes: Vec::new(),
        edges: Vec::new(),
        diagnostics: Vec::new(),
        sources: BTreeMap::from([(
            A2UI_URNE_SOURCE.to_owned(),
            "Active A2UI v1.0 runtime surfaces (read-only projection)".to_owned(),
        )]),
    };

    let mut surface_node_ids = Vec::new();
    for surface in adapter.surfaces().values() {
        surface_node_ids.push(format!("a2ui.surface:{}", surface.surface_id));
    }

    let mut cat_meta = Map::new();
    cat_meta.insert(
        "protocol_version".into(),
        Value::String(catalog.protocol_version.clone()),
    );
    cat_meta.insert(
        "catalog_sha256".into(),
        Value::String(catalog.catalog_sha256.clone()),
    );
    cat_meta.insert(
        "component_count".into(),
        Value::from(catalog.components.len()),
    );
    cat_meta.insert(
        "surface_count".into(),
        Value::from(adapter.surfaces().len()),
    );

    projection.nodes.push(UrneNode {
        id: catalog_node_id.clone(),
        node_type: "a2ui_catalog".into(),
        label: format!("A2UI {} Catalog", catalog.protocol_version),
        state: "active".into(),
        source: A2UI_URNE_SOURCE.into(),
        source_ref: catalog.catalog_sha256.clone(),
        parent_ids: Vec::new(),
        child_ids: surface_node_ids,
        metadata: cat_meta,
        provenance: Map::new(),
    });

    for surface in adapter.surfaces().values() {
        let surface_node_id = format!("a2ui.surface:{}", surface.surface_id);
        let mode_str = serde_json::to_value(surface.placement.mode())
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_else(|| "unknown".into());

        let mut meta = Map::new();
        meta.insert(
            "surface_id".into(),
            Value::String(surface.surface_id.clone()),
        );
        meta.insert("mode".into(), Value::String(mode_str.clone()));
        meta.insert("revision".into(), Value::from(surface.revision));
        meta.insert(
            "component_count".into(),
            Value::from(surface.components.len()),
        );
        meta.insert("panel_id".into(), Value::String(surface.panel_id.0.clone()));
        if let Some(ref win) = surface.floating_window_id {
            meta.insert("floating_window_id".into(), Value::String(win.0.clone()));
        }
        if let Some(ref root) = surface.root_id {
            meta.insert("root_component_id".into(), Value::String(root.clone()));
        }
        if let Some(ref role) = surface.role {
            meta.insert("role".into(), Value::String(role.clone()));
        }
        if let A2uiPlacement::Inline {
            conversation_id,
            turn_id,
            max_height_px,
        } = &surface.placement
        {
            meta.insert(
                "conversation_id".into(),
                Value::String(conversation_id.clone()),
            );
            if let Some(tid) = turn_id {
                meta.insert("turn_id".into(), Value::String(tid.clone()));
            }
            if let Some(h) = max_height_px {
                meta.insert("max_height_px".into(), Value::from(*h));
            }
        }

        projection.nodes.push(UrneNode {
            id: surface_node_id.clone(),
            node_type: "a2ui_surface".into(),
            label: surface.title.clone(),
            state: mode_str,
            source: A2UI_URNE_SOURCE.into(),
            source_ref: surface.surface_id.clone(),
            parent_ids: vec![catalog_node_id.clone()],
            child_ids: Vec::new(),
            metadata: meta,
            provenance: Map::new(),
        });

        projection.edges.push(UrneEdge {
            source: catalog_node_id.clone(),
            target: surface_node_id.clone(),
            edge_type: "contains".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
        projection.edges.push(UrneEdge {
            source: surface_node_id,
            target: catalog_node_id.clone(),
            edge_type: "uses_catalog".into(),
            metadata: Map::new(),
            provenance: Map::new(),
        });
    }

    projection
}

/// Verify an A2UI URNE projection contains zero duplicate node IDs or dangling edge endpoints.
pub fn validate_a2ui_urne_projection(projection: &UrneProjection) -> Result<(), String> {
    if projection.version != URNE_VERSION {
        return Err(format!(
            "Unsupported URNE version {}; expected {URNE_VERSION}.",
            projection.version
        ));
    }
    let mut node_ids = BTreeSet::new();
    for n in &projection.nodes {
        if !node_ids.insert(n.id.as_str()) {
            return Err(format!("Duplicate URNE node id '{}'.", n.id));
        }
    }
    for e in &projection.edges {
        if !node_ids.contains(e.source.as_str()) || !node_ids.contains(e.target.as_str()) {
            return Err(format!(
                "Dangling URNE edge '{}' -> '{}'.",
                e.source, e.target
            ));
        }
    }
    Ok(())
}
