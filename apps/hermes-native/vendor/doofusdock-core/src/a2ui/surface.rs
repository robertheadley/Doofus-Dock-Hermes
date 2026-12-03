//! GUI-independent A2UI v1.0 surface adapter projecting surface lifecycle into
//! canonical docking `Operation`s, reactive data-model state, and permission-gated calls.

use crate::a2ui::pointer::{
    apply_json_pointer_remove, apply_json_pointer_set, evaluate_bound_args, evaluate_bound_value,
    parse_json_pointer,
};
use crate::a2ui::protocol::{
    A2uiComponentNode, A2uiDataPatchOp, A2uiError, A2uiMessage, A2uiPlacement, A2uiSurfaceMode,
    MAX_A2UI_COMPONENTS_PER_SURFACE, MAX_A2UI_DATA_BYTES, MAX_A2UI_SURFACES, MAX_A2UI_TREE_DEPTH,
    parse_a2ui_jsonl_stream,
};
use crate::{
    ApplicationRuntimeCore, NodeId, Operation, PanelDescriptor, PanelId, PermissionManifestEntry,
    PermissionPolicy, Rect, ScratchpadConfig, Size, StateValue, StateValueType, WindowId,
};
use doofus_ucm::{A2UI_PROTOCOL_VERSION, A2uiCatalog, SensitivityClass};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const A2UI_SURFACE_SNAPSHOT_VERSION: u32 = 1;

/// Deterministic, serializable snapshot of an interactive A2UI v1.0 surface ready
/// for promotion into a compiled `ApplicationIr` package (`compile-app --from-a2ui`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct A2uiSurfaceSnapshot {
    pub schema_version: u32,
    pub protocol_version: String,
    pub catalog_sha256: String,
    pub surface_id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub catalog_ids: Vec<String>,
    pub root_id: String,
    pub components: Vec<A2uiComponentNode>,
    pub data_model: Value,
    #[serde(default)]
    pub permissions: Vec<PermissionManifestEntry>,
}

impl A2uiSurfaceSnapshot {
    /// Validate snapshot header, catalog declarations, component DAG, data budget, and permissions.
    pub fn validate(&self, catalog: &A2uiCatalog) -> Result<(), A2uiError> {
        if self.schema_version != A2UI_SURFACE_SNAPSHOT_VERSION {
            return Err(A2uiError::MalformedStream {
                reason: format!(
                    "Unsupported A2uiSurfaceSnapshot schema_version {}; expected {A2UI_SURFACE_SNAPSHOT_VERSION}.",
                    self.schema_version
                ),
            });
        }
        if self.protocol_version != A2UI_PROTOCOL_VERSION {
            return Err(A2uiError::MalformedStream {
                reason: format!(
                    "Unsupported A2UI protocol_version '{}'; expected '{A2UI_PROTOCOL_VERSION}'.",
                    self.protocol_version
                ),
            });
        }
        if !is_valid_ascii_id(&self.surface_id, 64) {
            return Err(A2uiError::MalformedStream {
                reason: format!("Invalid snapshot surface_id '{}'.", self.surface_id),
            });
        }
        if self.title.trim().is_empty() || self.title.len() > 256 {
            return Err(A2uiError::MalformedStream {
                reason: "Snapshot title must be 1..=256 characters.".into(),
            });
        }
        if self.catalog_ids.is_empty() {
            return Err(A2uiError::MalformedStream {
                reason: "Snapshot requires at least one catalog_id.".into(),
            });
        }
        for cid in &self.catalog_ids {
            if !catalog.catalogs.contains(cid) {
                return Err(A2uiError::UnknownCatalog {
                    catalog_id: cid.clone(),
                });
            }
        }
        validate_component_nodes(&self.components, &self.root_id, &self.catalog_ids, catalog)?;
        let encoded =
            serde_json::to_vec(&self.data_model).map_err(|e| A2uiError::MalformedStream {
                reason: e.to_string(),
            })?;
        if encoded.len() > MAX_A2UI_DATA_BYTES {
            return Err(A2uiError::LimitExceeded {
                limit_name: "MAX_A2UI_DATA_BYTES".into(),
                detail: format!("{} bytes > {MAX_A2UI_DATA_BYTES}", encoded.len()),
            });
        }
        validate_permission_manifest(&self.permissions)?;
        Ok(())
    }

    pub fn to_json_pretty(&self) -> Result<String, A2uiError> {
        serde_json::to_string_pretty(self).map_err(|e| A2uiError::MalformedStream {
            reason: e.to_string(),
        })
    }

    pub fn from_json(raw: &str) -> Result<Self, A2uiError> {
        serde_json::from_str(raw).map_err(|e| A2uiError::MalformedStream {
            reason: e.to_string(),
        })
    }
}

/// Active A2UI surface state retained without owning layout or GUI state.
#[derive(Clone, Debug, PartialEq)]
pub struct A2uiSurfaceState {
    pub surface_id: String,
    pub panel_id: PanelId,
    pub floating_window_id: Option<WindowId>,
    pub placement: A2uiPlacement,
    pub revision: u64,
    pub docked_panel_created: bool,
    pub title: String,
    pub role: Option<String>,
    pub catalog_ids: Vec<String>,
    pub root_id: Option<String>,
    pub components: BTreeMap<String, A2uiComponentNode>,
    pub data_model: Value,
}

/// Authorized renderer call intent produced by `callRendererFunction`.
#[derive(Clone, Debug, PartialEq)]
pub struct A2uiAuthorizedCall {
    pub surface_id: String,
    pub call_id: String,
    pub function: String,
    pub ucm_id: String,
    pub resolved_args: BTreeMap<String, Value>,
    pub dispatched_runtime_command: bool,
}

