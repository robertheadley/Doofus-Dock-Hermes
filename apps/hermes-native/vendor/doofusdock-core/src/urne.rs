//! Lossless URNE v2 projection of canonical DoofusDock layouts.
//!
//! URNE is a projection format, not the authoritative layout store.  This module
//! keeps the layout document authoritative and emits the existing URNE envelope
//! (`nodes`, `edges`, `diagnostics`, `sources`) with the shared UI-composition
//! node vocabulary. DoofusDock-specific layout state lives in node metadata.
use crate::{DockError, LayoutDocument, Node, NodeKind, NodePtr, validate_layout};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

pub const URNE_ENGINE: &str = "urne";
pub const URNE_VERSION: u32 = 2;
const SOURCE: &str = "doofusdock.layout";

mod capabilities;
#[cfg(test)]
#[path = "urne/tests.rs"]
mod projection_contract_tests;
mod theme;

use capabilities::*;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UrneNode {
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: String,
    pub label: String,
    pub state: String,
    pub source: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source_ref: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parent_ids: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub child_ids: Vec<String>,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub metadata: Map<String, Value>,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub provenance: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UrneEdge {
    pub source: String,
    pub target: String,
    #[serde(rename = "type")]
    pub edge_type: String,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub metadata: Map<String, Value>,
    #[serde(skip_serializing_if = "Map::is_empty")]
    pub provenance: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UrneDiagnostic {
    pub code: String,
    pub message: String,
    pub source: String,
    pub node_id: String,
}

/// Shape-compatible with Doofus Hermes `ProjectionResult` v1.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UrneProjection {
    /// Version of the serialized projection envelope.
    pub version: u32,
    pub nodes: Vec<UrneNode>,
    pub edges: Vec<UrneEdge>,
    pub diagnostics: Vec<UrneDiagnostic>,
    pub sources: BTreeMap<String, String>,
}

impl UrneProjection {
    /// Produce a deterministic URNE graph from a validated canonical layout.
    /// UI objects use URNE's workspace/layout/region/panel/window vocabulary.
    pub fn from_layout(document: &LayoutDocument) -> Result<Self, DockError> {
        validate_layout(document)?;
        let workspace_id = format!("workspace:{}", hex_key(&document.workspace.0));
        let scope = format!(
            "{}:{}",
            hex_key(&document.workspace.0),
            hex_key(&document.id.0)
        );
        let layout_id = format!("layout:{scope}");
        let mut projection = Self {
            version: URNE_VERSION,
            nodes: Vec::new(),
            edges: Vec::new(),
            diagnostics: Vec::new(),
            sources: BTreeMap::from([(
                SOURCE.to_owned(),
                "validated canonical LayoutDocument (read-only projection)".to_owned(),
            )]),
        };
        let mut workspace_metadata = Map::new();
        workspace_metadata.insert("dock_kind".into(), Value::String("workspace".into()));
        workspace_metadata.insert("source_status".into(), Value::String("active".into()));
        workspace_metadata.insert(
            "workspace_id".into(),
            Value::String(document.workspace.0.clone()),
        );
        projection.nodes.push(urne_node(
            "workspace",
            workspace_id.clone(),
            document.workspace.0.clone(),
            document.workspace.0.clone(),
            vec![],
            vec![layout_id.clone()],
            workspace_metadata,
        ));
        let mut metadata = Map::new();
        metadata.insert("dock_kind".into(), Value::String("layout".into()));
        metadata.insert("source_status".into(), Value::String("canonical".into()));
        metadata.insert(
            "workspace_id".into(),
            Value::String(document.workspace.0.clone()),
        );
        metadata.insert("layout_id".into(), Value::String(document.id.0.clone()));
        metadata.insert(
            "layout_schema_version".into(),
            Value::from(document.schema_version),
        );
        metadata.insert("revision".into(), Value::from(document.revision));
        projection.nodes.push(urne_node(
            "layout",
            layout_id.clone(),
            document.id.0.clone(),
            document.id.0.clone(),
            vec![],
            vec![],
            metadata,
        ));

        let panels: BTreeMap<_, _> = document.panels.iter().map(|p| (&p.id, p)).collect();
        for panel in document.panels.iter() {
            let id = panel_id(&scope, &panel.id.0);
            let mut metadata = Map::new();
            metadata.insert("dock_kind".into(), Value::String("panel".into()));
            metadata.insert("source_status".into(), Value::String("registered".into()));
            metadata.insert("panel_id".into(), Value::String(panel.id.0.clone()));
            metadata.insert("title_key".into(), Value::String(panel.title_key.clone()));
            metadata.insert("icon_key".into(), Value::String(panel.icon_key.clone()));
            metadata.insert(
                "provider_key".into(),
                Value::String(panel.provider_key.clone()),
            );
            metadata.insert(
                "minimum".into(),
                serde_json::json!([panel.minimum.width, panel.minimum.height]),
            );
            metadata.insert(
                "maximum".into(),
                serde_json::json!([panel.maximum.width, panel.maximum.height]),
            );
            metadata.insert("close_policy".into(), Value::from(panel.close_policy as u8));
            metadata.insert(
                "persistence_policy".into(),
                Value::from(panel.persistence as u8),
            );
            metadata.insert(
                "reparent_capability".into(),
                Value::from(panel.reparent as u8),
            );
            metadata.insert("docking".into(), serde_json::json!({
                "allow_tab": panel.docking.allow_tab,
                "allow_split": panel.docking.allow_split,
                "allow_float": panel.docking.allow_float,
                "allow_auto_hide": panel.docking.allow_auto_hide,
                "allowed_edges": panel.docking.allowed_edges.iter().map(|edge| edge_name(*edge)).collect::<Vec<_>>(),
            }));
            projection.nodes.push(urne_node(
                "panel",
                id,
                panel.title_key.clone(),
                panel.id.0.clone(),
                vec![],
                vec![],
                metadata,
            ));
        }
        projection
            .edges
            .push(edge(&workspace_id, &layout_id, Map::new()));

        if let Some(root) = &document.root {
            project_node(root, &scope, &panels, &mut projection)?;
            let root_id = node_id(&scope, root);
            projection
                .edges
                .push(edge(&layout_id, &root_id, Map::new()));
        }
        for (index, window) in document.floating_windows.iter().enumerate() {
            let window_id = format!("window:{scope}:{}", hex_key(&window.id.0));
            let mut metadata = Map::new();
            metadata.insert("dock_kind".into(), Value::String("floating_window".into()));
            metadata.insert("source_status".into(), Value::String("open".into()));
            metadata.insert("window_id".into(), Value::String(window.id.0.clone()));
            metadata.insert(
                "geometry".into(),
                serde_json::json!([
                    window.geometry.x,
                    window.geometry.y,
                    window.geometry.width,
                    window.geometry.height
                ]),
            );
            metadata.insert(
                "monitor_id".into(),
                Value::String(window.monitor_id.clone()),
            );
            metadata.insert("scale".into(), Value::from(window.scale));
            metadata.insert("z_order_hint".into(), Value::from(window.z_order_hint));
            if let Some(scratchpad) = &window.scratchpad {
                metadata.insert(
                    "scratchpad_name".into(),
                    Value::String(scratchpad.name.clone()),
                );
                metadata.insert("scratchpad_visible".into(), Value::Bool(scratchpad.visible));
                metadata.insert(
                    "scratchpad_auto_hide".into(),
                    Value::Bool(scratchpad.auto_hide_on_deactivate),
                );
            }
            projection.nodes.push(urne_node(
                "window",
                window_id.clone(),
                format!("Floating window {}", index + 1),
                window.id.0.clone(),
                vec![layout_id.clone()],
                vec![],
                metadata,
            ));
            projection
                .edges
                .push(edge(&layout_id, &window_id, Map::new()));
            project_node(&window.root, &scope, &panels, &mut projection)?;
            let root_id = node_id(&scope, &window.root);
            projection
                .edges
                .push(edge(&window_id, &root_id, Map::new()));
        }
        for closed in &document.closed_panels {
            add_panel_state(&mut projection, &scope, closed, "closed")?;
            projection
                .edges
                .push(edge(&layout_id, &panel_id(&scope, &closed.0), Map::new()));
        }
        for hidden in &document.auto_hide_panels {
            add_panel_state(&mut projection, &scope, &hidden.panel, "auto_hide")?;
            projection.edges.push(edge(
                &layout_id,
                &panel_id(&scope, &hidden.panel.0),
                Map::new(),
            ));
            if let Some(panel_node) = projection
                .nodes
                .iter_mut()
                .find(|n| n.id == panel_id(&scope, &hidden.panel.0))
            {
                panel_node.metadata.insert(
                    "auto_hide_edge".into(),
                    Value::String(format!("{:?}", hidden.edge).to_lowercase()),
                );
            }
        }
        if let Some(panel) = &document.maximized_panel
            && let Some(layout) = projection.nodes.iter_mut().find(|n| n.id == layout_id)
        {
            layout
                .metadata
                .insert("maximized_panel_id".into(), Value::String(panel.0.clone()));
        }
        normalize_links(&mut projection);
        projection.nodes.sort_by(|a, b| {
            (a.node_type.as_str(), a.id.as_str()).cmp(&(b.node_type.as_str(), b.id.as_str()))
        });
        projection.edges.sort_by(|a, b| {
            (a.edge_type.as_str(), a.source.as_str(), a.target.as_str()).cmp(&(
                b.edge_type.as_str(),
                b.source.as_str(),
                b.target.as_str(),
            ))
        });
        projection.diagnostics.sort_by(|a, b| {
            (&a.code, &a.node_id, &a.message).cmp(&(&b.code, &b.node_id, &b.message))
        });
        Ok(projection)
    }

    /// Add a validated window-rule policy to a workspace projection. Rules
    /// remain a separate policy source and are never presented as committed
    /// layout facts.
    pub fn with_window_rules(
        mut self,
        workspace: &crate::WorkspaceId,
        rules: &crate::WindowRuleSet,
    ) -> Result<Self, DockError> {
        rules.validate()?;
        let workspace_node = self.nodes.iter().find(|node| {
            node.metadata.get("dock_kind").and_then(Value::as_str) == Some("workspace")
                && node.metadata.get("workspace_id").and_then(Value::as_str)
                    == Some(workspace.0.as_str())
        });
        let Some(workspace_node) = workspace_node else {
            return Err(DockError::new(
                crate::ErrorCode::NotFound,
                "Window-rule projection requires the matching workspace node.",
                &workspace.0,
            ));
        };
        let workspace_node_id = workspace_node.id.clone();
        let set_id = format!("window_rule_set:{}", hex_key(&workspace.0));
        if self.nodes.iter().any(|node| node.id == set_id) {
            return Err(DockError::new(
                crate::ErrorCode::Conflict,
                "A window-rule set is already attached to this workspace projection.",
                &workspace.0,
            ));
        }
        let mut set_metadata = Map::new();
        set_metadata.insert("dock_kind".into(), Value::String("window_rule_set".into()));
        set_metadata.insert(
            "source_status".into(),
            Value::String("validated_policy".into()),
        );
        set_metadata.insert("workspace_id".into(), Value::String(workspace.0.clone()));
        set_metadata.insert("schema_version".into(), Value::from(rules.schema_version));
        set_metadata.insert("rule_count".into(), Value::from(rules.rules.len()));
        let mut set_node = urne_node(
            "policy_set",
            set_id.clone(),
            format!("Window rules ({})", workspace.0),
            workspace.0.clone(),
            vec![],
            vec![],
            set_metadata,
        );
        set_node.source = "doofusdock.window_rules".into();
        self.nodes.push(set_node);
        self.edges
            .push(typed_edge(&workspace_node_id, &set_id, "has_policy"));

        let rule_ids = rules
            .rules
            .iter()
            .map(|rule| {
                (
                    rule.id.as_str(),
                    format!(
                        "window_rule:{}:{}",
                        hex_key(&workspace.0),
                        hex_key(&rule.id)
                    ),
                )
            })
            .collect::<BTreeMap<_, _>>();
        for rule in &rules.rules {
            let id = &rule_ids[rule.id.as_str()];
            let mut metadata = Map::new();
            metadata.insert("dock_kind".into(), Value::String("window_rule".into()));
            metadata.insert("enabled".into(), Value::Bool(rule.enabled));
            metadata.insert("priority".into(), Value::from(rule.priority));
            metadata.insert(
                "predicate".into(),
                serde_json::to_value(&rule.predicate).map_err(|error| {
                    DockError::new(
                        crate::ErrorCode::SerializationError,
                        "Window rule predicate projection failed.",
                        error.to_string(),
                    )
                })?,
            );
            metadata.insert(
                "event_kinds".into(),
                serde_json::to_value(&rule.event_kinds).map_err(|error| {
                    DockError::new(
                        crate::ErrorCode::SerializationError,
                        "Window rule event triggers could not be projected.",
                        error.to_string(),
                    )
                })?,
            );
            metadata.insert(
                "actions".into(),
                serde_json::to_value(&rule.actions).map_err(|error| {
                    DockError::new(
                        crate::ErrorCode::SerializationError,
                        "Window rule action projection failed.",
                        error.to_string(),
                    )
                })?,
            );
            metadata.insert(
                "override_ids".into(),
                serde_json::to_value(&rule.overrides).map_err(|error| {
                    DockError::new(
                        crate::ErrorCode::SerializationError,
                        "Window rule override projection failed.",
                        error.to_string(),
                    )
                })?,
            );
            let mut rule_node = urne_node(
                "policy",
                id.clone(),
                rule.id.clone(),
                rule.id.clone(),
                vec![],
                vec![],
                metadata,
            );
            rule_node.source = "doofusdock.window_rules".into();
            self.nodes.push(rule_node);
            self.edges.push(typed_edge(&set_id, id, "contains_rule"));
        }
        for rule in &rules.rules {
            let source = &rule_ids[rule.id.as_str()];
            for overridden in &rule.overrides {
                let target = &rule_ids[overridden.as_str()];
                self.edges
                    .push(typed_edge(source, target, "overrides_rule"));
            }
        }
        self.sources.insert(
            "doofusdock.window_rules".into(),
            "validated declarative policy definitions (read-only projection)".into(),
        );
        finish_projection(&mut self, "window-rule-projection")?;
        Ok(self)
    }

    /// Attach workspace lifecycle metadata separately from each canonical
    /// workspace layout tree.
    pub fn with_workspace_catalog(
        mut self,
        catalog: &crate::WorkspaceCatalog,
    ) -> Result<Self, DockError> {
        catalog.validate()?;
        let catalog_id = "workspace_catalog:v1".to_owned();
        if self.nodes.iter().any(|node| node.id == catalog_id) {
            return Err(DockError::new(
                crate::ErrorCode::Conflict,
                "A workspace catalog is already attached to this projection.",
                catalog_id,
            ));
        }
        let mut metadata = Map::new();
        metadata.insert(
            "dock_kind".into(),
            Value::String("workspace_catalog".into()),
        );
        metadata.insert("schema_version".into(), Value::from(catalog.schema_version));
        metadata.insert(
            "workspace_count".into(),
            Value::from(catalog.workspaces.len()),
        );
        metadata.insert(
            "active_workspace_id".into(),
            catalog
                .active
                .as_ref()
                .map_or(Value::Null, |workspace| Value::String(workspace.0.clone())),
        );
        self.nodes.push(urne_node(
            "workspace_catalog",
            catalog_id.clone(),
            "Workspaces".into(),
            "workspace_catalog".into(),
            vec![],
            vec![],
            metadata,
        ));
        for (order, id) in catalog.order.iter().enumerate() {
            let workspace = &catalog.workspaces[id];
            let node_id = format!("workspace_context:{}", hex_key(&id.0));
            let mut metadata = Map::new();
            metadata.insert(
                "dock_kind".into(),
                Value::String("workspace_context".into()),
            );
            metadata.insert("workspace_id".into(), Value::String(id.0.clone()));
            metadata.insert("archived".into(), Value::Bool(workspace.archived));
            metadata.insert("order".into(), Value::from(order));
            if let Some(template) = &workspace.template_source {
                metadata.insert("template_source".into(), Value::String(template.0.clone()));
            }
            self.nodes.push(urne_node(
                "workspace_context",
                node_id.clone(),
                workspace.title.clone(),
                id.0.clone(),
                vec![],
                vec![],
                metadata,
            ));
            self.edges
                .push(typed_edge(&catalog_id, &node_id, "contains_workspace"));
            if let Some(template) = &workspace.template_source {
                let source_id = format!("workspace_context:{}", hex_key(&template.0));
                self.edges
                    .push(typed_edge(&node_id, &source_id, "uses_layout_template"));
            }
        }
        self.sources.insert(
            "doofusdock.workspaces".into(),
            "validated workspace lifecycle catalog (read-only projection)".into(),
        );
        finish_projection(&mut self, "workspace-catalog-projection")?;
        Ok(self)
    }

    /// Attach a bounded immutable event batch to the matching workspace as a
    /// separate operational-facts projection. These event nodes are derived
    /// observations, never canonical layout state.
    pub fn with_framework_events(
        mut self,
        workspace: &crate::WorkspaceId,
        events: &[crate::FrameworkEvent],
    ) -> Result<Self, DockError> {
        if events.len() > 256 {
            return Err(DockError::new(
                crate::ErrorCode::ResourceLimit,
                "Framework event projection exceeds its 256-event limit.",
                events.len().to_string(),
            ));
        }
        let workspace_node = self.nodes.iter().find(|node| {
            node.metadata.get("dock_kind").and_then(Value::as_str) == Some("workspace")
                && node.metadata.get("workspace_id").and_then(Value::as_str)
                    == Some(workspace.0.as_str())
        });
        let Some(workspace_node) = workspace_node else {
            return Err(DockError::new(
                crate::ErrorCode::NotFound,
                "Framework event projection requires the matching workspace node.",
                &workspace.0,
            ));
        };
        let workspace_node_id = workspace_node.id.clone();
        let stream_id = format!("framework_event_stream:{}", hex_key(&workspace.0));
        if self.nodes.iter().any(|node| node.id == stream_id) {
            return Err(DockError::new(
                crate::ErrorCode::Conflict,
                "Framework events are already attached to this workspace projection.",
                &workspace.0,
            ));
        }
        let mut sequence_ids = HashSet::new();
        for event in events {
            if event.id.0 == 0
                || event.sequence == 0
                || event.id.0 != event.sequence
                || event.revision == 0
                || event.command.is_empty()
                || event.command.0.len() > 128
                || !sequence_ids.insert(event.sequence)
                || event.payload.len() > 32
                || event.payload.iter().any(|(key, value)| {
                    key.is_empty()
                        || key.len() > 64
                        || !key
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || "_.:-".contains(ch))
                        || value.len() > 512
                        || value.chars().any(char::is_control)
                })
            {
                return Err(DockError::new(
                    crate::ErrorCode::SchemaError,
                    "Framework event identity or payload is invalid.",
                    event.sequence.to_string(),
                ));
            }
        }
        let mut stream_metadata = Map::new();
        stream_metadata.insert(
            "dock_kind".into(),
            Value::String("framework_event_stream".into()),
        );
        stream_metadata.insert(
            "source_status".into(),
            Value::String("immutable_facts".into()),
        );
        stream_metadata.insert("workspace_id".into(), Value::String(workspace.0.clone()));
        stream_metadata.insert("event_count".into(), Value::from(events.len()));
        let mut stream = urne_node(
            "event_stream",
            stream_id.clone(),
            format!("Framework events ({})", workspace.0),
            workspace.0.clone(),
            vec![],
            vec![],
            stream_metadata,
        );
        stream.source = "doofusdock.events".into();
        self.nodes.push(stream);
        self.edges.push(typed_edge(
            &workspace_node_id,
            &stream_id,
            "has_event_stream",
        ));
        for event in events {
            let id = format!(
                "framework_event:{}:{}",
                hex_key(&workspace.0),
                event.sequence
            );
            let mut metadata = Map::new();
            metadata.insert("dock_kind".into(), Value::String("framework_event".into()));
            metadata.insert("event_id".into(), Value::from(event.id.0));
            metadata.insert("sequence".into(), Value::from(event.sequence));
            metadata.insert("revision".into(), Value::from(event.revision));
            metadata.insert(
                "event_kind".into(),
                Value::String(framework_event_kind_token(event.kind).into()),
            );
            metadata.insert("command_id".into(), Value::String(event.command.0.clone()));
            metadata.insert(
                "payload".into(),
                serde_json::to_value(&event.payload).map_err(|error| {
                    DockError::new(
                        crate::ErrorCode::SerializationError,
                        "Framework event payload projection failed.",
                        error.to_string(),
                    )
                })?,
            );
            let mut node = urne_node(
                "event",
                id.clone(),
                format!(
                    "{} · r{}",
                    framework_event_kind_token(event.kind),
                    event.revision
                ),
                event.command.0.clone(),
                vec![],
                vec![],
                metadata,
            );
            node.state = "committed".into();
            node.source = "doofusdock.events".into();
            self.nodes.push(node);
            self.edges
                .push(typed_edge(&stream_id, &id, "contains_event"));
        }
        self.sources.insert(
            "doofusdock.events".into(),
            "bounded immutable facts polled from the canonical service (read-only projection)"
                .into(),
        );
        finish_projection(&mut self, "framework-event-projection")?;
        Ok(self)
    }

    /// Project registered extension capabilities together with an explicit host
    /// capability set. Host availability is a read-only assessment, not a
    /// promise that a provider is currently active or its callbacks will succeed.
    pub fn from_layout_with_capabilities(
        document: &LayoutDocument,
        registry: &crate::ExtensionRegistry,
        host_id: &str,
        host: &crate::HostCapabilities,
    ) -> Result<Self, DockError> {
        let mut projection = Self::from_layout(document)?;
        append_capability_projection(&mut projection, registry, host_id, host)?;
        finish_projection(&mut projection, &document.id.0)?;
        Ok(projection)
    }

    /// Project a structured host report alongside provider capabilities.
    /// Availability and verification evidence remain separate URNE fields.
    pub fn from_layout_with_host_report(
        document: &LayoutDocument,
        registry: &crate::ExtensionRegistry,
        host: &crate::HostCapabilities,
        report: &crate::HostCapabilityReport,
    ) -> Result<Self, DockError> {
        report.validate(host)?;
        let mut projection =
            Self::from_layout_with_capabilities(document, registry, &report.host_id, host)?;
        append_host_capability_report(&mut projection, report)?;
        finish_projection(&mut projection, &document.id.0)?;
        Ok(projection)
    }

    /// Add renderer capability facts supplied by an adapter. This method has
    /// no renderer dependency and never derives support from theme values.
    pub fn with_renderer_report(
        mut self,
        report: &crate::RendererCapabilityReport,
    ) -> Result<Self, DockError> {
        report.validate()?;
        append_renderer_capability_report(&mut self, report)?;
        finish_projection(&mut self, &report.renderer_id)?;
        Ok(self)
    }

    /// Add a bounded, schema-bearing scene-effect capability catalog. The
    /// projection records provider/effect/capability relationships without
    /// invoking an effect or claiming a renderer can present its output.
    pub fn with_effect_capability_report(
        mut self,
        report: &crate::EffectCapabilityReport,
    ) -> Result<Self, DockError> {
        report.validate()?;
        append_effect_capability_report(&mut self, report)?;
        finish_projection(&mut self, &report.provider_id)?;
        Ok(self)
    }

    /// Add a document-bound operation preflight result to this projection.
    /// A stale result cannot be attached to a different layout revision.
    pub fn with_operation_preflight_report(
        mut self,
        report: &crate::OperationPreflightReport,
    ) -> Result<Self, DockError> {
        report.validate()?;
        append_operation_preflight(&mut self, report)?;
        finish_projection(&mut self, &report.document_id)?;
        Ok(self)
    }

    /// Project only provider/host capability relationships when an application
    /// has no current layout document to inspect.
    pub fn from_capabilities(
        registry: &crate::ExtensionRegistry,
        host_id: &str,
        host: &crate::HostCapabilities,
    ) -> Result<Self, DockError> {
        let mut projection = Self {
            version: URNE_VERSION,
            nodes: Vec::new(),
            edges: Vec::new(),
            diagnostics: Vec::new(),
            sources: BTreeMap::new(),
        };
        append_capability_projection(&mut projection, registry, host_id, host)?;
        finish_projection(&mut projection, host_id)?;
        Ok(projection)
    }

    /// Project a saved profile catalog and its semantic regions without
    /// deriving profile data from a currently instantiated layout.
    pub fn from_profile_catalog(
        catalog: &crate::WorkspaceProfileCatalog,
    ) -> Result<Self, DockError> {
        crate::validate_profile_catalog(catalog)?;
        let catalog_id = format!("profile-catalog:v{}", catalog.schema_version);
        let mut projection = Self {
            version: URNE_VERSION,
            nodes: vec![urne_node(
                "profile_catalog",
                catalog_id.clone(),
                "Workspace profiles".into(),
                catalog_id.clone(),
                vec![],
                vec![],
                serde_json::json!({
                    "dock_kind": "profile_catalog",
                    "schema_version": catalog.schema_version,
                    "default_profile": catalog.default_profile,
                    "profile_count": catalog.profiles.len(),
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            )],
            edges: Vec::new(),
            diagnostics: Vec::new(),
            sources: BTreeMap::from([(
                "doofusdock.profiles".to_owned(),
                "validated WorkspaceProfileCatalog (read-only projection)".to_owned(),
            )]),
        };
        for profile in catalog.profiles.values() {
            let profile_id = format!("layout_profile:{}", hex_key(&profile.id));
            let mut metadata = Map::new();
            metadata.insert("dock_kind".into(), Value::String("layout_profile".into()));
            metadata.insert("profile_id".into(), Value::String(profile.id.clone()));
            metadata.insert("version".into(), Value::from(profile.version));
            metadata.insert("category".into(), Value::String(profile.category.clone()));
            metadata.insert("title_key".into(), Value::String(profile.title_key.clone()));
            metadata.insert(
                "is_default".into(),
                Value::Bool(catalog.default_profile.as_deref() == Some(profile.id.as_str())),
            );
            metadata.insert(
                "presentation".into(),
                serde_json::to_value(&profile.presentation).map_err(|error| {
                    DockError::new(
                        crate::ErrorCode::InvalidLayout,
                        "Profile presentation could not be projected.",
                        error.to_string(),
                    )
                })?,
            );
            metadata.insert(
                "layout_specification".into(),
                serde_json::to_value(&profile.layout).map_err(|error| {
                    DockError::new(
                        crate::ErrorCode::InvalidLayout,
                        "Profile layout specification could not be projected.",
                        error.to_string(),
                    )
                })?,
            );
            projection.nodes.push(urne_node(
                "layout_profile",
                profile_id.clone(),
                profile.title_key.clone(),
                profile.id.clone(),
                vec![catalog_id.clone()],
                vec![],
                metadata,
            ));
            projection
                .edges
                .push(typed_edge(&catalog_id, &profile_id, "contains"));
            for region in &profile.regions {
                let region_id = format!(
                    "profile_region:{}:{}",
                    hex_key(&profile.id),
                    hex_key(&region.id)
                );
                let metadata = serde_json::json!({
                    "dock_kind": "semantic_region",
                    "region_id": region.id,
                    "required": region.required,
                    "title_key": region.title_key,
                })
                .as_object()
                .cloned()
                .unwrap_or_default();
                projection.nodes.push(urne_node(
                    "semantic_region",
                    region_id.clone(),
                    region.title_key.clone(),
                    region.id.clone(),
                    vec![profile_id.clone()],
                    vec![],
                    metadata,
                ));
                projection
                    .edges
                    .push(typed_edge(&profile_id, &region_id, "declares_region"));
            }
        }
        if projection.nodes.len() > crate::theme::MAX_URNE_NODES {
            return Err(DockError::new(
                crate::ErrorCode::ResourceLimit,
                "Profile URNE projection exceeds 4096 nodes.",
                catalog_id,
            ));
        }
        finish_projection(&mut projection, "profile-catalog")?;
        Ok(projection)
    }
}

fn framework_event_kind_token(kind: crate::FrameworkEventKind) -> &'static str {
    use crate::FrameworkEventKind as Kind;
    match kind {
        Kind::LayoutCommitted => "layout_committed",
        Kind::LayoutRestored => "layout_restored",
        Kind::PanelCreated => "panel_created",
        Kind::PanelClosed => "panel_closed",
        Kind::PanelVisibilityChanged => "panel_visibility_changed",
        Kind::PanelWorkspaceMembershipChanged => "panel_workspace_membership_changed",
        Kind::ScratchpadChanged => "scratchpad_changed",
        Kind::PanelMoved => "panel_moved",
        Kind::PanelDrawerChanged => "panel_drawer_changed",
        Kind::GroupChanged => "group_changed",
        Kind::WindowFloated => "window_floated",
        Kind::WindowDocked => "window_docked",
        Kind::WindowGeometryChanged => "window_geometry_changed",
        Kind::PictureInPictureChanged => "picture_in_picture_changed",
        Kind::WindowZOrderChanged => "window_z_order_changed",
        Kind::WindowMonitorChanged => "window_monitor_changed",
        Kind::FocusChanged => "focus_changed",
        Kind::NativeViewportFocused => "native_viewport_focused",
        Kind::NativeViewportCloseRequested => "native_viewport_close_requested",
        Kind::NativeViewportGeometryObserved => "native_viewport_geometry_observed",
        Kind::NativeRootViewportGeometryObserved => "native_root_viewport_geometry_observed",
        Kind::WorkspaceActivated => "workspace_activated",
        Kind::ModalityChanged => "modality_changed",
        Kind::MonitorChanged => "monitor_changed",
        Kind::TransitionStarted => "transition_started",
        Kind::TransitionCompleted => "transition_completed",
    }
}

pub(super) fn urne_node(
    node_type: &str,
    id: String,
    label: String,
    source_ref: String,
    parent_ids: Vec<String>,
    child_ids: Vec<String>,
    metadata: Map<String, Value>,
) -> UrneNode {
    UrneNode {
        id,
        node_type: node_type.into(),
        label,
        state: "unknown".into(),
        source: SOURCE.into(),
        source_ref,
        parent_ids,
        child_ids,
        metadata,
        provenance: Map::new(),
    }
}
pub(super) fn edge(source: &str, target: &str, metadata: Map<String, Value>) -> UrneEdge {
    UrneEdge {
        source: source.into(),
        target: target.into(),
        edge_type: "contains".into(),
        metadata,
        provenance: Map::new(),
    }
}
pub(super) fn typed_edge(source: &str, target: &str, edge_type: &str) -> UrneEdge {
    UrneEdge {
        source: source.into(),
        target: target.into(),
        edge_type: edge_type.into(),
        metadata: Map::new(),
        provenance: Map::new(),
    }
}
pub(super) fn finish_projection(
    projection: &mut UrneProjection,
    context: &str,
) -> Result<(), DockError> {
    if projection.nodes.len() > crate::theme::MAX_URNE_NODES
        || projection.edges.len() > crate::theme::MAX_URNE_NODES * 2
    {
        return Err(DockError::new(
            crate::ErrorCode::ResourceLimit,
            "URNE projection exceeds its bounded node or edge budget.",
            context,
        ));
    }
    projection.nodes.sort_by(|a, b| {
        (a.node_type.as_str(), a.id.as_str()).cmp(&(b.node_type.as_str(), b.id.as_str()))
    });
    projection.edges.sort_by(|a, b| {
        (a.edge_type.as_str(), a.source.as_str(), a.target.as_str()).cmp(&(
            b.edge_type.as_str(),
            b.source.as_str(),
            b.target.as_str(),
        ))
    });
    projection
        .diagnostics
        .sort_by(|a, b| (&a.code, &a.node_id, &a.message).cmp(&(&b.code, &b.node_id, &b.message)));
    normalize_links(projection);
    if !projection_is_acyclic(projection) {
        return Err(DockError::new(
            crate::ErrorCode::InvalidLayout,
            "URNE projection relationships must form an acyclic graph.",
            context,
        ));
    }
    Ok(())
}

fn projection_is_acyclic(projection: &UrneProjection) -> bool {
    let mut indegree = projection
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), 0usize))
        .collect::<BTreeMap<_, _>>();
    if indegree.len() != projection.nodes.len() {
        return false;
    }
    let mut outgoing = BTreeMap::<&str, Vec<&str>>::new();
    for relation in &projection.edges {
        if !indegree.contains_key(relation.source.as_str()) {
            return false;
        }
        let Some(degree) = indegree.get_mut(relation.target.as_str()) else {
            return false;
        };
        *degree += 1;
        outgoing
            .entry(relation.source.as_str())
            .or_default()
            .push(relation.target.as_str());
    }
    let mut ready = indegree
        .iter()
        .filter_map(|(id, degree)| (*degree == 0).then_some(*id))
        .collect::<Vec<_>>();
    let mut visited = 0usize;
    while let Some(id) = ready.pop() {
        visited += 1;
        for target in outgoing.get(id).into_iter().flatten() {
            let Some(degree) = indegree.get_mut(target) else {
                return false;
            };
            *degree -= 1;
            if *degree == 0 {
                ready.push(target);
            }
        }
    }
    visited == projection.nodes.len()
}

