//! Fail-closed compatibility adapters lowering Open-JSON-UI, OpenUI Lang, and
//! MCP Apps (`ui://`) descriptors into canonical bounded A2UI v1.0 messages.

use crate::a2ui::pointer::parse_json_pointer;
use crate::a2ui::protocol::{
    A2uiBoundValue, A2uiComponentNode, A2uiDataPatchOp, A2uiError, A2uiMessage, A2uiPlacement,
    MAX_A2UI_COMPONENTS_PER_SURFACE, MAX_A2UI_DATA_BYTES, MAX_A2UI_LINE_BYTES,
    MAX_A2UI_STREAM_MESSAGES, MAX_A2UI_TREE_DEPTH,
};
use crate::{PermissionManifestEntry, PermissionPolicy};
use doofus_ucm::{
    A2UI_BASIC_CATALOG_ID, A2UI_DOOFUSDOCK_CATALOG_ID, A2UI_PROTOCOL_VERSION, SensitivityClass,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_ADAPTER_INPUT_BYTES: usize = 256 * 1024;
pub const MAX_OPENUI_LINES: usize = 512;
pub const MAX_MCP_DECLARED_PERMISSIONS: usize = 64;

/// Structured Open-JSON-UI tree node lowered fail-closed to A2UI v1.0.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenJsonUiNode {
    #[serde(default)]
    pub id: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub props: BTreeMap<String, Value>,
    #[serde(default)]
    pub children: Vec<OpenJsonUiNode>,
}

/// Canonical Open-JSON-UI surface envelope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpenJsonUiDocument {
    pub surface_id: String,
    pub title: String,
    pub placement: A2uiPlacement,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub data: Option<BTreeMap<String, Value>>,
    pub root: OpenJsonUiNode,
}

/// Untrusted MCP App tool permission request declared inside a `ui://` descriptor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpAppDeclaredTool {
    pub tool_name: String,
    pub permission_id: String,
    pub sensitivity: SensitivityClass,
    pub justification: String,
}

/// Supported MCP App UI payload variants lowered onto the canonical A2UI runtime.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "snake_case", deny_unknown_fields)]
pub enum McpAppBody {
    OpenJsonUi {
        document: Box<OpenJsonUiDocument>,
    },
    OpenUiLang {
        source: String,
        #[serde(default)]
        role: Option<String>,
    },
    Markdown {
        markdown: String,
    },
}

/// Bounded MCP Apps (`ui://`) resource descriptor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpAppResourceDescriptor {
    pub uri: String,
    pub surface_id: String,
    pub title: String,
    pub placement: A2uiPlacement,
    #[serde(default)]
    pub declared_tools: Vec<McpAppDeclaredTool>,
    pub body: McpAppBody,
}

/// Lowered canonical A2UI v1.0 message sequence plus fail-closed permissions for an MCP App.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpAppLoweredBundle {
    pub uri: String,
    pub messages: Vec<A2uiMessage>,
    pub permission_manifest: Vec<PermissionManifestEntry>,
}

/// Encode lowered A2UI messages into bounded JSONL suitable for `A2uiHostSession::apply_jsonl_to_docking`.
pub fn encode_a2ui_messages_jsonl(messages: &[A2uiMessage]) -> Result<String, A2uiError> {
    if messages.len() > MAX_A2UI_STREAM_MESSAGES {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_STREAM_MESSAGES".into(),
            detail: format!(
                "encoded message count {} exceeds {MAX_A2UI_STREAM_MESSAGES}",
                messages.len()
            ),
        });
    }
    let mut lines = Vec::with_capacity(messages.len());
    for msg in messages {
        let line = serde_json::to_string(msg).map_err(|err| A2uiError::MalformedStream {
            reason: format!("Failed serializing A2UI message: {err}"),
        })?;
        if line.len() > MAX_A2UI_LINE_BYTES {
            return Err(A2uiError::LimitExceeded {
                limit_name: "MAX_A2UI_LINE_BYTES".into(),
                detail: format!(
                    "encoded message ({} bytes) exceeds {MAX_A2UI_LINE_BYTES}",
                    line.len()
                ),
            });
        }
        lines.push(line);
    }
    Ok(lines.join("\n"))
}

/// Lower an Open-JSON-UI JSON payload into canonical A2UI v1.0 messages (fail-closed).
pub fn translate_open_json_ui(json: &str) -> Result<Vec<A2uiMessage>, A2uiError> {
    ensure_bounded_input(json, "Open-JSON-UI")?;
    let doc: OpenJsonUiDocument =
        serde_json::from_str(json).map_err(|err| A2uiError::MalformedStream {
            reason: format!("Invalid Open-JSON-UI JSON: {err}"),
        })?;
    lower_open_json_ui_document(doc)
}