/// Outbound agent callback intent emitted by `callAgentFunction`.
#[derive(Clone, Debug, PartialEq)]
pub struct A2uiAgentCallIntent {
    pub surface_id: String,
    pub call_id: String,
    pub function: String,
    pub resolved_args: BTreeMap<String, Value>,
}

/// Deterministic side-effect bundle emitted by processing A2UI message(s).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct A2uiApplyOutcome {
    pub operations: Vec<Operation>,
    pub renderer_calls: Vec<A2uiAuthorizedCall>,
    pub agent_calls: Vec<A2uiAgentCallIntent>,
    pub updated_runtime_fields: Vec<String>,
}

/// Headless A2UI v1.0 surface protocol state machine with strict fail-closed validation.
#[derive(Clone, Debug)]
pub struct A2uiSurfaceAdapter {
    catalog: A2uiCatalog,
    permissions: BTreeMap<String, PermissionManifestEntry>,
    granted_permissions: BTreeSet<String>,
    surfaces: BTreeMap<String, A2uiSurfaceState>,
}

impl A2uiSurfaceAdapter {
    /// Construct a new adapter validated against an exported UCM `A2uiCatalog` and permission manifest.
    pub fn new(
        catalog: A2uiCatalog,
        permissions: Vec<PermissionManifestEntry>,
    ) -> Result<Self, A2uiError> {
        catalog
            .validate()
            .map_err(|reason| A2uiError::MalformedStream {
                reason: format!("invalid A2uiCatalog: {reason}"),
            })?;
        let perm_map = validate_permission_manifest(&permissions)?;
        Ok(Self {
            catalog,
            permissions: perm_map,
            granted_permissions: BTreeSet::new(),
            surfaces: BTreeMap::new(),
        })
    }

    /// Export one active surface (and declared permission manifest) into a validated snapshot
    /// suitable for `compile-app --from-a2ui`.
    pub fn export_surface_snapshot(
        &self,
        surface_id: &str,
    ) -> Result<A2uiSurfaceSnapshot, A2uiError> {
        let surface = self
            .surfaces
            .get(surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface {
                surface_id: surface_id.to_owned(),
            })?;
        let root_id = surface
            .root_id
            .clone()
            .ok_or_else(|| A2uiError::InvalidGraph {
                reason: format!("Surface '{surface_id}' has no components initialized yet."),
            })?;
        let snapshot = A2uiSurfaceSnapshot {
            schema_version: A2UI_SURFACE_SNAPSHOT_VERSION,
            protocol_version: self.catalog.protocol_version.clone(),
            catalog_sha256: self.catalog.catalog_sha256.clone(),
            surface_id: surface.surface_id.clone(),
            title: surface.title.clone(),
            role: surface.role.clone(),
            catalog_ids: surface.catalog_ids.clone(),
            root_id,
            components: surface.components.values().cloned().collect(),
            data_model: surface.data_model.clone(),
            permissions: self.permissions.values().cloned().collect(),
        };
        snapshot.validate(&self.catalog)?;
        Ok(snapshot)
    }

    pub fn catalog(&self) -> &A2uiCatalog {
        &self.catalog
    }

    pub fn surfaces(&self) -> &BTreeMap<String, A2uiSurfaceState> {
        &self.surfaces
    }

    pub fn surface(&self, surface_id: &str) -> Option<&A2uiSurfaceState> {
        self.surfaces.get(surface_id)
    }

    pub fn inline_surfaces_for_conversation(
        &self,
        conversation_id: &str,
    ) -> Vec<&A2uiSurfaceState> {
        self.surfaces
            .values()
            .filter(|s| match &s.placement {
                A2uiPlacement::Inline {
                    conversation_id: cid,
                    ..
                } => cid == conversation_id,
                _ => false,
            })
            .collect()
    }

    pub fn surface_for_panel(&self, panel_id: &PanelId) -> Option<&A2uiSurfaceState> {
        self.surfaces.values().find(|s| &s.panel_id == panel_id)
    }

    /// Restore a persistent `A2uiSurfaceSnapshot` under `placement`, preserving least-privilege permissions.
    pub fn restore_surface_snapshot(
        &mut self,
        snapshot: A2uiSurfaceSnapshot,
        placement: A2uiPlacement,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        snapshot.validate(&self.catalog)?;
        validate_placement(&placement)?;
        if self.surfaces.len() >= MAX_A2UI_SURFACES {
            return Err(A2uiError::LimitExceeded {
                limit_name: "MAX_A2UI_SURFACES".into(),
                detail: format!("already at {MAX_A2UI_SURFACES} active surfaces"),
            });
        }
        if self.surfaces.contains_key(&snapshot.surface_id) {
            return Err(A2uiError::DuplicateSurface {
                surface_id: snapshot.surface_id,
            });
        }

        let mut comp_map = BTreeMap::new();
        for node in snapshot.components {
            comp_map.insert(node.id.clone(), node);
        }

        let outcome = self.handle_create_surface(
            snapshot.protocol_version,
            snapshot.surface_id.clone(),
            snapshot.title,
            snapshot.catalog_ids,
            placement,
            snapshot.role,
        )?;

        for entry in snapshot.permissions {
            self.permissions
                .entry(entry.permission_id.clone())
                .or_insert(entry);
        }

        let surface_mut = self
            .surfaces
            .get_mut(&snapshot.surface_id)
            .expect("surface inserted by handle_create_surface");
        surface_mut.root_id = Some(snapshot.root_id);
        surface_mut.components = comp_map;
        surface_mut.data_model = snapshot.data_model;
        surface_mut.revision = surface_mut.revision.saturating_add(1);

        Ok(outcome)
    }

    /// Rehost an active A2UI surface across Inline, Docked, Floating, and Scratchpad modes,
    /// preserving its component tree, data model, and identity.
    pub fn rehost_surface(
        &mut self,
        surface_id: &str,
        new_placement: A2uiPlacement,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        self.rehost_surface_with_fallback_target(surface_id, new_placement, None)
    }