fn node_id(scope: &str, node: &Node) -> String {
    format!("region:{scope}:node:{}", hex_key(&node.id.0))
}
fn panel_id(scope: &str, panel: &str) -> String {
    format!("panel:{scope}:{}", hex_key(panel))
}
pub(super) fn hex_key(value: &str) -> String {
    value
        .as_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub(super) fn edge_name(edge: crate::DockEdge) -> &'static str {
    match edge {
        crate::DockEdge::Left => "left",
        crate::DockEdge::Right => "right",
        crate::DockEdge::Top => "top",
        crate::DockEdge::Bottom => "bottom",
    }
}
pub(super) fn normalize_links(projection: &mut UrneProjection) {
    for node in &mut projection.nodes {
        node.parent_ids.clear();
        node.child_ids.clear();
    }
    let indexes: BTreeMap<_, _> = projection
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.clone(), index))
        .collect();
    for edge in &projection.edges {
        if let Some(parent_index) = indexes.get(&edge.source) {
            projection.nodes[*parent_index]
                .child_ids
                .push(edge.target.clone());
        }
        if let Some(child_index) = indexes.get(&edge.target) {
            projection.nodes[*child_index]
                .parent_ids
                .push(edge.source.clone());
        }
    }
    for node in &mut projection.nodes {
        node.parent_ids.sort();
        node.parent_ids.dedup();
        node.child_ids.sort();
        node.child_ids.dedup();
    }
}
fn add_panel_state(
    projection: &mut UrneProjection,
    scope: &str,
    panel: &crate::PanelId,
    status: &str,
) -> Result<(), DockError> {
    let id = panel_id(scope, &panel.0);
    let node = projection
        .nodes
        .iter_mut()
        .find(|n| n.id == id)
        .ok_or_else(|| {
            DockError::new(
                crate::ErrorCode::NotFound,
                "URNE projection references an unknown panel.",
                panel.0.clone(),
            )
        })?;
    node.metadata
        .insert("source_status".into(), Value::String(status.into()));
    Ok(())
}
fn project_node(
    node: &NodePtr,
    scope: &str,
    panels: &BTreeMap<&crate::PanelId, &crate::PanelDescriptor>,
    projection: &mut UrneProjection,
) -> Result<(), DockError> {
    let id = node_id(scope, node);
    let mut metadata = Map::new();
    metadata.insert(
        "dock_kind".into(),
        Value::String(
            match &node.kind {
                NodeKind::Panel { .. } => "panel_leaf",
                NodeKind::Tabs { .. } => "tabs",
                NodeKind::DocumentWell { .. } => "document_well",
                NodeKind::Split { .. } => "split",
                NodeKind::Placeholder { .. } => "placeholder",
                NodeKind::Extension { .. } => "extension",
            }
            .into(),
        ),
    );
    metadata.insert("source_status".into(), Value::String("present".into()));
    metadata.insert("layout_node_id".into(), Value::String(node.id.0.clone()));
    let (label, children): (String, Vec<NodePtr>) = match &node.kind {
        NodeKind::Panel { panel } => {
            let descriptor = panels.get(panel).ok_or_else(|| {
                DockError::new(
                    crate::ErrorCode::NotFound,
                    "Layout panel has no descriptor.",
                    panel.0.clone(),
                )
            })?;
            metadata.insert("panel_id".into(), Value::String(panel.0.clone()));
            (descriptor.title_key.clone(), vec![])
        }
        NodeKind::Tabs {
            active_index,
            items,
            ..
        } => {
            metadata.insert("active_index".into(), Value::from(*active_index));
            ("Tab group".into(), items.clone())
        }
        NodeKind::DocumentWell {
            active_group,
            groups,
        } => {
            metadata.insert("active_group".into(), Value::from(*active_group));
            ("Document groups".into(), groups.clone())
        }
        NodeKind::Split {
            orientation,
            weights,
            children,
        } => {
            metadata.insert(
                "orientation".into(),
                Value::String(format!("{:?}", orientation).to_lowercase()),
            );
            metadata.insert(
                "weights".into(),
                serde_json::to_value(weights).unwrap_or(Value::Null),
            );
            ("Split".into(), children.clone())
        }
        NodeKind::Placeholder { panel, title } => {
            metadata.insert("panel_id".into(), Value::String(panel.0.clone()));
            (title.clone(), vec![])
        }
        NodeKind::Extension {
            modality,
            payload,
            children,
        } => {
            metadata.insert("modality".into(), Value::String(modality.0.clone()));
            metadata.insert("payload".into(), Value::String(payload.clone()));
            ("Extension container".into(), children.clone())
        }
    };
    let child_ids: Vec<_> = children.iter().map(|child| node_id(scope, child)).collect();
    projection.nodes.push(urne_node(
        "region",
        id.clone(),
        label,
        node.id.0.clone(),
        vec![],
        child_ids.clone(),
        metadata,
    ));
    if let NodeKind::Panel { panel } = &node.kind {
        let target = panel_id(scope, &panel.0);
        let mut relation = Map::new();
        relation.insert("relation".into(), Value::String("panel_reference".into()));
        projection.edges.push(edge(&id, &target, relation));
    }
    for (child, child_id) in children.iter().zip(child_ids) {
        project_node(child, scope, panels, projection)?;
        projection.edges.push(edge(&id, &child_id, Map::new()));
    }
    Ok(())
}