/// Lower OpenUI Lang line-oriented declarative DSL into canonical A2UI v1.0 messages (fail-closed).
pub fn translate_openui_lang(
    source: &str,
    surface_id: &str,
    title: &str,
    placement: A2uiPlacement,
) -> Result<Vec<A2uiMessage>, A2uiError> {
    translate_openui_lang_with_role(source, surface_id, title, placement, None)
}

/// Lower an MCP Apps (`ui://`) JSON descriptor into canonical A2UI messages and fail-closed permissions.
pub fn translate_mcp_app_resource(json: &str) -> Result<McpAppLoweredBundle, A2uiError> {
    ensure_bounded_input(json, "MCP App resource")?;
    let desc: McpAppResourceDescriptor =
        serde_json::from_str(json).map_err(|err| A2uiError::MalformedStream {
            reason: format!("Invalid MCP App resource JSON: {err}"),
        })?;

    validate_mcp_ui_uri(&desc.uri)?;
    let surface_id = ensure_non_empty(&desc.surface_id, "surface_id")?;
    let title = ensure_non_empty(&desc.title, "title")?;

    if desc.declared_tools.len() > MAX_MCP_DECLARED_PERMISSIONS {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_MCP_DECLARED_PERMISSIONS".into(),
            detail: format!(
                "declared_tools ({}) exceeds {MAX_MCP_DECLARED_PERMISSIONS}",
                desc.declared_tools.len()
            ),
        });
    }

    let permission_manifest = build_fail_closed_permissions(&desc.declared_tools)?;
    let messages = match desc.body {
        McpAppBody::OpenJsonUi { document } => {
            if document.surface_id.trim() != surface_id {
                return Err(A2uiError::MalformedStream {
                    reason: format!(
                        "MCP App embedded Open-JSON-UI surface_id '{}' does not match descriptor surface_id '{surface_id}'.",
                        document.surface_id
                    ),
                });
            }
            lower_open_json_ui_document(*document)?
        }
        McpAppBody::OpenUiLang { source, role } => {
            translate_openui_lang_with_role(&source, &surface_id, &title, desc.placement, role)?
        }
        McpAppBody::Markdown { markdown } => {
            ensure_bounded_input(&markdown, "MCP App Markdown")?;
            let components = vec![
                A2uiComponentNode {
                    id: "root".into(),
                    catalog_id: A2UI_BASIC_CATALOG_ID.into(),
                    component_type: "Card".into(),
                    props: BTreeMap::from([(
                        "title".into(),
                        A2uiBoundValue::Literal(Value::String(title.clone())),
                    )]),
                    children: vec!["body".into()],
                },
                A2uiComponentNode {
                    id: "body".into(),
                    catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
                    component_type: "MarkdownView".into(),
                    props: BTreeMap::from([(
                        "markdown".into(),
                        A2uiBoundValue::Literal(Value::String(markdown)),
                    )]),
                    children: Vec::new(),
                },
            ];
            vec![
                create_surface_message(&surface_id, &title, desc.placement, Some("mcp_app".into())),
                A2uiMessage::UpdateComponents {
                    surface_id,
                    root_id: "root".into(),
                    components,
                },
            ]
        }
    };

    Ok(McpAppLoweredBundle {
        uri: desc.uri,
        messages,
        permission_manifest,
    })
}

