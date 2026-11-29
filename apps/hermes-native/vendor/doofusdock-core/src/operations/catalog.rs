use super::Operation;
use crate::*;
use serde::{Deserialize, Serialize};

/// Host-aware support summary for a stable family of built-in operations.
/// Core availability describes the canonical model API; host availability
/// describes whether the supplied host declares the capabilities needed to
/// realize that operation family.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltinOperationSupport {
    pub id: String,
    pub operation_names: Vec<String>,
    pub required_host_capabilities: Vec<String>,
    pub required_any_host_capabilities: Vec<String>,
    pub missing_host_capabilities: Vec<String>,
    pub core_available: bool,
    pub host_available: bool,
    pub applicable_target_kinds: Vec<String>,
    pub constraints: Vec<String>,
    pub reason: String,
}

/// Operation-level, host-aware catalog entry with its strict request schema.
/// Family policy is repeated on each operation so clients can discover one
/// command without having to join multiple registry responses themselves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuiltinOperationDescriptor {
    pub name: String,
    pub family: String,
    pub request_schema: serde_json::Value,
    pub required_host_capabilities: Vec<String>,
    pub required_any_host_capabilities: Vec<String>,
    pub missing_host_capabilities: Vec<String>,
    pub core_available: bool,
    pub host_available: bool,
    pub applicable_target_kinds: Vec<String>,
    pub constraints: Vec<String>,
    pub reason: String,
}

/// Read-only result for checking one proposed operation against a particular
/// document snapshot and host declaration. It never commits or changes history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OperationPreflightReport {
    pub document_id: String,
    pub source_revision: u64,
    pub operation_id: String,
    pub target_ids: Vec<String>,
    pub core_available: bool,
    pub host_available: bool,
    pub supported: bool,
    pub required_host_capabilities: Vec<String>,
    pub required_any_host_capabilities: Vec<String>,
    pub missing_host_capabilities: Vec<String>,
    pub rejection_code: Option<String>,
    pub reason: String,
}

impl OperationPreflightReport {
    pub fn validate(&self) -> DockResult<()> {
        const ERROR_CODES: &[&str] = &[
            "invalid_id",
            "duplicate_id",
            "not_found",
            "invalid_layout",
            "constraint_violation",
            "unsupported_operation",
            "serialization_error",
            "schema_error",
            "resource_limit",
            "extension_error",
            "persistence_error",
            "conflict",
        ];
        let invalid = self.document_id.is_empty()
            || self.document_id.len() > 4096
            || self.document_id.chars().any(char::is_control)
            || self.operation_id.is_empty()
            || self.operation_id.len() > 256
            || !self.operation_id.chars().all(|character| {
                character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
            })
            || self.target_ids.len() > MAX_PREFLIGHT_TARGETS
            || self.target_ids.iter().any(|target| {
                target.is_empty() || target.len() > 4096 || target.chars().any(char::is_control)
            })
            || self.missing_host_capabilities.len() > 1024
            || self.missing_host_capabilities.iter().any(|capability| {
                capability.is_empty()
                    || capability.len() > 256
                    || !capability.chars().all(|character| {
                        character.is_ascii_alphanumeric() || "_.:-".contains(character)
                    })
            })
            || self.required_host_capabilities.len() > 1024
            || self.required_any_host_capabilities.len() > 1024
            || self
                .required_host_capabilities
                .iter()
                .chain(self.required_any_host_capabilities.iter())
                .any(|capability| {
                    capability.is_empty()
                        || capability.len() > 256
                        || !capability.chars().all(|character| {
                            character.is_ascii_alphanumeric() || "_.:-".contains(character)
                        })
                })
            || self.reason.is_empty()
            || self.reason.len() > 4096
            || self.reason.chars().any(char::is_control)
            || self.supported != (self.core_available && self.host_available)
            || (self.core_available && self.rejection_code.is_some())
            || (!self.core_available
                && !self
                    .rejection_code
                    .as_deref()
                    .is_some_and(|code| ERROR_CODES.contains(&code)))
            || (self.host_available && !self.missing_host_capabilities.is_empty())
            || (!self.host_available && self.missing_host_capabilities.is_empty());
        if invalid {
            return Err(DockError::new(
                ErrorCode::InvalidLayout,
                "Operation preflight report is inconsistent or exceeds its bounds.",
                &self.operation_id,
            ));
        }
        let unique: std::collections::BTreeSet<_> = self.target_ids.iter().collect();
        if unique.len() != self.target_ids.len() {
            return Err(DockError::new(
                ErrorCode::DuplicateId,
                "Operation preflight targets must be unique.",
                &self.operation_id,
            ));
        }
        Ok(())
    }
}