    pub(crate) fn rehost_surface_with_fallback_target(
        &mut self,
        surface_id: &str,
        new_placement: A2uiPlacement,
        fallback_target: Option<NodeId>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        validate_placement(&new_placement)?;
        let Some(existing) = self.surfaces.get(surface_id) else {
            return Err(A2uiError::UnknownSurface {
                surface_id: surface_id.to_owned(),
            });
        };

        let descriptor = make_surface_descriptor(
            &existing.panel_id,
            &existing.title,
            existing.role.as_deref(),
            &existing.surface_id,
        );
        let (ops, new_window, now_created) =
            build_rehost_ops(existing, descriptor, &new_placement, fallback_target)?;

        let surface_mut = self
            .surfaces
            .get_mut(surface_id)
            .expect("surface checked present");
        surface_mut.placement = new_placement;
        surface_mut.floating_window_id = new_window;
        surface_mut.docked_panel_created = now_created;
        surface_mut.revision = surface_mut.revision.saturating_add(1);

        Ok(A2uiApplyOutcome {
            operations: ops,
            ..Default::default()
        })
    }

    pub fn grant_permission(&mut self, permission_id: &str) -> Result<(), A2uiError> {
        if let Some(entry) = self.permissions.get(permission_id)
            && entry.policy == PermissionPolicy::Denied
        {
            return Err(A2uiError::PermissionDenied {
                permission_id: permission_id.to_owned(),
                reason: "Permission policy is explicitly Denied.".into(),
            });
        }
        if permission_id.trim().is_empty() {
            return Err(A2uiError::MalformedStream {
                reason: "Permission ID cannot be empty.".into(),
            });
        }
        self.granted_permissions.insert(permission_id.to_owned());
        Ok(())
    }

    pub fn revoke_permission(&mut self, permission_id: &str) {
        self.granted_permissions.remove(permission_id);
    }

    pub fn is_permission_authorized(&self, permission_id: &str) -> bool {
        if let Some(entry) = self.permissions.get(permission_id) {
            return match entry.policy {
                PermissionPolicy::GrantedByDefault => true,
                PermissionPolicy::PromptRequired => {
                    self.granted_permissions.contains(permission_id)
                }
                PermissionPolicy::Denied => false,
            };
        }
        // Fail-closed by default unless explicitly granted at runtime.
        self.granted_permissions.contains(permission_id)
    }

    /// Parse and apply an entire bounded JSONL stream sequentially.
    pub fn apply_jsonl_stream(
        &mut self,
        stream: &str,
        mut runtime: Option<&mut ApplicationRuntimeCore>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        let messages = parse_a2ui_jsonl_stream(stream)?;
        let mut total = A2uiApplyOutcome::default();
        for msg in messages {
            let outcome = self.apply_message(msg, runtime.as_deref_mut())?;
            total.operations.extend(outcome.operations);
            total.renderer_calls.extend(outcome.renderer_calls);
            total.agent_calls.extend(outcome.agent_calls);
            total
                .updated_runtime_fields
                .extend(outcome.updated_runtime_fields);
        }
        Ok(total)
    }

    /// Apply one validated `A2uiMessage`, emitting canonical docking `Operation`s and calls.
    pub fn apply_message(
        &mut self,
        msg: A2uiMessage,
        runtime: Option<&mut ApplicationRuntimeCore>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        match msg {
            A2uiMessage::CreateSurface {
                version,
                surface_id,
                title,
                catalog_ids,
                placement,
                role,
            } => {
                self.handle_create_surface(version, surface_id, title, catalog_ids, placement, role)
            }
            A2uiMessage::UpdateComponents {
                surface_id,
                root_id,
                components,
            } => self.handle_update_components(surface_id, root_id, components),
            A2uiMessage::UpdateDataModel { surface_id, ops } => {
                self.handle_update_data_model(surface_id, ops, runtime)
            }
            A2uiMessage::DeleteSurface { surface_id } => self.handle_delete_surface(surface_id),
            A2uiMessage::CallRendererFunction {
                surface_id,
                call_id,
                function,
                args,
                required_permission,
            } => self.handle_call_renderer_function(
                surface_id,
                call_id,
                function,
                args,
                required_permission,
                runtime,
            ),
            A2uiMessage::CallAgentFunction {
                surface_id,
                call_id,
                function,
                args,
            } => self.handle_call_agent_function(surface_id, call_id, function, args),
        }
    }

    /// Resolve every property on a component against its surface's current `data_model`.
    pub fn resolve_component_props(
        &self,
        surface_id: &str,
        component_id: &str,
    ) -> Result<BTreeMap<String, Value>, A2uiError> {
        let surface = self
            .surfaces
            .get(surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface {
                surface_id: surface_id.to_owned(),
            })?;
        let comp = surface
            .components
            .get(component_id)
            .ok_or_else(|| A2uiError::InvalidGraph {
                reason: format!("Component '{component_id}' not found on surface '{surface_id}'"),
            })?;
        let mut resolved = BTreeMap::new();
        for (key, bound) in &comp.props {
            resolved.insert(
                key.clone(),
                evaluate_bound_value(bound, &surface.data_model)?,
            );
        }
        Ok(resolved)
    }