fn translate_openui_lang_with_role(
    source: &str,
    surface_id: &str,
    title: &str,
    placement: A2uiPlacement,
    role: Option<String>,
) -> Result<Vec<A2uiMessage>, A2uiError> {
    ensure_bounded_input(source, "OpenUI Lang")?;
    let surface_id = ensure_non_empty(surface_id, "surface_id")?;
    let title = ensure_non_empty(title, "title")?;

    let lines: Vec<&str> = source.lines().collect();
    if lines.len() > MAX_OPENUI_LINES {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_OPENUI_LINES".into(),
            detail: format!("line count {} exceeds {MAX_OPENUI_LINES}", lines.len()),
        });
    }

    let mut explicit_root: Option<String> = None;
    let mut first_component_id: Option<String> = None;
    let mut data_ops: Vec<A2uiDataPatchOp> = Vec::new();
    let mut components: Vec<A2uiComponentNode> = Vec::new();
    let mut seen_ids = BTreeSet::new();

    for (line_idx, raw_line) in lines.iter().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }

        if let Some(rest) = line.strip_prefix('@') {
            if let Some(root_raw) = rest.strip_prefix("root") {
                if !root_raw.starts_with(char::is_whitespace) {
                    return Err(A2uiError::MalformedStream {
                        reason: format!("OpenUI Lang line {line_no}: invalid directive '{line}'."),
                    });
                }
                if explicit_root.is_some() {
                    return Err(A2uiError::MalformedStream {
                        reason: format!("OpenUI Lang line {line_no}: duplicate @root directive."),
                    });
                }
                let root_ident = root_raw.trim();
                ensure_valid_identifier(root_ident, &format!("line {line_no} @root"))?;
                explicit_root = Some(root_ident.to_owned());
                continue;
            }
            if let Some(data_raw) = rest.strip_prefix("data") {
                if !data_raw.starts_with(char::is_whitespace) {
                    return Err(A2uiError::MalformedStream {
                        reason: format!("OpenUI Lang line {line_no}: invalid directive '{line}'."),
                    });
                }
                let op = parse_openui_data_directive(data_raw.trim(), line_no)?;
                data_ops.push(op);
                continue;
            }
            return Err(A2uiError::MalformedStream {
                reason: format!("OpenUI Lang line {line_no}: unknown directive '@{rest}'."),
            });
        }

        let node = parse_openui_component_line(line, line_no)?;
        if !seen_ids.insert(node.id.clone()) {
            return Err(A2uiError::InvalidGraph {
                reason: format!(
                    "OpenUI Lang line {line_no}: duplicate component id '{}'.",
                    node.id
                ),
            });
        }
        if components.len() >= MAX_A2UI_COMPONENTS_PER_SURFACE {
            return Err(A2uiError::LimitExceeded {
                limit_name: "MAX_A2UI_COMPONENTS_PER_SURFACE".into(),
                detail: format!("component count exceeds {MAX_A2UI_COMPONENTS_PER_SURFACE}"),
            });
        }
        if first_component_id.is_none() {
            first_component_id = Some(node.id.clone());
        }
        components.push(node);
    }

    let Some(default_root) = first_component_id else {
        return Err(A2uiError::MalformedStream {
            reason: "OpenUI Lang document contains no component declarations.".into(),
        });
    };
    let root_id = explicit_root.unwrap_or(default_root);
    validate_component_graph(&components, &root_id)?;

    let mut messages = vec![create_surface_message(&surface_id, &title, placement, role)];
    if !data_ops.is_empty() {
        ensure_data_ops_within_budget(&data_ops)?;
        messages.push(A2uiMessage::UpdateDataModel {
            surface_id: surface_id.clone(),
            ops: data_ops,
        });
    }
    messages.push(A2uiMessage::UpdateComponents {
        surface_id,
        root_id,
        components,
    });
    Ok(messages)
}

fn lower_open_json_ui_document(doc: OpenJsonUiDocument) -> Result<Vec<A2uiMessage>, A2uiError> {
    let surface_id = ensure_non_empty(&doc.surface_id, "surface_id")?;
    let title = ensure_non_empty(&doc.title, "title")?;

    let mut explicit_ids = BTreeSet::new();
    collect_open_json_explicit_ids(&doc.root, 0, &mut explicit_ids)?;

    let mut next_auto_id = 0usize;
    let mut components = Vec::new();
    let root_id = flatten_open_json_node(
        doc.root,
        0,
        &explicit_ids,
        &mut next_auto_id,
        &mut components,
    )?;

    let mut messages = vec![create_surface_message(
        &surface_id,
        &title,
        doc.placement,
        doc.role,
    )];

    if let Some(data_entries) = doc.data {
        let mut ops = Vec::with_capacity(data_entries.len());
        for (raw_key, value) in data_entries {
            let path = if raw_key.starts_with('/') || raw_key.is_empty() {
                parse_json_pointer(&raw_key)?;
                raw_key
            } else {
                let candidate = format!("/{raw_key}");
                parse_json_pointer(&candidate)?;
                candidate
            };
            ops.push(A2uiDataPatchOp::Set { path, value });
        }
        if !ops.is_empty() {
            ensure_data_ops_within_budget(&ops)?;
            messages.push(A2uiMessage::UpdateDataModel {
                surface_id: surface_id.clone(),
                ops,
            });
        }
    }

    messages.push(A2uiMessage::UpdateComponents {
        surface_id,
        root_id,
        components,
    });
    Ok(messages)
}

fn collect_open_json_explicit_ids(
    node: &OpenJsonUiNode,
    depth: usize,
    explicit_ids: &mut BTreeSet<String>,
) -> Result<(), A2uiError> {
    if depth > MAX_A2UI_TREE_DEPTH {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_TREE_DEPTH".into(),
            detail: format!("depth {depth} exceeds {MAX_A2UI_TREE_DEPTH}"),
        });
    }
    if let Some(raw_id) = &node.id {
        let id = ensure_non_empty(raw_id, "node.id")?;
        if !explicit_ids.insert(id.clone()) {
            return Err(A2uiError::InvalidGraph {
                reason: format!("Duplicate Open-JSON-UI node id '{id}'."),
            });
        }
    }
    for child in &node.children {
        collect_open_json_explicit_ids(child, depth + 1, explicit_ids)?;
    }
    Ok(())
}