pub(super) const MAX_PREFLIGHT_TARGETS: usize = 1024;
type OperationFamilyDefinition = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
    &'static [&'static str],
);

/// Return the built-in operation families and explain any host requirements
/// that are not declared by `host`.
pub fn builtin_operation_support(
    host: &HostCapabilities,
) -> DockResult<Vec<BuiltinOperationSupport>> {
    host.validate()?;
    const FAMILIES: &[OperationFamilyDefinition] = &[
        (
            "layout_edit",
            &[
                "set_panel_workspace_memberships",
                "set_tab_pinned",
                "convert_container",
                "set_stack_expanded",
                "raise_layer",
                "lower_layer",
                "select_layer",
                "tab_panel",
                "center_panel",
                "center_panel_group",
                "swap_panels",
                "root_panel",
                "split_panel",
                "reorder_panel",
                "close_panel",
                "close_panel_group",
                "reopen_panel",
                "resize_split",
                "set_group_minimized",
                "auto_hide",
                "pin_panel",
                "maximize",
                "restore_maximized",
                "select_tab",
                "activate_document_group",
                "add_panel",
                "add_group",
                "clear_layout",
            ],
            &[],
            &[],
        ),
        (
            "floating_window_control",
            &[
                "float_panel",
                "float_group",
                "set_scratchpad",
                "update_floating_window",
                "activate_floating_window",
                "dock_floating_window",
                "close_floating_window",
            ],
            &[],
            &["native_viewport", "embedded_viewport"],
        ),
        (
            "floating_window_picture_in_picture",
            &["set_picture_in_picture"],
            &["picture_in_picture"],
            &[],
        ),
        (
            "floating_window_recovery",
            &["recover_floating_window"],
            &["native_viewport", "monitor_dpi_query"],
            &[],
        ),
        (
            "extension_payload_update",
            &["update_extension_payload"],
            &[],
            &[],
        ),
    ];
    let mut reports: Vec<_> = FAMILIES
        .iter()
        .map(|(id, names, required, required_any)| {
            let required_host_capabilities: Vec<_> =
                required.iter().map(|value| (*value).to_owned()).collect();
            let required_any_host_capabilities: Vec<_> = required_any
                .iter()
                .map(|value| (*value).to_owned())
                .collect();
            let missing_required: Vec<_> = required_host_capabilities
                .iter()
                .filter(|capability| !host.supported.contains(*capability))
                .cloned()
                .collect();
            let missing_alternative_group = !required_any_host_capabilities.is_empty()
                && !required_any_host_capabilities
                    .iter()
                    .any(|capability| host.supported.contains(capability));
            let mut missing_host_capabilities = missing_required.clone();
            if missing_alternative_group {
                missing_host_capabilities.extend(required_any_host_capabilities.iter().cloned());
            }
            missing_host_capabilities.sort();
            missing_host_capabilities.dedup();
            let host_available = missing_host_capabilities.is_empty();
            let (target_kinds, constraints): (&[&str], &[&str]) = match *id {
                "layout_edit" => (
                    &["panel", "container", "window", "workspace"],
                    &[
                        "Canonical layout validation must pass.",
                        "Panel close, reparent, docking-edge, and provider policies apply.",
                        "Every accepted change is committed through the revision-checked service.",
                    ],
                ),
                "floating_window_control" => (
                    &["panel", "group", "window"],
                    &[
                        "Panel descriptor must permit floating where a panel is moved.",
                        "The host must declare either native_viewport or embedded_viewport.",
                        "Close and dock-back operations preserve forbidden-close groups atomically.",
                    ],
                ),
                "floating_window_picture_in_picture" => (
                    &["window", "panel"],
                    &[
                        "The host must declare picture_in_picture.",
                        "The floating window must contain exactly one panel with bounded geometry.",
                        "The native adapter fixes size and raises the PiP viewport above ordinary windows.",
                    ],
                ),
                "floating_window_recovery" => (
                    &["window", "monitor"],
                    &[
                        "The host must declare native_viewport and monitor_dpi_query.",
                        "Recovery geometry and monitor identity are validated before commit.",
                        "Recovery preserves window content when host recreation fails.",
                    ],
                ),
                "extension_payload_update" => (
                    &["container"],
                    &[
                        "The extension container and payload must pass registered schema validation.",
                        "Payload updates are bounded and become ordinary undoable transactions.",
                    ],
                ),
                _ => unreachable!("static operation family has metadata"),
            };
            let reason = if host_available {
                "Core operation family is available; the host declares all required capabilities."
                    .to_owned()
            } else {
                let mut clauses = Vec::new();
                if !missing_required.is_empty() {
                    clauses.push(format!(
                        "all of these capabilities are required: {}",
                        missing_required.join(", ")
                    ));
                }
                if missing_alternative_group {
                    clauses.push(format!(
                        "at least one of these capabilities is required: {}",
                        required_any_host_capabilities.join(", ")
                    ));
                }
                format!(
                    "Core operation family is available, but the host lacks {}.",
                    clauses.join("; ")
                )
            };
            BuiltinOperationSupport {
                id: (*id).to_owned(),
                operation_names: names.iter().map(|value| (*value).to_owned()).collect(),
                required_host_capabilities,
                required_any_host_capabilities,
                missing_host_capabilities,
                core_available: true,
                host_available,
                applicable_target_kinds: target_kinds
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
                constraints: constraints
                    .iter()
                    .map(|value| (*value).to_owned())
                    .collect(),
                reason,
            }
        })
        .collect();
    reports.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(reports)
}

