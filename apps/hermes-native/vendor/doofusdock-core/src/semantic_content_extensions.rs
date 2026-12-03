//! Read-only declarations and validation for namespaced semantic content extensions.
//!
//! This registry is data-only. It deliberately does not share executable hooks with the
//! runtime `ExtensionRegistry`: semantic payloads remain inert until a separately reviewed
//! renderer adapter chooses to consume a declaration.

use crate::{SemanticBlock, SemanticContentDocument, SemanticContentError, SemanticInlineKind};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Maximum number of data-only semantic extension declarations in one registry.
pub const MAX_SEMANTIC_EXTENSION_DECLARATIONS: usize = 256;
/// Maximum serialized declaration size accepted by the semantic extension registry.
pub const MAX_SEMANTIC_EXTENSION_DECLARATION_BYTES: usize = 65_536;
const MAX_EXTENSION_ID_PART_BYTES: usize = 128;
pub const MAX_SEMANTIC_EXTENSION_SCHEMA_DEPTH: usize = 16;
pub const MAX_SEMANTIC_EXTENSION_SCHEMA_NODES: usize = 256;
pub const MAX_SEMANTIC_EXTENSION_SCHEMA_PROPERTIES: usize = 64;
pub const MAX_SEMANTIC_EXTENSION_SCHEMA_ARRAY_ITEMS: usize = 4_096;

/// Where a semantic extension may appear in a validated document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticExtensionLocation {
    Block,
    Inline,
}

/// Data-only top-level JSON type contract for an extension payload.
///
/// Nested fields remain opaque and bounded by `MAX_SEMANTIC_EXTENSION_BYTES` in the semantic
/// document validator. This intentionally avoids a second executable schema engine in core.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticExtensionPayloadKind {
    Any,
    Null,
    Boolean,
    Number,
    String,
    Array,
    Object,
}

impl SemanticExtensionPayloadKind {
    fn accepts(self, value: &Value) -> bool {
        match self {
            Self::Any => true,
            Self::Null => value.is_null(),
            Self::Boolean => value.is_boolean(),
            Self::Number => value.is_number(),
            Self::String => value.is_string(),
            Self::Array => value.is_array(),
            Self::Object => value.is_object(),
        }
    }
}

/// Fallback requested when a renderer cannot consume a declared semantic extension.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticExtensionFallbackPolicy {
    /// Keep the payload opaque and show a host-owned placeholder.
    #[default]
    PreserveOpaquePayload,
    /// Reject the content when no compatible renderer is available.
    Reject,
}

/// Serializable, callback-free declaration for one semantic extension.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticExtensionDeclaration {
    pub namespace: String,
    pub name: String,
    /// Positive semantic extension schema version.
    pub version: u32,
    pub locations: Vec<SemanticExtensionLocation>,
    pub payload_kind: SemanticExtensionPayloadKind,
    pub fallback: SemanticExtensionFallbackPolicy,
}

/// Bounded recursive payload shape. This is a deliberately small data-only
/// schema vocabulary; it does not evaluate expressions, coerce values, or
/// provide arbitrary JSON Schema features.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
pub enum SemanticExtensionPayloadSchema {
    Any,
    Null,
    Boolean,
    Number,
    String,
    Array {
        items: Box<SemanticExtensionPayloadSchema>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_items: Option<usize>,
    },
    Object {
        #[serde(default)]
        properties: BTreeMap<String, SemanticExtensionPayloadSchema>,
        #[serde(default)]
        required: Vec<String>,
        #[serde(default)]
        additional_properties: bool,
    },
}

impl SemanticExtensionPayloadSchema {
    fn payload_kind(&self) -> SemanticExtensionPayloadKind {
        match self {
            Self::Any => SemanticExtensionPayloadKind::Any,
            Self::Null => SemanticExtensionPayloadKind::Null,
            Self::Boolean => SemanticExtensionPayloadKind::Boolean,
            Self::Number => SemanticExtensionPayloadKind::Number,
            Self::String => SemanticExtensionPayloadKind::String,
            Self::Array { .. } => SemanticExtensionPayloadKind::Array,
            Self::Object { .. } => SemanticExtensionPayloadKind::Object,
        }
    }