fn flatten_open_json_node(
    node: OpenJsonUiNode,
    depth: usize,
    reserved_explicit_ids: &BTreeSet<String>,
    next_auto_id: &mut usize,
    out_components: &mut Vec<A2uiComponentNode>,
) -> Result<String, A2uiError> {
    if depth > MAX_A2UI_TREE_DEPTH {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_TREE_DEPTH".into(),
            detail: format!("depth {depth} exceeds {MAX_A2UI_TREE_DEPTH}"),
        });
    }
    if out_components.len() >= MAX_A2UI_COMPONENTS_PER_SURFACE {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_COMPONENTS_PER_SURFACE".into(),
            detail: format!("component count exceeds {MAX_A2UI_COMPONENTS_PER_SURFACE}"),
        });
    }

    let id = match node.id {
        Some(raw) => ensure_non_empty(&raw, "node.id")?,
        None => loop {
            let candidate = format!("n{}", *next_auto_id);
            *next_auto_id += 1;
            if !reserved_explicit_ids.contains(&candidate) {
                break candidate;
            }
        },
    };

    let (catalog_id, component_type) = map_open_json_ui_kind(&node.kind)?;
    let mut props = BTreeMap::new();
    if node.kind == "heading" {
        props
            .entry("variant".into())
            .or_insert_with(|| A2uiBoundValue::Literal(Value::String("title".into())));
    } else if node.kind == "caption" {
        props
            .entry("variant".into())
            .or_insert_with(|| A2uiBoundValue::Literal(Value::String("caption".into())));
    }
    for (k, v) in node.props {
        let key = ensure_non_empty(&k, "prop key")?;
        props.insert(key, convert_open_json_bound_value(v)?);
    }

    let index = out_components.len();
    out_components.push(A2uiComponentNode {
        id: id.clone(),
        catalog_id: catalog_id.to_owned(),
        component_type: component_type.to_owned(),
        props,
        children: Vec::new(),
    });

    let mut child_ids = Vec::with_capacity(node.children.len());
    for child in node.children {
        let child_id = flatten_open_json_node(
            child,
            depth + 1,
            reserved_explicit_ids,
            next_auto_id,
            out_components,
        )?;
        child_ids.push(child_id);
    }
    out_components[index].children = child_ids;
    Ok(id)
}

fn map_open_json_ui_kind(raw_kind: &str) -> Result<(&'static str, &'static str), A2uiError> {
    match raw_kind {
        "text" | "heading" | "caption" => Ok((A2UI_BASIC_CATALOG_ID, "Text")),
        "button" => Ok((A2UI_BASIC_CATALOG_ID, "Button")),
        "text_field" | "input" => Ok((A2UI_BASIC_CATALOG_ID, "TextField")),
        "slider" => Ok((A2UI_BASIC_CATALOG_ID, "Slider")),
        "checkbox" => Ok((A2UI_BASIC_CATALOG_ID, "CheckBox")),
        "card" => Ok((A2UI_BASIC_CATALOG_ID, "Card")),
        "row" | "hstack" => Ok((A2UI_BASIC_CATALOG_ID, "Row")),
        "column" | "vstack" => Ok((A2UI_BASIC_CATALOG_ID, "Column")),
        "list" => Ok((A2UI_BASIC_CATALOG_ID, "List")),
        "markdown" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "MarkdownView")),
        "code_diff" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "CodeDiffView")),
        "telemetry_card" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "TelemetryCard")),
        "tool_status" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "ToolStatusCard")),
        "form" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "StructuredForm")),
        other => Err(A2uiError::UnknownComponent {
            catalog_id: "open_json_ui".into(),
            component_type: other.to_owned(),
        }),
    }
}

fn map_openui_lang_kind(raw_kind: &str) -> Result<(&'static str, &'static str), A2uiError> {
    match raw_kind {
        "Text" => Ok((A2UI_BASIC_CATALOG_ID, "Text")),
        "Button" => Ok((A2UI_BASIC_CATALOG_ID, "Button")),
        "TextField" => Ok((A2UI_BASIC_CATALOG_ID, "TextField")),
        "Slider" => Ok((A2UI_BASIC_CATALOG_ID, "Slider")),
        "CheckBox" => Ok((A2UI_BASIC_CATALOG_ID, "CheckBox")),
        "Card" => Ok((A2UI_BASIC_CATALOG_ID, "Card")),
        "Row" => Ok((A2UI_BASIC_CATALOG_ID, "Row")),
        "Column" => Ok((A2UI_BASIC_CATALOG_ID, "Column")),
        "List" => Ok((A2UI_BASIC_CATALOG_ID, "List")),
        "MarkdownView" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "MarkdownView")),
        "CodeDiffView" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "CodeDiffView")),
        "TelemetryCard" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "TelemetryCard")),
        "ToolStatusCard" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "ToolStatusCard")),
        "StructuredForm" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "StructuredForm")),
        "SpectrumDisplay" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "SpectrumDisplay")),
        "PlaylistView" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "PlaylistView")),
        "ChatTranscript" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "ChatTranscript")),
        "FileTree" => Ok((A2UI_DOOFUSDOCK_CATALOG_ID, "FileTree")),
        other => Err(A2uiError::UnknownComponent {
            catalog_id: "openui_lang".into(),
            component_type: other.to_owned(),
        }),
    }
}