    fn handle_create_surface(
        &mut self,
        version: String,
        surface_id: String,
        title: String,
        catalog_ids: Vec<String>,
        placement: A2uiPlacement,
        role: Option<String>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        if version != A2UI_PROTOCOL_VERSION {
            return Err(A2uiError::MalformedStream {
                reason: format!(
                    "Unsupported A2UI surface version '{version}'; expected '{A2UI_PROTOCOL_VERSION}'."
                ),
            });
        }
        if !is_valid_ascii_id(&surface_id, 64) {
            return Err(A2uiError::MalformedStream {
                reason: format!("Invalid surface_id '{surface_id}'."),
            });
        }
        if title.trim().is_empty() || title.len() > 256 {
            return Err(A2uiError::MalformedStream {
                reason: "Surface title must be 1..=256 characters.".into(),
            });
        }
        if self.surfaces.len() >= MAX_A2UI_SURFACES {
            return Err(A2uiError::LimitExceeded {
                limit_name: "MAX_A2UI_SURFACES".into(),
                detail: format!("already at {MAX_A2UI_SURFACES} active surfaces"),
            });
        }
        if self.surfaces.contains_key(&surface_id) {
            return Err(A2uiError::DuplicateSurface { surface_id });
        }
        if catalog_ids.is_empty() {
            return Err(A2uiError::MalformedStream {
                reason: "createSurface requires at least one catalog_id.".into(),
            });
        }
        for cid in &catalog_ids {
            if !self.catalog.catalogs.contains(cid) {
                return Err(A2uiError::UnknownCatalog {
                    catalog_id: cid.clone(),
                });
            }
        }

        validate_placement(&placement)?;
        let panel_id = PanelId::from(format!("a2ui.panel.{surface_id}"));
        let descriptor = make_surface_descriptor(&panel_id, &title, role.as_deref(), &surface_id);
        let (ops, floating_window_id, docked_panel_created) =
            build_create_ops(&surface_id, &panel_id, descriptor, &placement)?;

        self.surfaces.insert(
            surface_id.clone(),
            A2uiSurfaceState {
                surface_id,
                panel_id,
                floating_window_id,
                placement,
                revision: 1,
                docked_panel_created,
                title,
                role,
                catalog_ids,
                root_id: None,
                components: BTreeMap::new(),
                data_model: Value::Object(Map::new()),
            },
        );
        Ok(A2uiApplyOutcome {
            operations: ops,
            ..Default::default()
        })
    }

    fn handle_update_components(
        &mut self,
        surface_id: String,
        root_id: String,
        components: Vec<A2uiComponentNode>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        let Some(surface) = self.surfaces.get(&surface_id) else {
            return Err(A2uiError::UnknownSurface { surface_id });
        };
        let map =
            validate_component_nodes(&components, &root_id, &surface.catalog_ids, &self.catalog)?;

        let surface_mut = self
            .surfaces
            .get_mut(&surface_id)
            .expect("surface checked present");
        surface_mut.root_id = Some(root_id);
        surface_mut.components = map;
        surface_mut.revision = surface_mut.revision.saturating_add(1);
        Ok(A2uiApplyOutcome::default())
    }

    fn handle_update_data_model(
        &mut self,
        surface_id: String,
        ops: Vec<A2uiDataPatchOp>,
        runtime: Option<&mut ApplicationRuntimeCore>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        let Some(existing) = self.surfaces.get(&surface_id) else {
            return Err(A2uiError::UnknownSurface { surface_id });
        };
        let mut candidate_model = existing.data_model.clone();
        let mut pending_state_updates: Vec<(String, Value)> = Vec::new();
        for op in ops {
            match op {
                A2uiDataPatchOp::Set { path, value } => {
                    apply_json_pointer_set(&mut candidate_model, &path, value.clone())?;
                    if let Some(field_id) = path.strip_prefix("/state/")
                        && !field_id.contains('/')
                    {
                        pending_state_updates.push((field_id.to_owned(), value));
                    }
                }
                A2uiDataPatchOp::Remove { path } => {
                    apply_json_pointer_remove(&mut candidate_model, &path)?;
                }
            }
        }

        let encoded =
            serde_json::to_vec(&candidate_model).map_err(|e| A2uiError::MalformedStream {
                reason: e.to_string(),
            })?;
        if encoded.len() > MAX_A2UI_DATA_BYTES {
            return Err(A2uiError::LimitExceeded {
                limit_name: "MAX_A2UI_DATA_BYTES".into(),
                detail: format!("{} bytes > {MAX_A2UI_DATA_BYTES}", encoded.len()),
            });
        }

        let mut updated_runtime_fields = Vec::new();
        if let Some(rt) = runtime {
            for (field_id, raw_val) in pending_state_updates {
                let target_spec = rt.field_spec(&field_id).cloned().or_else(|| {
                    let prefixed = format!("state.{field_id}");
                    rt.field_spec(&prefixed).cloned()
                });
                if let Some(spec) = target_spec {
                    let typed = json_to_state_value(&raw_val, &spec.value_type)?;
                    rt.set_field_value(&spec.id, typed, false).map_err(|err| {
                        A2uiError::RuntimeSync {
                            reason: format!("{err:?}"),
                        }
                    })?;
                    updated_runtime_fields.push(spec.id);
                }
            }
        }

        let surface_mut = self
            .surfaces
            .get_mut(&surface_id)
            .expect("surface checked present");
        surface_mut.data_model = candidate_model;
        surface_mut.revision = surface_mut.revision.saturating_add(1);
        Ok(A2uiApplyOutcome {
            updated_runtime_fields,
            ..Default::default()
        })
    }

    fn handle_delete_surface(&mut self, surface_id: String) -> Result<A2uiApplyOutcome, A2uiError> {
        let Some(removed) = self.surfaces.remove(&surface_id) else {
            return Err(A2uiError::UnknownSurface { surface_id });
        };
        let operations = match removed.placement.mode() {
            A2uiSurfaceMode::Inline => Vec::new(),
            A2uiSurfaceMode::Docked | A2uiSurfaceMode::Floating | A2uiSurfaceMode::Scratchpad => {
                vec![Operation::ClosePanel {
                    panel: removed.panel_id,
                }]
            }
        };
        Ok(A2uiApplyOutcome {
            operations,
            ..Default::default()
        })
    }

