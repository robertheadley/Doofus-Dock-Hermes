//! Strict bounded A2UI v1.0 JSONL message schema and validation constants.

use crate::{DockError, ErrorCode};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;

pub const MAX_A2UI_LINE_BYTES: usize = 64 * 1024;
pub const MAX_A2UI_STREAM_MESSAGES: usize = 1024;
pub const MAX_A2UI_SURFACES: usize = 64;
pub const MAX_A2UI_COMPONENTS_PER_SURFACE: usize = 512;
pub const MAX_A2UI_TREE_DEPTH: usize = 32;
pub const MAX_A2UI_DATA_BYTES: usize = 256 * 1024;

/// Typed error returned by A2UI protocol parsing, pointer resolution, and surface execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum A2uiError {
    MalformedStream {
        reason: String,
    },
    LimitExceeded {
        limit_name: String,
        detail: String,
    },
    UnknownSurface {
        surface_id: String,
    },
    DuplicateSurface {
        surface_id: String,
    },
    UnknownCatalog {
        catalog_id: String,
    },
    UnknownComponent {
        catalog_id: String,
        component_type: String,
    },
    UnknownFunction {
        function_id: String,
    },
    InvalidGraph {
        reason: String,
    },
    InvalidPointer {
        pointer: String,
        reason: String,
    },
    PermissionDenied {
        permission_id: String,
        reason: String,
    },
    RuntimeSync {
        reason: String,
    },
    DockingOperation {
        reason: String,
    },
}

impl fmt::Display for A2uiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedStream { reason } => write!(f, "Malformed A2UI stream: {reason}"),
            Self::LimitExceeded { limit_name, detail } => {
                write!(f, "A2UI limit '{limit_name}' exceeded: {detail}")
            }
            Self::UnknownSurface { surface_id } => write!(f, "Unknown A2UI surface '{surface_id}'"),
            Self::DuplicateSurface { surface_id } => {
                write!(f, "Duplicate A2UI surface '{surface_id}'")
            }
            Self::UnknownCatalog { catalog_id } => write!(f, "Unknown A2UI catalog '{catalog_id}'"),
            Self::UnknownComponent {
                catalog_id,
                component_type,
            } => write!(
                f,
                "Unknown A2UI component '{catalog_id}:{component_type}' (fail-closed)"
            ),
            Self::UnknownFunction { function_id } => {
                write!(f, "Unknown A2UI function '{function_id}' (fail-closed)")
            }
            Self::InvalidGraph { reason } => write!(f, "Invalid A2UI component graph: {reason}"),
            Self::InvalidPointer { pointer, reason } => {
                write!(f, "Invalid RFC 6901 JSON Pointer '{pointer}': {reason}")
            }
            Self::PermissionDenied {
                permission_id,
                reason,
            } => write!(f, "Permission denied for '{permission_id}': {reason}"),
            Self::RuntimeSync { reason } => write!(f, "Runtime state sync failed: {reason}"),
            Self::DockingOperation { reason } => write!(f, "Docking operation error: {reason}"),
        }
    }
}

impl std::error::Error for A2uiError {}

impl From<A2uiError> for DockError {
    fn from(err: A2uiError) -> Self {
        let code = match &err {
            A2uiError::MalformedStream { .. } | A2uiError::InvalidPointer { .. } => {
                ErrorCode::SchemaError
            }
            A2uiError::LimitExceeded { .. } => ErrorCode::ResourceLimit,
            A2uiError::UnknownSurface { .. } => ErrorCode::NotFound,
            A2uiError::DuplicateSurface { .. } => ErrorCode::DuplicateId,
            A2uiError::UnknownCatalog { .. }
            | A2uiError::UnknownComponent { .. }
            | A2uiError::UnknownFunction { .. }
            | A2uiError::PermissionDenied { .. } => ErrorCode::UnsupportedOperation,
            A2uiError::InvalidGraph { .. } | A2uiError::DockingOperation { .. } => {
                ErrorCode::InvalidLayout
            }
            A2uiError::RuntimeSync { .. } => ErrorCode::ConstraintViolation,
        };
        DockError::new(code, err.to_string(), "a2ui")
    }
}

/// A2UI v1.0 property value: literal JSON, `@path` RFC 6901 pointer, or `@call` action binding.
#[derive(Clone, Debug, PartialEq)]
pub enum A2uiBoundValue {
    Literal(Value),
    Path {
        path: String,
    },
    Call {
        function: String,
        args: BTreeMap<String, A2uiBoundValue>,
    },
}

impl Serialize for A2uiBoundValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Literal(value) => value.serialize(serializer),
            Self::Path { path } => {
                let mut map = Map::new();
                map.insert("@path".into(), Value::String(path.clone()));
                Value::Object(map).serialize(serializer)
            }
            Self::Call { function, args } => {
                let mut map = Map::new();
                map.insert("@call".into(), Value::String(function.clone()));
                if !args.is_empty() {
                    let args_val = serde_json::to_value(args).map_err(serde::ser::Error::custom)?;
                    map.insert("args".into(), args_val);
                }
                Value::Object(map).serialize(serializer)
            }
        }
    }
}