fn primary_text_prop(component_type: &str) -> Option<&'static str> {
    match component_type {
        "Text" => Some("text"),
        "Button" | "CheckBox" => Some("label"),
        "Card" | "StructuredForm" => Some("title"),
        "MarkdownView" => Some("markdown"),
        _ => None,
    }
}

fn convert_open_json_bound_value(value: Value) -> Result<A2uiBoundValue, A2uiError> {
    match value {
        Value::String(s) => {
            if let Some(ptr) = s.strip_prefix("@path:") {
                parse_json_pointer(ptr)?;
                return Ok(A2uiBoundValue::Path {
                    path: ptr.to_owned(),
                });
            }
            Ok(A2uiBoundValue::Literal(Value::String(s)))
        }
        Value::Object(map) => convert_bound_object_map(map),
        other => Ok(A2uiBoundValue::Literal(other)),
    }
}

fn convert_bound_object_map(map: Map<String, Value>) -> Result<A2uiBoundValue, A2uiError> {
    if let Some(path_val) = map.get("@path").or_else(|| map.get("$bind")) {
        if map.len() != 1 {
            return Err(A2uiError::MalformedStream {
                reason: "Path binding object cannot contain extra keys.".into(),
            });
        }
        let ptr = path_val
            .as_str()
            .ok_or_else(|| A2uiError::MalformedStream {
                reason: "Path binding value must be a JSON Pointer string.".into(),
            })?;
        parse_json_pointer(ptr)?;
        return Ok(A2uiBoundValue::Path {
            path: ptr.to_owned(),
        });
    }

    if let Some(call_val) = map.get("@call").or_else(|| map.get("$call")) {
        for key in map.keys() {
            if key != "@call" && key != "$call" && key != "args" {
                return Err(A2uiError::MalformedStream {
                    reason: format!("Unknown key '{key}' in call binding object."),
                });
            }
        }
        let fn_name = call_val
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| A2uiError::MalformedStream {
                reason: "Call binding target must be a non-empty function string.".into(),
            })?;
        let args = match map.get("args") {
            Some(Value::Object(raw_args)) => convert_bound_args_map(raw_args)?,
            Some(_) => {
                return Err(A2uiError::MalformedStream {
                    reason: "Call binding 'args' must be a JSON object.".into(),
                });
            }
            None => BTreeMap::new(),
        };
        return Ok(A2uiBoundValue::Call {
            function: fn_name.to_owned(),
            args,
        });
    }

    Ok(A2uiBoundValue::Literal(Value::Object(map)))
}

fn convert_bound_args_map(
    raw_args: &Map<String, Value>,
) -> Result<BTreeMap<String, A2uiBoundValue>, A2uiError> {
    let mut out = BTreeMap::new();
    for (k, v) in raw_args {
        out.insert(k.clone(), convert_open_json_bound_value(v.clone())?);
    }
    Ok(out)
}

fn parse_openui_data_directive(body: &str, line_no: usize) -> Result<A2uiDataPatchOp, A2uiError> {
    let Some((raw_ptr, raw_val)) = body.split_once('=') else {
        return Err(A2uiError::MalformedStream {
            reason: format!(
                "OpenUI Lang line {line_no}: @data directive must have form '@data /ptr = <json>'."
            ),
        });
    };
    let pointer = raw_ptr.trim();
    parse_json_pointer(pointer)?;
    let value: Value =
        serde_json::from_str(raw_val.trim()).map_err(|err| A2uiError::MalformedStream {
            reason: format!("OpenUI Lang line {line_no}: invalid @data JSON literal: {err}"),
        })?;
    Ok(A2uiDataPatchOp::Set {
        path: pointer.to_owned(),
        value,
    })
}