    fn validate_schema(
        &self,
        depth: usize,
        node_count: &mut usize,
    ) -> Result<(), SemanticContentError> {
        if depth > MAX_SEMANTIC_EXTENSION_SCHEMA_DEPTH {
            return Err(extension_error(
                "extension payload schema exceeds the depth limit",
            ));
        }
        *node_count = node_count
            .checked_add(1)
            .ok_or_else(|| extension_error("extension payload schema node count overflow"))?;
        if *node_count > MAX_SEMANTIC_EXTENSION_SCHEMA_NODES {
            return Err(extension_error(
                "extension payload schema exceeds the node limit",
            ));
        }

        match self {
            Self::Array { items, max_items } => {
                if max_items.is_some_and(|limit| limit > MAX_SEMANTIC_EXTENSION_SCHEMA_ARRAY_ITEMS)
                {
                    return Err(extension_error(
                        "extension array schema exceeds the item limit",
                    ));
                }
                items.validate_schema(depth + 1, node_count)?;
            }
            Self::Object {
                properties,
                required,
                ..
            } => {
                if properties.len() > MAX_SEMANTIC_EXTENSION_SCHEMA_PROPERTIES {
                    return Err(extension_error(
                        "extension object schema exceeds the property limit",
                    ));
                }
                for name in properties.keys() {
                    validate_schema_property_name(name)?;
                }
                let mut seen_required = std::collections::HashSet::new();
                for name in required {
                    validate_schema_property_name(name)?;
                    if !seen_required.insert(name) {
                        return Err(extension_error(
                            "extension required fields contain duplicates",
                        ));
                    }
                    if !properties.contains_key(name) {
                        return Err(extension_error(format!(
                            "required extension field {name:?} has no property schema"
                        )));
                    }
                }
                for schema in properties.values() {
                    schema.validate_schema(depth + 1, node_count)?;
                }
            }
            Self::Any | Self::Null | Self::Boolean | Self::Number | Self::String => {}
        }
        Ok(())
    }