impl<'de> Deserialize<'de> for A2uiBoundValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        if let Value::Object(ref obj) = value {
            if let Some(path_val) = obj.get("@path") {
                if obj.len() != 1 {
                    return Err(serde::de::Error::custom(
                        "@path binding object cannot contain extra keys",
                    ));
                }
                let path = path_val
                    .as_str()
                    .ok_or_else(|| serde::de::Error::custom("@path binding must be a string"))?;
                return Ok(Self::Path {
                    path: path.to_owned(),
                });
            }
            if let Some(call_val) = obj.get("@call") {
                let function = call_val
                    .as_str()
                    .ok_or_else(|| serde::de::Error::custom("@call binding must be a string"))?;
                for key in obj.keys() {
                    if key != "@call" && key != "args" {
                        return Err(serde::de::Error::custom(format!(
                            "Unknown key '{key}' in @call binding"
                        )));
                    }
                }
                let args = match obj.get("args") {
                    Some(raw_args) => serde_json::from_value(raw_args.clone())
                        .map_err(serde::de::Error::custom)?,
                    None => BTreeMap::new(),
                };
                return Ok(Self::Call {
                    function: function.to_owned(),
                    args,
                });
            }
        }
        Ok(Self::Literal(value))
    }
}

/// Hosting presentation mode of an A2UI surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum A2uiSurfaceMode {
    Inline,
    Docked,
    Floating,
    Scratchpad,
}

/// Canonical placement requested when an A2UI surface is created or rehosted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum A2uiPlacement {
    Inline {
        conversation_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        turn_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_height_px: Option<f64>,
    },
    Docked {
        #[serde(default)]
        target_node: Option<String>,
    },
    Floating {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        #[serde(default)]
        monitor: Option<String>,
    },
    Scratchpad {
        name: String,
        #[serde(default)]
        x: Option<f64>,
        #[serde(default)]
        y: Option<f64>,
        width: f64,
        height: f64,
        #[serde(default)]
        auto_hide_on_deactivate: bool,
        #[serde(default)]
        pinned_across_workspaces: bool,
    },
}

impl A2uiPlacement {
    pub fn mode(&self) -> A2uiSurfaceMode {
        match self {
            Self::Inline { .. } => A2uiSurfaceMode::Inline,
            Self::Docked { .. } => A2uiSurfaceMode::Docked,
            Self::Floating { .. } => A2uiSurfaceMode::Floating,
            Self::Scratchpad { .. } => A2uiSurfaceMode::Scratchpad,
        }
    }
}

fn default_basic_catalog() -> String {
    doofus_ucm::A2UI_BASIC_CATALOG_ID.to_owned()
}

/// One node in an A2UI surface component adjacency list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct A2uiComponentNode {
    pub id: String,
    #[serde(default = "default_basic_catalog")]
    pub catalog_id: String,
    pub component_type: String,
    #[serde(default)]
    pub props: BTreeMap<String, A2uiBoundValue>,
    #[serde(default)]
    pub children: Vec<String>,
}

/// Atomic RFC 6901 JSON Pointer data-model mutation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum A2uiDataPatchOp {
    Set { path: String, value: Value },
    Remove { path: String },
}

/// Bounded A2UI v1.0 JSONL envelope message.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum A2uiMessage {
    CreateSurface {
        version: String,
        surface_id: String,
        title: String,
        catalog_ids: Vec<String>,
        placement: A2uiPlacement,
        #[serde(default)]
        role: Option<String>,
    },
    UpdateComponents {
        surface_id: String,
        root_id: String,
        components: Vec<A2uiComponentNode>,
    },
    UpdateDataModel {
        surface_id: String,
        ops: Vec<A2uiDataPatchOp>,
    },
    DeleteSurface {
        surface_id: String,
    },
    CallRendererFunction {
        surface_id: String,
        call_id: String,
        function: String,
        #[serde(default)]
        args: BTreeMap<String, A2uiBoundValue>,
        #[serde(default)]
        required_permission: Option<String>,
    },
    CallAgentFunction {
        surface_id: String,
        call_id: String,
        function: String,
        #[serde(default)]
        args: BTreeMap<String, A2uiBoundValue>,
    },
}

/// Parse one JSONL line into an optional `A2uiMessage`, enforcing byte size limits.
pub fn parse_a2ui_jsonl_line(line: &str) -> Result<Option<A2uiMessage>, A2uiError> {
    if line.len() > MAX_A2UI_LINE_BYTES {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_LINE_BYTES".into(),
            detail: format!("{} bytes > {MAX_A2UI_LINE_BYTES}", line.len()),
        });
    }
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    serde_json::from_str::<A2uiMessage>(trimmed)
        .map(Some)
        .map_err(|err| A2uiError::MalformedStream {
            reason: err.to_string(),
        })
}

/// Parse a complete bounded JSONL stream of A2UI v1.0 messages.
pub fn parse_a2ui_jsonl_stream(stream: &str) -> Result<Vec<A2uiMessage>, A2uiError> {
    let mut messages = Vec::new();
    for (idx, raw_line) in stream.lines().enumerate() {
        let Some(msg) = parse_a2ui_jsonl_line(raw_line).map_err(|err| match err {
            A2uiError::MalformedStream { reason } => A2uiError::MalformedStream {
                reason: format!("line {}: {reason}", idx + 1),
            },
            other => other,
        })?
        else {
            continue;
        };
        if messages.len() >= MAX_A2UI_STREAM_MESSAGES {
            return Err(A2uiError::LimitExceeded {
                limit_name: "MAX_A2UI_STREAM_MESSAGES".into(),
                detail: format!("exceeded {MAX_A2UI_STREAM_MESSAGES} messages"),
            });
        }
        messages.push(msg);
    }
    Ok(messages)
}