fn parse_openui_component_line(line: &str, line_no: usize) -> Result<A2uiComponentNode, A2uiError> {
    let Some((lhs, rhs)) = line.split_once('=') else {
        return Err(A2uiError::MalformedStream {
            reason: format!(
                "OpenUI Lang line {line_no}: expected '<id> = <Component>(...)' statement."
            ),
        });
    };
    let id = lhs.trim();
    ensure_valid_identifier(id, &format!("line {line_no} binding id"))?;

    let rhs = rhs.trim();
    let Some(open_paren) = rhs.find('(') else {
        return Err(A2uiError::MalformedStream {
            reason: format!("OpenUI Lang line {line_no}: expected '(...)' call on RHS."),
        });
    };
    if !rhs.ends_with(')') {
        return Err(A2uiError::MalformedStream {
            reason: format!("OpenUI Lang line {line_no}: missing closing ')' on RHS."),
        });
    }
    let raw_kind = rhs[..open_paren].trim();
    if raw_kind.is_empty() {
        return Err(A2uiError::MalformedStream {
            reason: format!("OpenUI Lang line {line_no}: missing component name."),
        });
    }
    let (catalog_id, component_type) = map_openui_lang_kind(raw_kind)?;
    let inner = rhs[open_paren + 1..rhs.len() - 1].trim();

    let args = split_top_level(inner, ',', line_no)?;
    let mut props = BTreeMap::new();
    let mut children = Vec::new();
    let mut consumed_positional_text = false;

    for arg in args {
        if let Some((raw_key, raw_val)) = split_top_level_once(&arg, '=') {
            let key = raw_key.trim();
            ensure_valid_identifier(key, &format!("line {line_no} property key"))?;
            let val = raw_val.trim();
            if key == "children" {
                let parsed_children = parse_openui_children_list(val, line_no)?;
                children.extend(parsed_children);
            } else {
                props.insert(key.to_owned(), parse_openui_bound_expr(val, line_no)?);
            }
        } else if arg.starts_with('[') && arg.ends_with(']') {
            let parsed_children = parse_openui_children_list(&arg, line_no)?;
            children.extend(parsed_children);
        } else if !consumed_positional_text {
            let Some(prop_name) = primary_text_prop(component_type) else {
                return Err(A2uiError::MalformedStream {
                    reason: format!(
                        "OpenUI Lang line {line_no}: component '{component_type}' does not accept positional text argument."
                    ),
                });
            };
            let expr = parse_openui_bound_expr(&arg, line_no)?;
            props.insert(prop_name.to_owned(), expr);
            consumed_positional_text = true;
        } else {
            return Err(A2uiError::MalformedStream {
                reason: format!(
                    "OpenUI Lang line {line_no}: unsupported positional argument '{arg}'."
                ),
            });
        }
    }

    Ok(A2uiComponentNode {
        id: id.to_owned(),
        catalog_id: catalog_id.to_owned(),
        component_type: component_type.to_owned(),
        props,
        children,
    })
}

fn parse_openui_children_list(raw: &str, line_no: usize) -> Result<Vec<String>, A2uiError> {
    let trimmed = raw.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Err(A2uiError::MalformedStream {
            reason: format!(
                "OpenUI Lang line {line_no}: children must be a bracketed list '[id1, id2]'."
            ),
        });
    }
    let inner = trimmed[1..trimmed.len() - 1].trim();
    let items = split_top_level(inner, ',', line_no)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let ident = if item.starts_with('"') && item.ends_with('"') {
            serde_json::from_str::<String>(&item).map_err(|err| A2uiError::MalformedStream {
                reason: format!("OpenUI Lang line {line_no}: invalid child string: {err}"),
            })?
        } else {
            item
        };
        ensure_valid_identifier(&ident, &format!("line {line_no} child reference"))?;
        out.push(ident);
    }
    Ok(out)
}

fn parse_openui_bound_expr(raw: &str, line_no: usize) -> Result<A2uiBoundValue, A2uiError> {
    if let Some(after) = raw.strip_prefix("@path") {
        let after = after.trim();
        if !after.starts_with('(') || !after.ends_with(')') {
            return Err(A2uiError::MalformedStream {
                reason: format!(
                    "OpenUI Lang line {line_no}: @path requires '(\"/pointer\")' arguments."
                ),
            });
        }
        let inner = after[1..after.len() - 1].trim();
        let pointer =
            serde_json::from_str::<String>(inner).map_err(|err| A2uiError::MalformedStream {
                reason: format!("OpenUI Lang line {line_no}: invalid @path string: {err}"),
            })?;
        parse_json_pointer(&pointer)?;
        return Ok(A2uiBoundValue::Path { path: pointer });
    }

    if let Some(after) = raw.strip_prefix("@call") {
        let after = after.trim();
        if !after.starts_with('(') || !after.ends_with(')') {
            return Err(A2uiError::MalformedStream {
                reason: format!(
                    "OpenUI Lang line {line_no}: @call requires '(\"fn\"[, {{args}}])'."
                ),
            });
        }
        let inner = after[1..after.len() - 1].trim();
        let call_args = split_top_level(inner, ',', line_no)?;
        if call_args.is_empty() || call_args.len() > 2 {
            return Err(A2uiError::MalformedStream {
                reason: format!("OpenUI Lang line {line_no}: @call accepts 1 or 2 arguments."),
            });
        }
        let fn_name = serde_json::from_str::<String>(&call_args[0]).map_err(|err| {
            A2uiError::MalformedStream {
                reason: format!("OpenUI Lang line {line_no}: invalid @call function name: {err}"),
            }
        })?;
        let fn_name = ensure_non_empty(&fn_name, "@call function")?;
        let args = if let Some(raw_obj) = call_args.get(1) {
            let val: Value =
                serde_json::from_str(raw_obj).map_err(|err| A2uiError::MalformedStream {
                    reason: format!("OpenUI Lang line {line_no}: invalid @call args JSON: {err}"),
                })?;
            let Value::Object(map) = val else {
                return Err(A2uiError::MalformedStream {
                    reason: format!(
                        "OpenUI Lang line {line_no}: @call second argument must be a JSON object."
                    ),
                });
            };
            convert_bound_args_map(&map)?
        } else {
            BTreeMap::new()
        };
        return Ok(A2uiBoundValue::Call {
            function: fn_name,
            args,
        });
    }

    let literal: Value = serde_json::from_str(raw).map_err(|err| A2uiError::MalformedStream {
        reason: format!("OpenUI Lang line {line_no}: invalid property expression '{raw}': {err}"),
    })?;
    convert_open_json_bound_value(literal)
}