/// Generate the strict JSON Schema for the public tagged `Operation` request.
/// This schema describes wire shape; document policy and host support are
/// still evaluated by [`preflight_operation`].
pub fn builtin_operation_json_schema() -> serde_json::Value {
    const OPERATIONS: &[(&str, &[(&str, bool)])] = &[
        (
            "set_panel_workspace_memberships",
            &[("panel", true), ("tags", true)],
        ),
        ("set_tab_pinned", &[("panel", true), ("pinned", true)]),
        (
            "convert_container",
            &[("container", true), ("target", true)],
        ),
        (
            "set_stack_expanded",
            &[("container", true), ("child", true), ("expanded", true)],
        ),
        ("raise_layer", &[("container", true), ("child", true)]),
        ("lower_layer", &[("container", true), ("child", true)]),
        ("select_layer", &[("container", true), ("child", true)]),
        (
            "tab_panel",
            &[("panel", true), ("target_tabs", true), ("index", true)],
        ),
        ("center_panel", &[("panel", true), ("target_panel", true)]),
        (
            "center_panel_group",
            &[("panels", true), ("target_panel", true)],
        ),
        ("swap_panels", &[("first", true), ("second", true)]),
        ("root_panel", &[("panel", true)]),
        (
            "split_panel",
            &[
                ("panel", true),
                ("target", true),
                ("orientation", true),
                ("before", true),
                ("ratio", true),
            ],
        ),
        (
            "float_panel",
            &[
                ("panel", true),
                ("window", true),
                ("geometry", true),
                ("monitor", true),
                ("scale", true),
            ],
        ),
        (
            "float_group",
            &[
                ("group", true),
                ("window", true),
                ("geometry", true),
                ("monitor", true),
                ("scale", true),
            ],
        ),
        (
            "reorder_panel",
            &[("panel", true), ("container", true), ("index", true)],
        ),
        ("close_panel", &[("panel", true)]),
        ("close_panel_group", &[("panels", true)]),
        (
            "reopen_panel",
            &[("panel", true), ("target_tabs", true), ("index", true)],
        ),
        ("resize_split", &[("split", true), ("weights", true)]),
        (
            "set_group_minimized",
            &[("group", true), ("minimized", true)],
        ),
        ("auto_hide", &[("panel", true), ("edge", true)]),
        (
            "pin_panel",
            &[("panel", true), ("target_tabs", true), ("index", true)],
        ),
        ("maximize", &[("panel", true)]),
        ("restore_maximized", &[]),
        ("select_tab", &[("tabs", true), ("index", true)]),
        (
            "activate_document_group",
            &[("well", true), ("index", true)],
        ),
        (
            "update_extension_payload",
            &[("container", true), ("payload", true)],
        ),
        ("add_panel", &[("descriptor", true), ("target", false)]),
        (
            "add_group",
            &[
                ("descriptor", true),
                ("target", false),
                ("orientation", true),
                ("before", true),
                ("ratio", true),
            ],
        ),
        (
            "update_floating_window",
            &[("window", true), ("geometry", true)],
        ),
        ("set_scratchpad", &[("window", true), ("config", true)]),
        (
            "set_picture_in_picture",
            &[("window", true), ("enabled", true)],
        ),
        ("activate_floating_window", &[("window", true)]),
        (
            "recover_floating_window",
            &[
                ("window", true),
                ("geometry", true),
                ("monitor_id", true),
                ("scale", true),
            ],
        ),
        (
            "dock_floating_window",
            &[("window", true), ("target_panel", false)],
        ),
        ("close_floating_window", &[("window", true)]),
        ("clear_layout", &[]),
    ];
    let mut branches = Vec::with_capacity(OPERATIONS.len());
    for (operation, fields) in OPERATIONS {
        let mut properties = serde_json::Map::from_iter([(
            "operation".into(),
            serde_json::json!({"const": operation}),
        )]);
        let mut required = vec![serde_json::Value::String("operation".into())];
        if !fields.is_empty() {
            let mut argument_properties = serde_json::Map::new();
            let mut argument_required = Vec::new();
            for (field, is_required) in *fields {
                argument_properties
                    .insert((*field).into(), operation_field_schema(operation, field));
                if *is_required {
                    argument_required.push((*field).to_owned());
                }
            }
            properties.insert(
                "arguments".into(),
                serde_json::json!({
                    "type": "object",
                    "properties": argument_properties,
                    "required": argument_required,
                    "additionalProperties": false,
                }),
            );
            required.push(serde_json::Value::String("arguments".into()));
        }
        branches.push(serde_json::json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        }));
    }
    serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "DoofusDock Operation",
        "description": "Strict wire-shape schema. Use preflight_operation for document and host support.",
        "oneOf": branches,
        "$defs": operation_schema_definitions(),
    })
}