    fn handle_call_renderer_function(
        &mut self,
        surface_id: String,
        call_id: String,
        function: String,
        args: BTreeMap<String, crate::a2ui::protocol::A2uiBoundValue>,
        required_permission: Option<String>,
        runtime: Option<&mut ApplicationRuntimeCore>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        if call_id.trim().is_empty() {
            return Err(A2uiError::MalformedStream {
                reason: "call_id cannot be empty.".into(),
            });
        }
        let surface = self
            .surfaces
            .get(&surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface {
                surface_id: surface_id.clone(),
            })?;
        let Some(fn_def) = self.catalog.lookup_function(&function).cloned() else {
            return Err(A2uiError::UnknownFunction {
                function_id: function,
            });
        };

        if fn_def.requires_permission || required_permission.is_some() {
            let perm_id = required_permission
                .as_deref()
                .unwrap_or(fn_def.ucm_id.as_str());
            if !self.is_permission_authorized(perm_id) {
                return Err(A2uiError::PermissionDenied {
                    permission_id: perm_id.to_owned(),
                    reason: format!(
                        "Renderer function '{}' ({:?}) requires explicit permission grant.",
                        fn_def.function_id, fn_def.sensitivity
                    ),
                });
            }
        }

        let resolved_args = evaluate_bound_args(&args, &surface.data_model)?;
        let mut dispatched_runtime_command = false;
        if let Some(rt) = runtime {
            let runtime_command_id = if rt
                .ir
                .commands
                .iter()
                .any(|command| command.id == fn_def.function_id)
            {
                Some(fn_def.function_id.clone())
            } else {
                let mut candidates = rt.ir.commands.iter().filter(|command| {
                    command.target_capability_id.as_deref() == Some(fn_def.ucm_id.as_str())
                        && !command.async_execution
                        && rt.ir.bindings.iter().any(|binding| {
                            binding.on_trigger_command.as_deref() == Some(command.id.as_str())
                        })
                });
                let candidate = candidates.next().map(|command| command.id.clone());
                if candidates.next().is_some() {
                    return Err(A2uiError::RuntimeSync {
                        reason: format!(
                            "Renderer function '{}' maps to multiple trigger-bound runtime commands for capability '{}'.",
                            fn_def.function_id, fn_def.ucm_id
                        ),
                    });
                }
                candidate
            };
            if let Some(runtime_command_id) = runtime_command_id {
                let cmd_arg = resolved_args
                    .get("value")
                    .and_then(json_to_loose_state_value);
                rt.dispatch_command(&runtime_command_id, cmd_arg)
                    .map_err(|err| A2uiError::RuntimeSync {
                        reason: format!("{err:?}"),
                    })?;
                dispatched_runtime_command = true;
            }
        }

        Ok(A2uiApplyOutcome {
            renderer_calls: vec![A2uiAuthorizedCall {
                surface_id,
                call_id,
                function: fn_def.function_id,
                ucm_id: fn_def.ucm_id,
                resolved_args,
                dispatched_runtime_command,
            }],
            ..Default::default()
        })
    }

    fn handle_call_agent_function(
        &mut self,
        surface_id: String,
        call_id: String,
        function: String,
        args: BTreeMap<String, crate::a2ui::protocol::A2uiBoundValue>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        if call_id.trim().is_empty() || function.trim().is_empty() {
            return Err(A2uiError::MalformedStream {
                reason: "callAgentFunction requires non-empty call_id and function.".into(),
            });
        }
        let surface = self
            .surfaces
            .get(&surface_id)
            .ok_or_else(|| A2uiError::UnknownSurface {
                surface_id: surface_id.clone(),
            })?;
        let resolved_args = evaluate_bound_args(&args, &surface.data_model)?;
        Ok(A2uiApplyOutcome {
            agent_calls: vec![A2uiAgentCallIntent {
                surface_id,
                call_id,
                function,
                resolved_args,
            }],
            ..Default::default()
        })
    }
}

fn make_surface_descriptor(
    panel_id: &PanelId,
    title: &str,
    role: Option<&str>,
    surface_id: &str,
) -> PanelDescriptor {
    let mut descriptor = PanelDescriptor::new(panel_id.clone(), title.to_owned());
    descriptor.minimum = Size::new(160, 100);
    descriptor.role = role.unwrap_or("a2ui_surface").to_owned();
    descriptor
        .metadata
        .insert("a2ui.surface_id".into(), surface_id.to_owned());
    descriptor
}

fn validate_placement(placement: &A2uiPlacement) -> Result<(), A2uiError> {
    match placement {
        A2uiPlacement::Inline {
            conversation_id,
            turn_id,
            max_height_px,
        } => {
            if !is_valid_ascii_id(conversation_id, 64) {
                return Err(A2uiError::DockingOperation {
                    reason: format!("Invalid inline conversation_id '{conversation_id}'."),
                });
            }
            if let Some(tid) = turn_id
                && !is_valid_ascii_id(tid, 64)
            {
                return Err(A2uiError::DockingOperation {
                    reason: format!("Invalid inline turn_id '{tid}'."),
                });
            }
            if let Some(h) = max_height_px
                && (!h.is_finite() || *h <= 0.0 || *h > 8192.0)
            {
                return Err(A2uiError::DockingOperation {
                    reason: format!("Invalid inline max_height_px {h}."),
                });
            }
        }
        A2uiPlacement::Docked { .. } => {}
        A2uiPlacement::Floating {
            x,
            y,
            width,
            height,
            ..
        } => {
            validated_rect(*x, *y, *width, *height)?;
        }
        A2uiPlacement::Scratchpad {
            name,
            x,
            y,
            width,
            height,
            ..
        } => {
            if !is_valid_ascii_id(name, 64) {
                return Err(A2uiError::DockingOperation {
                    reason: format!("Invalid scratchpad name '{name}'."),
                });
            }
            validated_rect(x.unwrap_or(120.0), y.unwrap_or(120.0), *width, *height)?;
        }
    }
    Ok(())
}