fn split_top_level(input: &str, delim: char, line_no: usize) -> Result<Vec<String>, A2uiError> {
    if input.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut parts = Vec::new();
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut in_string = false;
    let mut escape = false;
    let mut start = 0usize;

    for (idx, ch) in input.char_indices() {
        if in_string {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '(' => paren_depth += 1,
            ')' => {
                paren_depth =
                    paren_depth
                        .checked_sub(1)
                        .ok_or_else(|| A2uiError::MalformedStream {
                            reason: format!("OpenUI Lang line {line_no}: unmatched ')'."),
                        })?;
            }
            '[' => bracket_depth += 1,
            ']' => {
                bracket_depth =
                    bracket_depth
                        .checked_sub(1)
                        .ok_or_else(|| A2uiError::MalformedStream {
                            reason: format!("OpenUI Lang line {line_no}: unmatched ']'."),
                        })?;
            }
            '{' => brace_depth += 1,
            '}' => {
                brace_depth =
                    brace_depth
                        .checked_sub(1)
                        .ok_or_else(|| A2uiError::MalformedStream {
                            reason: format!("OpenUI Lang line {line_no}: unmatched '}}'."),
                        })?;
            }
            c if c == delim && paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                let piece = input[start..idx].trim();
                if piece.is_empty() {
                    return Err(A2uiError::MalformedStream {
                        reason: format!("OpenUI Lang line {line_no}: empty argument item."),
                    });
                }
                parts.push(piece.to_owned());
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }

    if in_string || paren_depth != 0 || bracket_depth != 0 || brace_depth != 0 {
        return Err(A2uiError::MalformedStream {
            reason: format!(
                "OpenUI Lang line {line_no}: unterminated string or bracketed expression."
            ),
        });
    }
    let tail = input[start..].trim();
    if tail.is_empty() {
        return Err(A2uiError::MalformedStream {
            reason: format!("OpenUI Lang line {line_no}: trailing '{delim}' in arguments."),
        });
    }
    parts.push(tail.to_owned());
    Ok(parts)
}

fn split_top_level_once(input: &str, needle: char) -> Option<(&str, &str)> {
    let mut paren_depth = 0usize;
    let mut bracket_depth = 0usize;
    let mut brace_depth = 0usize;
    let mut in_string = false;
    let mut escape = false;

    for (idx, ch) in input.char_indices() {
        if in_string {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            '{' => brace_depth += 1,
            '}' => brace_depth = brace_depth.saturating_sub(1),
            c if c == needle && paren_depth == 0 && bracket_depth == 0 && brace_depth == 0 => {
                return Some((&input[..idx], &input[idx + ch.len_utf8()..]));
            }
            _ => {}
        }
    }
    None
}

fn validate_component_graph(
    components: &[A2uiComponentNode],
    root_id: &str,
) -> Result<(), A2uiError> {
    if components.len() > MAX_A2UI_COMPONENTS_PER_SURFACE {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_COMPONENTS_PER_SURFACE".into(),
            detail: format!(
                "component count {} exceeds {MAX_A2UI_COMPONENTS_PER_SURFACE}",
                components.len()
            ),
        });
    }
    let by_id: BTreeMap<&str, &A2uiComponentNode> =
        components.iter().map(|c| (c.id.as_str(), c)).collect();
    if !by_id.contains_key(root_id) {
        return Err(A2uiError::InvalidGraph {
            reason: format!("Root component '{root_id}' is not defined."),
        });
    }
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    visit_graph_node(root_id, 0, &by_id, &mut visiting, &mut visited)
}

fn visit_graph_node<'a>(
    node_id: &'a str,
    depth: usize,
    by_id: &BTreeMap<&'a str, &'a A2uiComponentNode>,
    visiting: &mut BTreeSet<&'a str>,
    visited: &mut BTreeSet<&'a str>,
) -> Result<(), A2uiError> {
    if depth > MAX_A2UI_TREE_DEPTH {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_TREE_DEPTH".into(),
            detail: format!("depth {depth} exceeds {MAX_A2UI_TREE_DEPTH}"),
        });
    }
    if visiting.contains(node_id) {
        return Err(A2uiError::InvalidGraph {
            reason: format!("Cycle detected at component '{node_id}'."),
        });
    }
    if visited.contains(node_id) {
        return Ok(());
    }
    let node = by_id.get(node_id).ok_or_else(|| A2uiError::InvalidGraph {
        reason: format!("Missing child component '{node_id}'."),
    })?;
    visiting.insert(node_id);
    for child in &node.children {
        visit_graph_node(child.as_str(), depth + 1, by_id, visiting, visited)?;
    }
    visiting.remove(node_id);
    visited.insert(node_id);
    Ok(())
}