/// Return every built-in operation with its strict wire schema and the
/// host-capability explanation for its support family. The returned list is
/// stable by operation name and contains no document-specific preflight data.
pub fn builtin_operation_catalog(
    host: &HostCapabilities,
) -> DockResult<Vec<BuiltinOperationDescriptor>> {
    let support = builtin_operation_support(host)?;
    let schema = builtin_operation_json_schema();
    let branches = schema["oneOf"].as_array().ok_or_else(|| {
        DockError::new(
            ErrorCode::InvalidLayout,
            "Built-in operation schema is missing its branch list.",
            "builtin_operation_catalog",
        )
    })?;
    let mut request_schemas = std::collections::BTreeMap::new();
    for branch in branches {
        let name = branch["properties"]["operation"]
            .get("const")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                DockError::new(
                    ErrorCode::InvalidLayout,
                    "Built-in operation schema contains an unidentified branch.",
                    "builtin_operation_catalog",
                )
            })?;
        if request_schemas
            .insert(name.to_owned(), branch.clone())
            .is_some()
        {
            return Err(DockError::new(
                ErrorCode::DuplicateId,
                "Built-in operation schema contains a duplicate operation.",
                name,
            ));
        }
    }

    let mut descriptors = Vec::with_capacity(request_schemas.len());
    for family in support {
        for name in family.operation_names {
            let request_schema = request_schemas.remove(&name).ok_or_else(|| {
                DockError::new(
                    ErrorCode::InvalidLayout,
                    "Built-in operation support metadata has no request schema.",
                    &name,
                )
            })?;
            descriptors.push(BuiltinOperationDescriptor {
                name,
                family: family.id.clone(),
                request_schema,
                required_host_capabilities: family.required_host_capabilities.clone(),
                required_any_host_capabilities: family.required_any_host_capabilities.clone(),
                missing_host_capabilities: family.missing_host_capabilities.clone(),
                core_available: family.core_available,
                host_available: family.host_available,
                applicable_target_kinds: family.applicable_target_kinds.clone(),
                constraints: family.constraints.clone(),
                reason: family.reason.clone(),
            });
        }
    }
    if let Some(unmatched) = request_schemas.keys().next() {
        return Err(DockError::new(
            ErrorCode::InvalidLayout,
            "Built-in operation schema has no support family.",
            unmatched,
        ));
    }
    descriptors.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(descriptors)
}