fn push_float_or_scratchpad_ops(
    ops: &mut Vec<Operation>,
    surface_id: &str,
    panel_id: &PanelId,
    placement: &A2uiPlacement,
) -> Result<Option<WindowId>, A2uiError> {
    match placement {
        A2uiPlacement::Floating {
            x,
            y,
            width,
            height,
            monitor,
        } => {
            let rect = validated_rect(*x, *y, *width, *height)?;
            let win_id = WindowId::from(format!("a2ui.win.{surface_id}"));
            ops.push(Operation::FloatPanel {
                panel: panel_id.clone(),
                window: win_id.clone(),
                geometry: rect,
                monitor: monitor.clone().unwrap_or_else(|| "primary".into()),
                scale: 1.0,
            });
            Ok(Some(win_id))
        }
        A2uiPlacement::Scratchpad {
            name,
            x,
            y,
            width,
            height,
            auto_hide_on_deactivate,
            pinned_across_workspaces,
        } => {
            let rect = validated_rect(x.unwrap_or(120.0), y.unwrap_or(120.0), *width, *height)?;
            let win_id = WindowId::from(format!("a2ui.win.{surface_id}"));
            ops.push(Operation::FloatPanel {
                panel: panel_id.clone(),
                window: win_id.clone(),
                geometry: rect,
                monitor: "primary".into(),
                scale: 1.0,
            });
            ops.push(Operation::SetScratchpad {
                window: win_id.clone(),
                config: Some(ScratchpadConfig {
                    name: name.clone(),
                    visible: true,
                    summon_position: None,
                    auto_hide_on_deactivate: *auto_hide_on_deactivate,
                    pinned_across_workspaces: *pinned_across_workspaces,
                }),
            });
            Ok(Some(win_id))
        }
        A2uiPlacement::Inline { .. } | A2uiPlacement::Docked { .. } => Ok(None),
    }
}

fn build_create_ops(
    surface_id: &str,
    panel_id: &PanelId,
    descriptor: PanelDescriptor,
    placement: &A2uiPlacement,
) -> Result<(Vec<Operation>, Option<WindowId>, bool), A2uiError> {
    let mut ops = Vec::new();
    match placement {
        A2uiPlacement::Inline { .. } => Ok((ops, None, false)),
        A2uiPlacement::Docked { target_node } => {
            ops.push(Operation::AddPanel {
                descriptor,
                target: target_node.clone().map(NodeId::from),
            });
            Ok((ops, None, true))
        }
        A2uiPlacement::Floating { .. } | A2uiPlacement::Scratchpad { .. } => {
            ops.push(Operation::AddPanel {
                descriptor,
                target: None,
            });
            let win_id = push_float_or_scratchpad_ops(&mut ops, surface_id, panel_id, placement)?;
            Ok((ops, win_id, true))
        }
    }
}