fn validate_mcp_ui_uri(uri: &str) -> Result<(), A2uiError> {
    if uri.is_empty() || uri.chars().any(char::is_whitespace) {
        return Err(A2uiError::MalformedStream {
            reason: "MCP App URI cannot be empty or contain whitespace.".into(),
        });
    }
    if uri.contains("..") || uri.contains('\\') {
        return Err(A2uiError::MalformedStream {
            reason: format!("MCP App URI '{uri}' contains forbidden traversal segments."),
        });
    }
    let Some(after_scheme) = uri.strip_prefix("ui://") else {
        return Err(A2uiError::MalformedStream {
            reason: format!("MCP App URI '{uri}' must use the 'ui://' scheme."),
        });
    };
    let Some((host, path)) = after_scheme.split_once('/') else {
        return Err(A2uiError::MalformedStream {
            reason: format!("MCP App URI '{uri}' must specify both host and resource path."),
        });
    };
    if host.is_empty() || path.is_empty() || path.split('/').any(str::is_empty) {
        return Err(A2uiError::MalformedStream {
            reason: format!("MCP App URI '{uri}' has an empty host or malformed path segment."),
        });
    }
    Ok(())
}

fn build_fail_closed_permissions(
    declared_tools: &[McpAppDeclaredTool],
) -> Result<Vec<PermissionManifestEntry>, A2uiError> {
    let mut entries = Vec::with_capacity(declared_tools.len());
    for tool in declared_tools {
        ensure_non_empty(&tool.tool_name, "declared_tools[].tool_name")?;
        let permission_id =
            ensure_non_empty(&tool.permission_id, "declared_tools[].permission_id")?;
        let justification =
            ensure_non_empty(&tool.justification, "declared_tools[].justification")?;
        let policy = match tool.sensitivity {
            SensitivityClass::Destructive
            | SensitivityClass::HardwareCapture
            | SensitivityClass::Network => PermissionPolicy::Denied,
            SensitivityClass::Benign
            | SensitivityClass::LocalRead
            | SensitivityClass::LocalWrite => PermissionPolicy::PromptRequired,
        };
        entries.push(PermissionManifestEntry {
            permission_id,
            sensitivity: tool.sensitivity,
            policy,
            justification,
        });
    }
    Ok(entries)
}

fn create_surface_message(
    surface_id: &str,
    title: &str,
    placement: A2uiPlacement,
    role: Option<String>,
) -> A2uiMessage {
    A2uiMessage::CreateSurface {
        version: A2UI_PROTOCOL_VERSION.to_owned(),
        surface_id: surface_id.to_owned(),
        title: title.to_owned(),
        catalog_ids: vec![
            A2UI_BASIC_CATALOG_ID.to_owned(),
            A2UI_DOOFUSDOCK_CATALOG_ID.to_owned(),
        ],
        placement,
        role,
    }
}

fn ensure_bounded_input(raw: &str, format_name: &str) -> Result<(), A2uiError> {
    if raw.len() > MAX_ADAPTER_INPUT_BYTES {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_ADAPTER_INPUT_BYTES".into(),
            detail: format!(
                "{format_name} payload ({} bytes) exceeds {MAX_ADAPTER_INPUT_BYTES}",
                raw.len()
            ),
        });
    }
    if raw.trim().is_empty() {
        return Err(A2uiError::MalformedStream {
            reason: format!("{format_name} input cannot be empty."),
        });
    }
    Ok(())
}

fn ensure_non_empty(value: &str, field: &str) -> Result<String, A2uiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(A2uiError::MalformedStream {
            reason: format!("Field '{field}' cannot be empty."),
        });
    }
    Ok(trimmed.to_owned())
}

fn ensure_valid_identifier(ident: &str, context: &str) -> Result<(), A2uiError> {
    let valid = !ident.is_empty()
        && ident
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    if !valid {
        return Err(A2uiError::MalformedStream {
            reason: format!("Invalid identifier '{ident}' in {context}."),
        });
    }
    Ok(())
}

fn ensure_data_ops_within_budget(ops: &[A2uiDataPatchOp]) -> Result<(), A2uiError> {
    let bytes = serde_json::to_vec(ops).map_err(|err| A2uiError::MalformedStream {
        reason: format!("Failed measuring data patch size: {err}"),
    })?;
    if bytes.len() > MAX_A2UI_DATA_BYTES {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_DATA_BYTES".into(),
            detail: format!(
                "data model patch ({} bytes) exceeds {MAX_A2UI_DATA_BYTES}",
                bytes.len()
            ),
        });
    }
    Ok(())
}