fn operation_field_schema(operation: &str, field: &str) -> serde_json::Value {
    use serde_json::json;
    match field {
        "descriptor" => json!({"$ref": "#/$defs/PanelDescriptor"}),
        "geometry" => json!({"$ref": "#/$defs/Rect"}),
        "config" if operation == "set_scratchpad" => json!({
            "anyOf": [
                {"$ref": "#/$defs/ScratchpadConfig"},
                {"type": "null"}
            ]
        }),
        "target" if operation == "convert_container" => {
            json!({"$ref": "#/$defs/ContainerModality"})
        }
        "target" if matches!(operation, "add_panel" | "add_group") => {
            json!({"type": ["string", "null"], "minLength": 1})
        }
        "target_panel" if operation == "dock_floating_window" => {
            json!({"type": ["string", "null"], "minLength": 1})
        }
        "panel" | "first" | "second" | "target_tabs" | "target_panel" | "container" | "child"
        | "target" | "group" | "window" | "split" | "tabs" | "well" | "monitor" | "monitor_id" => {
            json!({"type": "string", "minLength": 1, "maxLength": 4096})
        }
        "panels" => json!({
            "type": "array", "minItems": 1,
            "maxItems": if operation == "center_panel_group" { MAX_PREFLIGHT_TARGETS - 1 } else { MAX_PREFLIGHT_TARGETS },
            "items": {"type": "string", "minLength": 1, "maxLength": 4096}
        }),
        "tags" => json!({
            "type": "array", "maxItems": 64, "uniqueItems": true,
            "items": {"type": "string", "minLength": 1, "maxLength": 64, "pattern": "^[A-Za-z0-9_.:-]+$"}
        }),
        "pinned" | "expanded" | "before" | "enabled" | "minimized" => json!({"type": "boolean"}),
        "orientation" => json!({"$ref": "#/$defs/Orientation"}),
        "ratio" => json!({
            "type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 1
        }),
        "scale" => json!({"type": "number", "exclusiveMinimum": 0}),
        "index" => json!({"type": "integer", "minimum": 0}),
        "edge" => json!({"$ref": "#/$defs/DockEdge"}),
        "weights" => json!({
            "type": "array", "minItems": 2, "maxItems": 256,
            "items": {"type": "number", "exclusiveMinimum": 0}
        }),
        "payload" => json!({"type": "string", "maxLength": 4096}),
        _ => json!({}),
    }
}