fn build_rehost_ops(
    existing: &A2uiSurfaceState,
    descriptor: PanelDescriptor,
    new_placement: &A2uiPlacement,
    fallback_target: Option<NodeId>,
) -> Result<(Vec<Operation>, Option<WindowId>, bool), A2uiError> {
    let from_mode = existing.placement.mode();
    let to_mode = new_placement.mode();
    let mut ops = Vec::new();
    let mut next_win = existing.floating_window_id.clone();
    let mut created = existing.docked_panel_created;

    if from_mode == to_mode
        && !matches!(
            to_mode,
            A2uiSurfaceMode::Floating | A2uiSurfaceMode::Scratchpad
        )
    {
        return Ok((ops, next_win, created));
    }

    match (from_mode, to_mode) {
        (A2uiSurfaceMode::Inline, A2uiSurfaceMode::Inline)
        | (A2uiSurfaceMode::Docked, A2uiSurfaceMode::Docked) => {}
        (A2uiSurfaceMode::Inline, A2uiSurfaceMode::Docked) => {
            let target_id = match new_placement {
                A2uiPlacement::Docked { target_node } => target_node.clone().map(NodeId::from),
                _ => None,
            }
            .or(fallback_target);
            if created {
                let target_tabs = target_id.ok_or_else(|| {
                    A2uiError::DockingOperation {
                        reason: "Reopening a previously docked A2UI surface from Inline requires target_node (or use A2uiHostSession::rehost_surface_in_docking).".into(),
                    }
                })?;
                ops.push(Operation::ReopenPanel {
                    panel: existing.panel_id.clone(),
                    target_tabs,
                    index: 0,
                });
            } else {
                ops.push(Operation::AddPanel {
                    descriptor,
                    target: target_id,
                });
                created = true;
            }
            next_win = None;
        }
        (A2uiSurfaceMode::Inline, A2uiSurfaceMode::Floating | A2uiSurfaceMode::Scratchpad) => {
            if created {
                let target_tabs = fallback_target.ok_or_else(|| {
                    A2uiError::DockingOperation {
                        reason: "Reopening a previously docked A2UI surface to Floating requires A2uiHostSession::rehost_surface_in_docking.".into(),
                    }
                })?;
                ops.push(Operation::ReopenPanel {
                    panel: existing.panel_id.clone(),
                    target_tabs,
                    index: 0,
                });
            } else {
                ops.push(Operation::AddPanel {
                    descriptor,
                    target: None,
                });
                created = true;
            }
            next_win = push_float_or_scratchpad_ops(
                &mut ops,
                &existing.surface_id,
                &existing.panel_id,
                new_placement,
            )?;
        }
        (A2uiSurfaceMode::Docked, A2uiSurfaceMode::Inline) => {
            ops.push(Operation::ClosePanel {
                panel: existing.panel_id.clone(),
            });
            next_win = None;
        }
        (A2uiSurfaceMode::Docked, A2uiSurfaceMode::Floating | A2uiSurfaceMode::Scratchpad) => {
            next_win = push_float_or_scratchpad_ops(
                &mut ops,
                &existing.surface_id,
                &existing.panel_id,
                new_placement,
            )?;
        }
        (A2uiSurfaceMode::Floating | A2uiSurfaceMode::Scratchpad, A2uiSurfaceMode::Docked) => {
            let target_panel = match new_placement {
                A2uiPlacement::Docked { target_node } => target_node.clone().map(PanelId::from),
                _ => None,
            };
            if let Some(win) = &existing.floating_window_id {
                ops.push(Operation::DockFloatingWindow {
                    window: win.clone(),
                    target_panel,
                });
            }
            next_win = None;
        }
        (A2uiSurfaceMode::Floating | A2uiSurfaceMode::Scratchpad, A2uiSurfaceMode::Inline) => {
            if let Some(win) = &existing.floating_window_id {
                ops.push(Operation::CloseFloatingWindow {
                    window: win.clone(),
                });
            } else {
                ops.push(Operation::ClosePanel {
                    panel: existing.panel_id.clone(),
                });
            }
            next_win = None;
        }
        (
            A2uiSurfaceMode::Floating | A2uiSurfaceMode::Scratchpad,
            A2uiSurfaceMode::Floating | A2uiSurfaceMode::Scratchpad,
        ) => {
            if let Some(win) = &existing.floating_window_id {
                match new_placement {
                    A2uiPlacement::Scratchpad {
                        name,
                        auto_hide_on_deactivate,
                        pinned_across_workspaces,
                        ..
                    } => {
                        ops.push(Operation::SetScratchpad {
                            window: win.clone(),
                            config: Some(ScratchpadConfig {
                                name: name.clone(),
                                visible: true,
                                summon_position: None,
                                auto_hide_on_deactivate: *auto_hide_on_deactivate,
                                pinned_across_workspaces: *pinned_across_workspaces,
                            }),
                        });
                    }
                    A2uiPlacement::Floating { .. } if from_mode == A2uiSurfaceMode::Scratchpad => {
                        ops.push(Operation::SetScratchpad {
                            window: win.clone(),
                            config: None,
                        });
                    }
                    _ => {}
                }
                next_win = Some(win.clone());
            } else {
                next_win = push_float_or_scratchpad_ops(
                    &mut ops,
                    &existing.surface_id,
                    &existing.panel_id,
                    new_placement,
                )?;
            }
        }
    }

    Ok((ops, next_win, created))
}

fn validate_permission_manifest(
    permissions: &[PermissionManifestEntry],
) -> Result<BTreeMap<String, PermissionManifestEntry>, A2uiError> {
    let mut perm_map = BTreeMap::new();
    for entry in permissions {
        if entry.permission_id.trim().is_empty() || perm_map.contains_key(&entry.permission_id) {
            return Err(A2uiError::MalformedStream {
                reason: format!("Invalid or duplicate permission '{}'.", entry.permission_id),
            });
        }
        if matches!(
            entry.sensitivity,
            SensitivityClass::HardwareCapture | SensitivityClass::Destructive
        ) && entry.policy == PermissionPolicy::GrantedByDefault
        {
            return Err(A2uiError::PermissionDenied {
                permission_id: entry.permission_id.clone(),
                reason: "Least-privilege forbids GrantedByDefault for HardwareCapture/Destructive."
                    .into(),
            });
        }
        perm_map.insert(entry.permission_id.clone(), entry.clone());
    }
    Ok(perm_map)
}

fn validate_component_nodes(
    components: &[A2uiComponentNode],
    root_id: &str,
    catalog_ids: &[String],
    catalog: &A2uiCatalog,
) -> Result<BTreeMap<String, A2uiComponentNode>, A2uiError> {
    if components.len() > MAX_A2UI_COMPONENTS_PER_SURFACE {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_COMPONENTS_PER_SURFACE".into(),
            detail: format!("{} > {MAX_A2UI_COMPONENTS_PER_SURFACE}", components.len()),
        });
    }
    let allowed_catalogs: BTreeSet<&str> = catalog_ids.iter().map(String::as_str).collect();
    let mut map = BTreeMap::new();
    for node in components {
        if !is_valid_ascii_id(&node.id, 128) {
            return Err(A2uiError::InvalidGraph {
                reason: format!("Invalid component ID '{}'.", node.id),
            });
        }
        if !allowed_catalogs.contains(node.catalog_id.as_str()) {
            return Err(A2uiError::UnknownCatalog {
                catalog_id: node.catalog_id.clone(),
            });
        }
        let Some(def) = catalog.lookup_component(&node.catalog_id, &node.component_type) else {
            return Err(A2uiError::UnknownComponent {
                catalog_id: node.catalog_id.clone(),
                component_type: node.component_type.clone(),
            });
        };
        if !node.children.is_empty() && !def.accepts_children {
            return Err(A2uiError::InvalidGraph {
                reason: format!(
                    "Component '{}' ({}:{}) does not accept children.",
                    node.id, node.catalog_id, node.component_type
                ),
            });
        }
        for bound in node.props.values() {
            validate_bound_value(bound, catalog)?;
        }
        if map.insert(node.id.clone(), node.clone()).is_some() {
            return Err(A2uiError::InvalidGraph {
                reason: "Duplicate component ID in updateComponents.".into(),
            });
        }
    }
    if !map.contains_key(root_id) {
        return Err(A2uiError::InvalidGraph {
            reason: format!("root_id '{root_id}' missing from components."),
        });
    }
    validate_component_dag(root_id, &map)?;
    Ok(map)
}