    fn validate_value(&self, value: &Value, path: &str) -> Result<(), SemanticContentError> {
        if !self.payload_kind().accepts(value) {
            return Err(extension_error(format!(
                "extension payload at {path} does not match {:?}",
                self.payload_kind()
            )));
        }
        match (self, value) {
            (Self::Array { items, max_items }, Value::Array(values)) => {
                if max_items.is_some_and(|limit| values.len() > limit) {
                    return Err(extension_error(format!(
                        "extension array at {path} exceeds its configured item limit"
                    )));
                }
                for (index, item) in values.iter().enumerate() {
                    items.validate_value(item, &format!("{path}[{index}]"))?;
                }
            }
            (
                Self::Object {
                    properties,
                    required,
                    additional_properties,
                },
                Value::Object(values),
            ) => {
                for name in required {
                    if !values.contains_key(name) {
                        return Err(extension_error(format!(
                            "extension payload at {path} is missing required field {name:?}"
                        )));
                    }
                }
                if !additional_properties
                    && values.keys().any(|name| !properties.contains_key(name))
                {
                    return Err(extension_error(format!(
                        "extension payload at {path} contains an undeclared field"
                    )));
                }
                for (name, schema) in properties {
                    if let Some(value) = values.get(name) {
                        schema.validate_value(value, &format!("{path}.{name}"))?;
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Serializable data-only extension contract, combining the legacy declaration
/// with an optional recursively validated payload schema.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticExtensionDefinition {
    pub declaration: SemanticExtensionDeclaration,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_schema: Option<SemanticExtensionPayloadSchema>,
}

impl SemanticExtensionDefinition {
    pub fn new(declaration: SemanticExtensionDeclaration) -> Self {
        Self {
            declaration,
            payload_schema: None,
        }
    }

    fn validate(&self) -> Result<(), SemanticContentError> {
        self.declaration.validate()?;
        if let Some(schema) = &self.payload_schema {
            let mut node_count = 0;
            schema.validate_schema(0, &mut node_count)?;
            let schema_kind = schema.payload_kind();
            if schema_kind != SemanticExtensionPayloadKind::Any
                && self.declaration.payload_kind != SemanticExtensionPayloadKind::Any
                && self.declaration.payload_kind != schema_kind
            {
                return Err(extension_error(
                    "extension payload schema root kind conflicts with its declaration",
                ));
            }
        }
        let encoded = serde_json::to_vec(self).map_err(|error| {
            extension_error(format!(
                "extension definition serialization failed: {error}"
            ))
        })?;
        if encoded.len() > MAX_SEMANTIC_EXTENSION_DECLARATION_BYTES {
            return Err(extension_error(
                "extension definition exceeds the configured limit",
            ));
        }
        Ok(())
    }
}

impl SemanticExtensionDeclaration {
    /// Stable identity used for deterministic lookup and snapshots.
    pub fn id(&self) -> String {
        format!("{}:{}", self.namespace, self.name)
    }

    fn validate(&self) -> Result<(), SemanticContentError> {
        validate_id_part(&self.namespace, "namespace")?;
        validate_id_part(&self.name, "name")?;
        if self.version == 0 {
            return Err(extension_error("extension version must be positive"));
        }
        if self.locations.is_empty() {
            return Err(extension_error(
                "extension must declare at least one location",
            ));
        }
        if self.locations.len() > 2 {
            return Err(extension_error(
                "extension declares more locations than the supported variants",
            ));
        }
        let mut locations = self.locations.clone();
        locations.sort_unstable();
        locations.dedup();
        if locations.len() != self.locations.len() {
            return Err(extension_error(
                "extension locations must not contain duplicates",
            ));
        }
        let encoded = serde_json::to_vec(self).map_err(|error| {
            extension_error(format!("declaration serialization failed: {error}"))
        })?;
        if encoded.len() > MAX_SEMANTIC_EXTENSION_DECLARATION_BYTES {
            return Err(extension_error(
                "extension declaration exceeds the configured limit",
            ));
        }
        Ok(())
    }
}

/// Policy for namespaced extensions that have no registered declaration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnknownSemanticExtensionPolicy {
    /// Preserve an unknown extension as inert opaque data (the compatibility default).
    #[default]
    PreserveOpaquePayload,
    /// Reject documents that contain an extension with no declaration.
    Reject,
}

/// Deterministic, read-only registry for semantic extension declarations.
#[derive(Clone, Debug, Default)]
pub struct SemanticExtensionRegistry {
    definitions: BTreeMap<String, SemanticExtensionDefinition>,
    unknown_policy: UnknownSemanticExtensionPolicy,
    frozen: bool,
}

impl SemanticExtensionRegistry {
    pub fn new(unknown_policy: UnknownSemanticExtensionPolicy) -> Self {
        Self {
            definitions: BTreeMap::new(),
            unknown_policy,
            frozen: false,
        }
    }

    /// Register a data-only declaration. Duplicate IDs and writes after freeze fail closed.
    pub fn register(
        &mut self,
        declaration: SemanticExtensionDeclaration,
    ) -> Result<(), SemanticContentError> {
        self.register_definition(SemanticExtensionDefinition::new(declaration))
    }

    /// Register a declaration with an optional bounded nested payload schema.
    pub fn register_definition(
        &mut self,
        definition: SemanticExtensionDefinition,
    ) -> Result<(), SemanticContentError> {
        if self.frozen {
            return Err(extension_error("semantic extension registry is frozen"));
        }
        definition.validate()?;
        let id = definition.declaration.id();
        if self.definitions.contains_key(&id) {
            return Err(extension_error(format!(
                "duplicate semantic extension declaration: {id}"
            )));
        }
        if self.definitions.len() >= MAX_SEMANTIC_EXTENSION_DECLARATIONS {
            return Err(extension_error(
                "semantic extension registry exceeds the configured limit",
            ));
        }
        self.definitions.insert(id, definition);
        Ok(())
    }

    /// Prevent further registrations. Repeated calls are idempotent.
    pub fn freeze(&mut self) {
        self.frozen = true;
    }

    pub fn is_frozen(&self) -> bool {
        self.frozen
    }

    pub fn get(&self, namespace: &str, name: &str) -> Option<&SemanticExtensionDeclaration> {
        self.definitions
            .get(&format!("{namespace}:{name}"))
            .map(|definition| &definition.declaration)
    }

    pub fn get_definition(
        &self,
        namespace: &str,
        name: &str,
    ) -> Option<&SemanticExtensionDefinition> {
        self.definitions.get(&format!("{namespace}:{name}"))
    }

    /// Return declarations in stable namespace/name order.
    pub fn snapshot(&self) -> Vec<SemanticExtensionDeclaration> {
        self.definitions
            .values()
            .map(|definition| definition.declaration.clone())
            .collect()
    }

    /// Return complete declarations and nested schemas in stable ID order.
    pub fn snapshot_definitions(&self) -> Vec<SemanticExtensionDefinition> {
        self.definitions.values().cloned().collect()
    }

    /// Validate a document using its base safety limits plus registered extension contracts.
    pub fn validate_document(
        &self,
        document: &SemanticContentDocument,
    ) -> Result<(), SemanticContentError> {
        document.validate()?;
        for block in &document.blocks {
            self.validate_block(block)?;
        }
        Ok(())
    }

    fn validate_block(&self, block: &SemanticBlock) -> Result<(), SemanticContentError> {
        match block {
            SemanticBlock::Paragraph { content, .. } | SemanticBlock::Heading { content, .. } => {
                for inline in content {
                    self.validate_inline(&inline.content)?;
                }
            }
            SemanticBlock::List { items, .. } => {
                for item in items {
                    for inline in &item.content {
                        self.validate_inline(&inline.content)?;
                    }
                }
            }
            SemanticBlock::TaskList { items, .. } => {
                for item in items {
                    for inline in &item.content {
                        self.validate_inline(&inline.content)?;
                    }
                }
            }
            SemanticBlock::StructuredList { items, .. } => {
                for item in items {
                    for child in &item.blocks {
                        self.validate_block(child)?;
                    }
                }
            }
            SemanticBlock::Table { header, rows, .. } => {
                for row in std::iter::once(header).chain(rows) {
                    for cell in &row.cells {
                        for inline in &cell.content {
                            self.validate_inline(&inline.content)?;
                        }
                    }
                }
            }
            SemanticBlock::Extension {
                namespace,
                name,
                payload,
                ..
            } => {
                self.validate_extension(
                    namespace,
                    name,
                    payload,
                    SemanticExtensionLocation::Block,
                )?;
            }
            SemanticBlock::BlockQuote { blocks, .. } => {
                for child in blocks {
                    self.validate_block(child)?;
                }
            }
            SemanticBlock::Code { .. } | SemanticBlock::ThematicBreak { .. } => {}
        }
        Ok(())
    }

    fn validate_inline(&self, inline: &SemanticInlineKind) -> Result<(), SemanticContentError> {
        match inline {
            SemanticInlineKind::Link { content, .. }
            | SemanticInlineKind::Emphasis { content }
            | SemanticInlineKind::Strong { content }
            | SemanticInlineKind::Strikethrough { content } => {
                for child in content {
                    self.validate_inline(&child.content)?;
                }
            }
            SemanticInlineKind::Extension {
                namespace,
                name,
                payload,
            } => {
                self.validate_extension(
                    namespace,
                    name,
                    payload,
                    SemanticExtensionLocation::Inline,
                )?;
            }
            SemanticInlineKind::Text { .. }
            | SemanticInlineKind::Code { .. }
            | SemanticInlineKind::Image { .. }
            | SemanticInlineKind::LineBreak { .. } => {}
        }
        Ok(())
    }

    fn validate_extension(
        &self,
        namespace: &str,
        name: &str,
        payload: &Value,
        location: SemanticExtensionLocation,
    ) -> Result<(), SemanticContentError> {
        let Some(definition) = self.get_definition(namespace, name) else {
            return match self.unknown_policy {
                UnknownSemanticExtensionPolicy::PreserveOpaquePayload => Ok(()),
                UnknownSemanticExtensionPolicy::Reject => Err(extension_error(format!(
                    "unregistered semantic extension: {namespace}:{name}"
                ))),
            };
        };
        let declaration = &definition.declaration;
        if !declaration.locations.contains(&location) {
            return Err(extension_error(format!(
                "semantic extension {} is not allowed in {location:?} content",
                declaration.id()
            )));
        }
        if !declaration.payload_kind.accepts(payload) {
            return Err(extension_error(format!(
                "semantic extension {} payload does not match {:?}",
                declaration.id(),
                declaration.payload_kind
            )));
        }
        if let Some(schema) = &definition.payload_schema {
            schema.validate_value(payload, "$")?;
        }
        Ok(())
    }
}

fn validate_schema_property_name(name: &str) -> Result<(), SemanticContentError> {
    if name.is_empty()
        || name.len() > MAX_EXTENSION_ID_PART_BYTES
        || name.chars().any(char::is_control)
    {
        return Err(extension_error(
            "extension schema property name is empty or exceeds its bound",
        ));
    }
    Ok(())
}

fn validate_id_part(value: &str, field: &str) -> Result<(), SemanticContentError> {
    if value.is_empty()
        || value.len() > MAX_EXTENSION_ID_PART_BYTES
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return Err(extension_error(format!(
            "extension {field} must be 1..={MAX_EXTENSION_ID_PART_BYTES} ASCII identifier bytes"
        )));
    }
    Ok(())
}

fn extension_error(message: impl Into<String>) -> SemanticContentError {
    SemanticContentError(message.into())
}