fn operation_schema_definitions() -> serde_json::Value {
    serde_json::json!({
        "Orientation": {"type": "string", "enum": ["horizontal", "vertical"]},
        "DockEdge": {"type": "integer", "enum": [0, 1, 2, 3]},
        "Rect": {
            "type": "object",
            "properties": {
                "x": {"type": "integer"}, "y": {"type": "integer"},
                "width": {"type": "integer"}, "height": {"type": "integer"}
            },
            "required": ["x", "y", "width", "height"],
            "additionalProperties": true
        },
        "Point": {
            "type": "object",
            "properties": {"x": {"type": "integer"}, "y": {"type": "integer"}},
            "required": ["x", "y"],
            "additionalProperties": true
        },
        "ScratchpadConfig": {
            "type": "object",
            "properties": {
                "name": {"type": "string", "minLength": 1, "maxLength": 64, "pattern": "^[A-Za-z0-9_.-]+$"},
                "visible": {"type": "boolean"},
                "summon_position": {"anyOf": [{"$ref": "#/$defs/Point"}, {"type": "null"}]},
                "auto_hide_on_deactivate": {"type": "boolean"},
                "pinned_across_workspaces": {"type": "boolean"}
            },
            "required": ["name"],
            "additionalProperties": true
        },
        "SizeArray": {
            "type": "array", "items": {"type": "integer"}, "minItems": 2, "maxItems": 2
        },
        "DockingCapabilities": {
            "type": "object",
            "properties": {
                "allow_tab": {"type": "boolean"}, "allow_split": {"type": "boolean"},
                "allow_float": {"type": "boolean"}, "allow_auto_hide": {"type": "boolean"},
                "allowed_edges": {"type": "array", "items": {"$ref": "#/$defs/DockEdge"}}
            },
            "additionalProperties": true
        },
        "PanelDescriptor": {
            "type": "object",
            "properties": {
                "id": {"type": "string", "minLength": 1},
                "title_key": {"type": "string"}, "icon_key": {"type": "string"},
                "min": {"$ref": "#/$defs/SizeArray"}, "max": {"$ref": "#/$defs/SizeArray"},
                "close_policy": {"type": "integer", "enum": [0, 1, 2]},
                "persistence": {"type": "integer", "enum": [0, 1, 2]},
                "provider": {"type": "string"},
                "reparent": {"type": "integer", "enum": [0, 1, 2]},
                "docking": {"$ref": "#/$defs/DockingCapabilities"}
            },
            "required": ["id", "title_key", "icon_key", "min", "max", "provider"],
            "additionalProperties": true
        },
        "ContainerModality": {
            "oneOf": [
                {"type": "object", "properties": {"kind": {"const": "tabbed"}, "configuration": {"type": "object", "properties": {"active_index": {"type": "integer", "minimum": 0}}, "required": ["active_index"], "additionalProperties": false}}, "required": ["kind", "configuration"], "additionalProperties": false},
                {"type": "object", "properties": {"kind": {"const": "split"}, "configuration": {"type": "object", "properties": {"orientation": {"$ref": "#/$defs/Orientation"}, "weights": {"type": "array", "items": {"type": "number", "exclusiveMinimum": 0}}}, "required": ["orientation", "weights"], "additionalProperties": false}}, "required": ["kind", "configuration"], "additionalProperties": false},
                {"type": "object", "properties": {"kind": {"const": "accordion"}, "configuration": {"type": "object", "properties": {"multiple": {"type": "boolean"}}, "required": ["multiple"], "additionalProperties": false}}, "required": ["kind", "configuration"], "additionalProperties": false},
                {"type": "object", "properties": {"kind": {"const": "shade_stack"}}, "required": ["kind"], "additionalProperties": false},
                {"type": "object", "properties": {"kind": {"const": "grid"}, "configuration": {"type": "object", "properties": {"columns": {"type": "integer", "minimum": 1, "maximum": 64}, "gap": {"type": "integer", "minimum": 0, "maximum": 256}}, "required": ["columns", "gap"], "additionalProperties": false}}, "required": ["kind", "configuration"], "additionalProperties": false},
                {"type": "object", "properties": {"kind": {"const": "spatial"}}, "required": ["kind"], "additionalProperties": false},
                {"type": "object", "properties": {"kind": {"const": "node_graph"}}, "required": ["kind"], "additionalProperties": false},
                {"type": "object", "properties": {"kind": {"const": "layered"}}, "required": ["kind"], "additionalProperties": false}
            ]
        }
    })
}

/// Check a proposed operation against the canonical document and host without
/// applying it. Core validation uses the same operation path as execution;
/// native availability is assessed from declared host capability IDs.
pub fn preflight_operation(
    document: &LayoutDocument,
    operation: &Operation,
    host: &HostCapabilities,
) -> DockResult<OperationPreflightReport> {
    host.validate()?;
    let operation_id = operation.id().to_owned();
    let target_ids = operation_target_ids(operation)?;
    let family = builtin_operation_support(host)?
        .into_iter()
        .find(|family| {
            family
                .operation_names
                .iter()
                .any(|name| name == &operation_id)
        })
        .ok_or_else(|| {
            DockError::new(
                ErrorCode::NotFound,
                "Built-in operation is missing from the support catalog.",
                &operation_id,
            )
        })?;
    let check = apply_operation(document, operation.clone());
    let (core_available, rejection_code, core_reason) = match check {
        Ok(_) => (true, None, None),
        Err(error) => (
            false,
            Some(error_code_name(error.code).to_owned()),
            Some(error.message),
        ),
    };
    let host_available = family.missing_host_capabilities.is_empty();
    let reason = if let Some(reason) = core_reason {
        reason
    } else if !host_available {
        family.reason.clone()
    } else {
        "Operation passes core validation and the host declares its required capabilities."
            .to_owned()
    };
    Ok(OperationPreflightReport {
        document_id: document.id.0.clone(),
        source_revision: document.revision,
        operation_id,
        target_ids,
        core_available,
        host_available,
        supported: core_available && host_available,
        required_host_capabilities: family.required_host_capabilities,
        required_any_host_capabilities: family.required_any_host_capabilities,
        missing_host_capabilities: family.missing_host_capabilities,
        rejection_code,
        reason,
    })
}