fn validate_bound_value(
    bound: &crate::a2ui::protocol::A2uiBoundValue,
    catalog: &A2uiCatalog,
) -> Result<(), A2uiError> {
    match bound {
        crate::a2ui::protocol::A2uiBoundValue::Literal(_) => Ok(()),
        crate::a2ui::protocol::A2uiBoundValue::Path { path } => {
            parse_json_pointer(path)?;
            Ok(())
        }
        crate::a2ui::protocol::A2uiBoundValue::Call { function, args } => {
            let is_valid_agent_cb =
                function.starts_with("agent.") && is_valid_ascii_id(function, 128);
            if !is_valid_agent_cb && catalog.lookup_function(function).is_none() {
                return Err(A2uiError::UnknownFunction {
                    function_id: function.clone(),
                });
            }
            for v in args.values() {
                validate_bound_value(v, catalog)?;
            }
            Ok(())
        }
    }
}

fn validate_component_dag(
    root_id: &str,
    components: &BTreeMap<String, A2uiComponentNode>,
) -> Result<(), A2uiError> {
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    dfs_component(root_id, 1, components, &mut visiting, &mut visited)
}

fn dfs_component(
    id: &str,
    depth: usize,
    components: &BTreeMap<String, A2uiComponentNode>,
    visiting: &mut BTreeSet<String>,
    visited: &mut BTreeSet<String>,
) -> Result<(), A2uiError> {
    if depth > MAX_A2UI_TREE_DEPTH {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_TREE_DEPTH".into(),
            detail: format!("component '{id}' depth {depth} > {MAX_A2UI_TREE_DEPTH}"),
        });
    }
    if !visiting.insert(id.to_owned()) {
        return Err(A2uiError::InvalidGraph {
            reason: format!("Cycle detected in A2UI component graph at '{id}'."),
        });
    }
    if !visited.contains(id) {
        let node = components.get(id).ok_or_else(|| A2uiError::InvalidGraph {
            reason: format!("Dangling child component reference '{id}'."),
        })?;
        for child_id in &node.children {
            dfs_component(child_id, depth + 1, components, visiting, visited)?;
        }
        visited.insert(id.to_owned());
    }
    visiting.remove(id);
    Ok(())
}

fn is_valid_ascii_id(raw: &str, max_len: usize) -> bool {
    !raw.is_empty()
        && raw.len() <= max_len
        && raw
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "_.-:".contains(ch))
}

fn validated_rect(x: f64, y: f64, width: f64, height: f64) -> Result<Rect, A2uiError> {
    if !x.is_finite()
        || !y.is_finite()
        || !width.is_finite()
        || !height.is_finite()
        || width < 120.0
        || height < 80.0
        || width > 16384.0
        || height > 16384.0
        || x.abs() > 65536.0
        || y.abs() > 65536.0
    {
        return Err(A2uiError::DockingOperation {
            reason: format!("Invalid floating window geometry ({x}, {y}, {width}x{height})."),
        });
    }
    Ok(Rect {
        x: x.round() as i32,
        y: y.round() as i32,
        width: width.round() as i32,
        height: height.round() as i32,
    })
}

fn json_to_state_value(raw: &Value, ty: &StateValueType) -> Result<StateValue, A2uiError> {
    match ty {
        StateValueType::Bool => {
            raw.as_bool()
                .map(StateValue::Bool)
                .ok_or_else(|| A2uiError::RuntimeSync {
                    reason: "expected bool state value".into(),
                })
        }
        StateValueType::Int => {
            raw.as_i64()
                .map(StateValue::Int)
                .ok_or_else(|| A2uiError::RuntimeSync {
                    reason: "expected i64 state value".into(),
                })
        }
        StateValueType::Float => raw
            .as_f64()
            .filter(|v| v.is_finite())
            .map(StateValue::Float)
            .ok_or_else(|| A2uiError::RuntimeSync {
                reason: "expected finite float state value".into(),
            }),
        StateValueType::String | StateValueType::Enum { .. } => raw
            .as_str()
            .map(|s| StateValue::String(s.to_owned()))
            .ok_or_else(|| A2uiError::RuntimeSync {
                reason: "expected string state value".into(),
            }),
        StateValueType::StringList => {
            let arr = raw.as_array().ok_or_else(|| A2uiError::RuntimeSync {
                reason: "expected string array state value".into(),
            })?;
            let mut items = Vec::with_capacity(arr.len());
            for item in arr {
                let s = item.as_str().ok_or_else(|| A2uiError::RuntimeSync {
                    reason: "expected string element in StringList".into(),
                })?;
                items.push(s.to_owned());
            }
            Ok(StateValue::StringList(items))
        }
        StateValueType::FloatSeries => {
            let arr = raw.as_array().ok_or_else(|| A2uiError::RuntimeSync {
                reason: "expected float array state value".into(),
            })?;
            let mut items = Vec::with_capacity(arr.len());
            for item in arr {
                let v = item.as_f64().filter(|f| f.is_finite()).ok_or_else(|| {
                    A2uiError::RuntimeSync {
                        reason: "expected finite float element in FloatSeries".into(),
                    }
                })?;
                items.push(v as f32);
            }
            Ok(StateValue::FloatSeries(items))
        }
    }
}

fn json_to_loose_state_value(raw: &Value) -> Option<StateValue> {
    if let Some(b) = raw.as_bool() {
        Some(StateValue::Bool(b))
    } else if let Some(i) = raw.as_i64() {
        Some(StateValue::Int(i))
    } else if let Some(f) = raw.as_f64().filter(|v| v.is_finite()) {
        Some(StateValue::Float(f))
    } else {
        raw.as_str().map(|s| StateValue::String(s.to_owned()))
    }
}