pub(super) fn operation_name(operation: &Operation) -> &'static str {
    match operation {
        Operation::SetTabPinned { .. } => "set_tab_pinned",
        Operation::SetPanelWorkspaceMemberships { .. } => "set_panel_workspace_memberships",
        Operation::ConvertContainer { .. } => "convert_container",
        Operation::SetStackExpanded { .. } => "set_stack_expanded",
        Operation::RaiseLayer { .. } => "raise_layer",
        Operation::LowerLayer { .. } => "lower_layer",
        Operation::SelectLayer { .. } => "select_layer",
        Operation::TabPanel { .. } => "tab_panel",
        Operation::CenterPanel { .. } => "center_panel",
        Operation::CenterPanelGroup { .. } => "center_panel_group",
        Operation::SwapPanels { .. } => "swap_panels",
        Operation::RootPanel { .. } => "root_panel",
        Operation::SplitPanel { .. } => "split_panel",
        Operation::FloatPanel { .. } => "float_panel",
        Operation::FloatGroup { .. } => "float_group",
        Operation::ReorderPanel { .. } => "reorder_panel",
        Operation::ClosePanel { .. } => "close_panel",
        Operation::ClosePanelGroup { .. } => "close_panel_group",
        Operation::ReopenPanel { .. } => "reopen_panel",
        Operation::ResizeSplit { .. } => "resize_split",
        Operation::SetGroupMinimized { .. } => "set_group_minimized",
        Operation::AutoHide { .. } => "auto_hide",
        Operation::PinPanel { .. } => "pin_panel",
        Operation::Maximize { .. } => "maximize",
        Operation::RestoreMaximized => "restore_maximized",
        Operation::SelectTab { .. } => "select_tab",
        Operation::ActivateDocumentGroup { .. } => "activate_document_group",
        Operation::UpdateExtensionPayload { .. } => "update_extension_payload",
        Operation::AddPanel { .. } => "add_panel",
        Operation::AddGroup { .. } => "add_group",
        Operation::UpdateFloatingWindow { .. } => "update_floating_window",
        Operation::SetScratchpad { .. } => "set_scratchpad",
        Operation::SetPictureInPicture { .. } => "set_picture_in_picture",
        Operation::ActivateFloatingWindow { .. } => "activate_floating_window",
        Operation::RecoverFloatingWindow { .. } => "recover_floating_window",
        Operation::DockFloatingWindow { .. } => "dock_floating_window",
        Operation::CloseFloatingWindow { .. } => "close_floating_window",
        Operation::ClearLayout => "clear_layout",
    }
}

fn operation_target_ids(operation: &Operation) -> DockResult<Vec<String>> {
    let mut targets = match operation {
        Operation::SetTabPinned { panel, .. }
        | Operation::SetPanelWorkspaceMemberships { panel, .. }
        | Operation::RootPanel { panel }
        | Operation::ClosePanel { panel }
        | Operation::AutoHide { panel, .. }
        | Operation::Maximize { panel } => vec![format!("panel:{}", panel.0)],
        Operation::TabPanel {
            panel, target_tabs, ..
        }
        | Operation::ReopenPanel {
            panel, target_tabs, ..
        }
        | Operation::PinPanel {
            panel, target_tabs, ..
        } => vec![
            format!("panel:{}", panel.0),
            format!("container:{}", target_tabs.0),
        ],
        Operation::CenterPanel {
            panel,
            target_panel,
        } => vec![
            format!("panel:{}", panel.0),
            format!("panel:{}", target_panel.0),
        ],
        Operation::CenterPanelGroup {
            panels,
            target_panel,
        } => {
            let mut targets: Vec<_> = panels
                .iter()
                .map(|panel| format!("panel:{}", panel.0))
                .collect();
            targets.push(format!("panel:{}", target_panel.0));
            targets
        }
        Operation::SwapPanels { first, second } => {
            vec![format!("panel:{}", first.0), format!("panel:{}", second.0)]
        }
        Operation::SplitPanel { panel, target, .. } => {
            vec![format!("panel:{}", panel.0), format!("node:{}", target.0)]
        }
        Operation::FloatPanel { panel, window, .. } => {
            vec![format!("panel:{}", panel.0), format!("window:{}", window.0)]
        }
        Operation::ReorderPanel {
            panel, container, ..
        } => vec![
            format!("panel:{}", panel.0),
            format!("container:{}", container.0),
        ],
        Operation::ConvertContainer { container, .. }
        | Operation::UpdateExtensionPayload { container, .. } => {
            vec![format!("container:{}", container.0)]
        }
        Operation::SetStackExpanded {
            container, child, ..
        }
        | Operation::RaiseLayer { container, child }
        | Operation::LowerLayer { container, child }
        | Operation::SelectLayer { container, child } => vec![
            format!("container:{}", container.0),
            format!("node:{}", child.0),
        ],
        Operation::FloatGroup { group, window, .. } => {
            vec![format!("group:{}", group.0), format!("window:{}", window.0)]
        }
        Operation::ClosePanelGroup { panels } => panels
            .iter()
            .map(|panel| format!("panel:{}", panel.0))
            .collect(),
        Operation::ResizeSplit { split, .. } => vec![format!("container:{}", split.0)],
        Operation::SetGroupMinimized { group, .. } => vec![format!("group:{}", group.0)],
        Operation::SelectTab { tabs, .. } => vec![format!("container:{}", tabs.0)],
        Operation::ActivateDocumentGroup { well, .. } => vec![format!("container:{}", well.0)],
        Operation::AddPanel { descriptor, target } => {
            let mut values = vec![format!("panel:{}", descriptor.id.0)];
            values.extend(
                target
                    .iter()
                    .map(|target| format!("container:{}", target.0)),
            );
            values
        }
        Operation::AddGroup {
            descriptor, target, ..
        } => {
            let mut values = vec![format!("group:{}", descriptor.id.0)];
            values.extend(
                target
                    .iter()
                    .map(|target| format!("container:{}", target.0)),
            );
            values
        }
        Operation::UpdateFloatingWindow { window, .. }
        | Operation::SetScratchpad { window, .. }
        | Operation::SetPictureInPicture { window, .. }
        | Operation::ActivateFloatingWindow { window }
        | Operation::RecoverFloatingWindow { window, .. }
        | Operation::CloseFloatingWindow { window } => vec![format!("window:{}", window.0)],
        Operation::DockFloatingWindow {
            window,
            target_panel,
        } => {
            let mut values = vec![format!("window:{}", window.0)];
            values.extend(
                target_panel
                    .iter()
                    .map(|panel| format!("panel:{}", panel.0)),
            );
            values
        }
        Operation::RestoreMaximized | Operation::ClearLayout => Vec::new(),
    };
    if targets.len() > MAX_PREFLIGHT_TARGETS {
        return Err(DockError::new(
            ErrorCode::ResourceLimit,
            "Operation preflight target list exceeds the supported limit.",
            format!("count={} limit={MAX_PREFLIGHT_TARGETS}", targets.len()),
        ));
    }
    if let Some(target) = targets
        .iter()
        .find(|target| target.len() > 4096 || target.chars().any(char::is_control))
    {
        return Err(DockError::new(
            ErrorCode::InvalidId,
            "Operation preflight target IDs must be bounded and printable.",
            target,
        ));
    }
    targets.sort();
    targets.dedup();
    Ok(targets)
}

pub(super) fn error_code_name(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::InvalidId => "invalid_id",
        ErrorCode::DuplicateId => "duplicate_id",
        ErrorCode::NotFound => "not_found",
        ErrorCode::InvalidLayout => "invalid_layout",
        ErrorCode::ConstraintViolation => "constraint_violation",
        ErrorCode::UnsupportedOperation => "unsupported_operation",
        ErrorCode::SerializationError => "serialization_error",
        ErrorCode::SchemaError => "schema_error",
        ErrorCode::ResourceLimit => "resource_limit",
        ErrorCode::ExtensionError => "extension_error",
        ErrorCode::PersistenceError => "persistence_error",
        ErrorCode::Conflict => "conflict",
    }
}
