//! Canonical toolkit-neutral widget contracts carried by existing UCM component
//! capabilities. The contract is encoded as a namespaced JSON Schema extension
//! inside `CapabilityContracts::input_schema`, so older Rust struct literals and
//! manifests remain compatible and the CapabilityLibrary remains the only registry.

use crate::{
    AccessibilityContract, CapabilityDomain, CapabilityKind, CapabilitySpec, StateAxisContract,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const WIDGET_SCHEMA_EXTENSION_KEY: &str = "x-doofusdock-widget";
pub const WIDGET_CONTRACT_SCHEMA_VERSION: u32 = 1;
const MAX_WIDGET_PROPERTIES: usize = 256;
const MAX_WIDGET_EVENTS: usize = 128;
const MAX_WIDGET_INTERACTIONS: usize = 512;
const MAX_WIDGET_ALIASES: usize = 128;
const MAX_WIDGET_RENDERERS: usize = 64;
const MAX_WIDGET_MIGRATIONS: usize = 64;
const MAX_WIDGET_SCHEMA_BYTES: usize = 1_048_576;

/// Semantic type of one canonical widget property.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetValueType {
    Boolean,
    Integer,
    Number,
    String,
    Color,
    Enum,
    Action,
    Object,
    Array,
}

impl WidgetValueType {
    fn json_schema_type(self) -> &'static str {
        match self {
            Self::Boolean => "boolean",
            Self::Integer => "integer",
            Self::Number => "number",
            Self::String | Self::Color | Self::Enum => "string",
            Self::Action | Self::Object => "object",
            Self::Array => "array",
        }
    }

    fn from_schema(schema: &Value) -> Result<Self, String> {
        let kind = schema
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| "Widget property schema requires a string `type`.".to_owned())?;
        let format = schema.get("format").and_then(Value::as_str);
        let has_enum = schema.get("enum").and_then(Value::as_array).is_some();
        if schema
            .get("x-doofusdock-widget-value-type")
            .and_then(Value::as_str)
            == Some("action")
        {
            return Ok(Self::Action);
        }
        match (kind, format, has_enum) {
            ("boolean", _, _) => Ok(Self::Boolean),
            ("integer", _, _) => Ok(Self::Integer),
            ("number", _, _) => Ok(Self::Number),
            ("string", Some("color"), _) => Ok(Self::Color),
            ("string", _, true) => Ok(Self::Enum),
            ("string", _, _) => Ok(Self::String),
            ("object", _, _) => Ok(Self::Object),
            ("array", _, _) => Ok(Self::Array),
            _ => Err(format!(
                "Unsupported widget property JSON Schema type `{kind}`."
            )),
        }
    }

    fn accepts(self, value: &Value) -> bool {
        match self {
            Self::Boolean => value.is_boolean(),
            Self::Integer => value.as_i64().is_some() || value.as_u64().is_some(),
            Self::Number => value.as_f64().is_some_and(f64::is_finite),
            Self::String | Self::Color | Self::Enum => value.is_string(),
            Self::Action | Self::Object => value.is_object(),
            Self::Array => value.is_array(),
        }
    }
}

/// Bounds and collection limits that can be validated without a toolkit.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetPropertyConstraints {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_items: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_items: Option<usize>,
}

/// Typed property derived from the component capability's canonical JSON Schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetPropertySpec {
    pub name: String,
    pub value_type: WidgetValueType,
    #[serde(default)]
    pub required: bool,
    #[serde(default = "default_bindable")]
    pub bindable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    #[serde(default)]
    pub allowed_values: Vec<Value>,
    #[serde(default)]
    pub constraints: WidgetPropertyConstraints,
    #[serde(default)]
    pub description: String,
}

fn default_bindable() -> bool {
    true
}

impl WidgetPropertySpec {
    /// Validate one supplied value against this canonical property contract.
    pub fn validate_value(&self, value: &Value) -> Result<(), String> {
        self.validate()?;
        if !self.value_type.accepts(value) {
            return Err(format!(
                "Widget property '{}' does not accept JSON value type {}.",
                self.name,
                value_type_name(value)
            ));
        }
        if !self.allowed_values.is_empty() && !self.allowed_values.contains(value) {
            return Err(format!(
                "Widget property '{}' value is outside its allowed values.",
                self.name
            ));
        }
        if let Some(number) = value.as_f64()
            && (self.constraints.minimum.is_some_and(|min| number < min)
                || self.constraints.maximum.is_some_and(|max| number > max))
        {
            return Err(format!(
                "Widget property '{}' value is outside its numeric bounds.",
                self.name
            ));
        }
        let string_length = value.as_str().map(|text| text.chars().count());
        if string_length.is_some_and(|length| {
            self.constraints.min_length.is_some_and(|min| length < min)
                || self.constraints.max_length.is_some_and(|max| length > max)
        }) {
            return Err(format!(
                "Widget property '{}' value is outside its string length bounds.",
                self.name
            ));
        }
        let item_count = value.as_array().map(Vec::len);
        if item_count.is_some_and(|length| {
            self.constraints.min_items.is_some_and(|min| length < min)
                || self.constraints.max_items.is_some_and(|max| length > max)
        }) {
            return Err(format!(
                "Widget property '{}' value is outside its array length bounds.",
                self.name
            ));
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if !valid_widget_key(&self.name) {
            return Err(format!("Invalid widget property name '{}'.", self.name));
        }
        if self.description.len() > 2048 {
            return Err(format!(
                "Widget property '{}' description exceeds limit.",
                self.name
            ));
        }
        let c = &self.constraints;
        for bound in [c.minimum, c.maximum].into_iter().flatten() {
            if !bound.is_finite() {
                return Err(format!(
                    "Widget property '{}' has a non-finite bound.",
                    self.name
                ));
            }
        }
        if c.minimum.zip(c.maximum).is_some_and(|(min, max)| min > max) {
            return Err(format!(
                "Widget property '{}' has minimum above maximum.",
                self.name
            ));
        }
        if c.min_length
            .zip(c.max_length)
            .is_some_and(|(min, max)| min > max)
            || c.min_items
                .zip(c.max_items)
                .is_some_and(|(min, max)| min > max)
        {
            return Err(format!(
                "Widget property '{}' has inverted collection bounds.",
                self.name
            ));
        }
        if (c.minimum.is_some() || c.maximum.is_some())
            && !matches!(
                self.value_type,
                WidgetValueType::Integer | WidgetValueType::Number
            )
        {
            return Err(format!(
                "Widget property '{}' has numeric bounds but a non-numeric type.",
                self.name
            ));
        }
        if (c.min_length.is_some() || c.max_length.is_some())
            && !matches!(
                self.value_type,
                WidgetValueType::String | WidgetValueType::Color | WidgetValueType::Enum
            )
        {
            return Err(format!(
                "Widget property '{}' has length bounds but is not string-like.",
                self.name
            ));
        }
        if (c.min_items.is_some() || c.max_items.is_some())
            && self.value_type != WidgetValueType::Array
        {
            return Err(format!(
                "Widget property '{}' has item bounds but is not an array.",
                self.name
            ));
        }
        if let Some(default) = &self.default
            && (!self.value_type.accepts(default)
                || (!self.allowed_values.is_empty() && !self.allowed_values.contains(default)))
        {
            return Err(format!(
                "Widget property '{}' default does not satisfy its type/enum.",
                self.name
            ));
        }
        if self
            .allowed_values
            .iter()
            .any(|value| !self.value_type.accepts(value))
        {
            return Err(format!(
                "Widget property '{}' enum contains a mismatched value.",
                self.name
            ));
        }
        if !self.allowed_values.is_empty() && self.value_type != WidgetValueType::Enum {
            return Err(format!(
                "Widget property '{}' has enum values but is not enum-typed.",
                self.name
            ));
        }
        if self.value_type == WidgetValueType::Enum && self.allowed_values.is_empty() {
            return Err(format!(
                "Widget property '{}' is enum-typed but has no allowed values.",
                self.name
            ));
        }
        if let Some(default) = &self.default {
            let outside_numeric = default.as_f64().is_some_and(|value| {
                self.constraints.minimum.is_some_and(|min| value < min)
                    || self.constraints.maximum.is_some_and(|max| value > max)
            });
            let outside_string = default.as_str().is_some_and(|value| {
                self.constraints
                    .min_length
                    .is_some_and(|min| value.len() < min)
                    || self
                        .constraints
                        .max_length
                        .is_some_and(|max| value.len() > max)
            });
            let outside_array = default.as_array().is_some_and(|value| {
                self.constraints
                    .min_items
                    .is_some_and(|min| value.len() < min)
                    || self
                        .constraints
                        .max_items
                        .is_some_and(|max| value.len() > max)
            });
            if outside_numeric || outside_string || outside_array {
                return Err(format!(
                    "Widget property '{}' default violates its bounds.",
                    self.name
                ));
            }
        }
        Ok(())
    }
}

fn value_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Size hints in logical points. Hit-target requirements remain in UCM constraints.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetGeometryContract {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_size: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred_size: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_size: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<f64>,
    #[serde(default)]
    pub resizable: bool,
}

impl WidgetGeometryContract {
    fn validate(&self) -> Result<(), String> {
        for size in [self.min_size, self.preferred_size, self.max_size]
            .into_iter()
            .flatten()
        {
            if size.iter().any(|v| !v.is_finite() || *v <= 0.0) {
                return Err("Widget geometry sizes must be finite and positive.".into());
            }
        }
        if self
            .aspect_ratio
            .is_some_and(|v| !v.is_finite() || v <= 0.0)
        {
            return Err("Widget aspect ratio must be finite and positive.".into());
        }
        for i in 0..2 {
            if self
                .min_size
                .zip(self.max_size)
                .is_some_and(|(min, max)| min[i] > max[i])
            {
                return Err("Widget minimum size exceeds maximum size.".into());
            }
            if self
                .preferred_size
                .zip(self.min_size)
                .is_some_and(|(preferred, min)| preferred[i] < min[i])
                || self
                    .preferred_size
                    .zip(self.max_size)
                    .is_some_and(|(preferred, max)| preferred[i] > max[i])
            {
                return Err("Widget preferred size is outside its min/max size.".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetInputKind {
    Pointer,
    Keyboard,
    Touch,
    Gamepad,
    AccessibilityAction,
    Programmatic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetEventContract {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_schema: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_capability: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetInteractionContract {
    pub input: WidgetInputKind,
    pub event_id: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetImplementationMaturity {
    Declared,
    Experimental,
    Simulated,
    Partial,
    Implemented,
    /// Meets every Production Ready acceptance criterion across rendering,
    /// interaction, accessibility, theming, parametric editing, A2UI,
    /// compiler support, native (egui-independent) rendering, and
    /// verification, with test evidence. See
    /// [`WidgetProductionReadiness`]. Additive: existing serialized
    /// maturities are unchanged.
    ProductionReady,
}

/// Explicit, testable Production Ready acceptance criteria, assessed per
/// dimension independently of maturity. A widget is Production Ready only
/// when every dimension is true with test evidence; a functioning widget
/// that fails any dimension (commonly native rendering independence or
/// live assistive-technology verification) is not Production Ready.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetProductionReadiness {
    #[serde(default)]
    pub rendering: bool,
    #[serde(default)]
    pub interaction: bool,
    #[serde(default)]
    pub accessibility: bool,
    #[serde(default)]
    pub theming: bool,
    #[serde(default)]
    pub parametric_editing: bool,
    #[serde(default)]
    pub a2ui: bool,
    #[serde(default)]
    pub compiler_support: bool,
    #[serde(default)]
    pub native_rendering: bool,
    #[serde(default)]
    pub verification: bool,
}

impl WidgetProductionReadiness {
    pub fn is_production_ready(&self) -> bool {
        self.rendering
            && self.interaction
            && self.accessibility
            && self.theming
            && self.parametric_editing
            && self.a2ui
            && self.compiler_support
            && self.native_rendering
            && self.verification
    }

    /// Names of dimensions not yet meeting the criterion, in spec order.
    pub fn blockers(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for (name, ok) in [
            ("rendering", self.rendering),
            ("interaction", self.interaction),
            ("accessibility", self.accessibility),
            ("theming", self.theming),
            ("parametric_editing", self.parametric_editing),
            ("a2ui", self.a2ui),
            ("compiler_support", self.compiler_support),
            ("native_rendering", self.native_rendering),
            ("verification", self.verification),
        ] {
            if !ok {
                out.push(name);
            }
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetRendererCompatibility {
    pub backend: String,
    pub entry_point: String,
    pub maturity: WidgetImplementationMaturity,
    #[serde(default)]
    pub limitations: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetMigrationContract {
    pub from_version: String,
    pub to_version: String,
    pub adapter_id: String,
}

/// Stored extension payload in the widget capability's JSON Schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetContractMetadata {
    pub schema_version: u32,
    pub version: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub events: Vec<WidgetEventContract>,
    #[serde(default)]
    pub interactions: Vec<WidgetInteractionContract>,
    #[serde(default)]
    pub theme_tokens: Vec<String>,
    #[serde(default)]
    pub geometry: WidgetGeometryContract,
    #[serde(default)]
    pub renderers: Vec<WidgetRendererCompatibility>,
    pub maturity: WidgetImplementationMaturity,
    #[serde(default)]
    pub migrations: Vec<WidgetMigrationContract>,
    #[serde(default)]
    pub production_readiness: WidgetProductionReadiness,
}

/// Fully resolved canonical widget contract. Properties are decoded from the
/// same JSON Schema that is serialized in `CapabilityContracts::input_schema`;
/// state, accessibility and provenance reuse their existing UCM fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetContract {
    pub capability_id: String,
    pub version: String,
    pub properties: BTreeMap<String, WidgetPropertySpec>,
    pub state_axes: Vec<StateAxisContract>,
    pub events: Vec<WidgetEventContract>,
    pub interactions: Vec<WidgetInteractionContract>,
    pub theme_tokens: Vec<String>,
    pub geometry: WidgetGeometryContract,
    pub accessibility: AccessibilityContract,
    pub aliases: Vec<String>,
    pub renderers: Vec<WidgetRendererCompatibility>,
    pub maturity: WidgetImplementationMaturity,
    pub migrations: Vec<WidgetMigrationContract>,
    #[serde(default)]
    pub production_readiness: WidgetProductionReadiness,
}

fn valid_widget_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/:".contains(c))
}

impl WidgetContractMetadata {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != WIDGET_CONTRACT_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported widget contract schema version {}.",
                self.schema_version
            ));
        }
        if !valid_widget_key(&self.version) {
            return Err("Widget contract requires a valid version.".into());
        }
        if self.aliases.len() > MAX_WIDGET_ALIASES
            || self.events.len() > MAX_WIDGET_EVENTS
            || self.interactions.len() > MAX_WIDGET_INTERACTIONS
            || self.renderers.len() > MAX_WIDGET_RENDERERS
            || self.migrations.len() > MAX_WIDGET_MIGRATIONS
        {
            return Err("Widget contract exceeds a collection limit.".into());
        }
        let mut aliases = BTreeSet::new();
        if self
            .aliases
            .iter()
            .any(|alias| !valid_widget_key(alias) || !aliases.insert(alias))
        {
            return Err("Widget aliases must be valid and unique.".into());
        }
        let mut events = BTreeSet::new();
        if self
            .events
            .iter()
            .any(|event| !valid_widget_key(&event.id) || !events.insert(event.id.as_str()))
        {
            return Err("Widget event identifiers must be valid and unique.".into());
        }
        for event in &self.events {
            if let Some(action) = &event.action_capability
                && !valid_widget_key(action)
            {
                return Err(format!(
                    "Invalid widget event action capability '{action}'."
                ));
            }
        }
        for interaction in &self.interactions {
            if !events.contains(interaction.event_id.as_str()) {
                return Err(format!(
                    "Widget interaction references unknown event '{}'.",
                    interaction.event_id
                ));
            }
        }
        let mut tokens = BTreeSet::new();
        if self
            .theme_tokens
            .iter()
            .any(|token| !valid_widget_key(token) || !tokens.insert(token))
        {
            return Err("Widget theme tokens must be valid and unique.".into());
        }
        self.geometry.validate()?;
        let mut backends = BTreeSet::new();
        for renderer in &self.renderers {
            if !valid_widget_key(&renderer.backend)
                || !valid_widget_key(&renderer.entry_point)
                || !backends.insert(&renderer.backend)
            {
                return Err("Widget renderer backends and entry points must be valid; one entry per backend.".into());
            }
            if renderer.limitations.len() > 128 {
                return Err("Widget renderer exceeds its limitation count bound.".into());
            }
        }
        if matches!(
            self.maturity,
            WidgetImplementationMaturity::Implemented
                | WidgetImplementationMaturity::ProductionReady
        ) && !self.renderers.iter().any(|r| {
            matches!(
                r.maturity,
                WidgetImplementationMaturity::Implemented
                    | WidgetImplementationMaturity::ProductionReady
            )
        }) {
            return Err(
                "Implemented widget maturity requires an implemented renderer entry.".into(),
            );
        }
        if self.maturity == WidgetImplementationMaturity::ProductionReady
            && !self.production_readiness.is_production_ready()
        {
            return Err(format!(
                "ProductionReady maturity requires every production-readiness dimension; blockers: {}.",
                self.production_readiness.blockers().join(", ")
            ));
        }
        for migration in &self.migrations {
            if !valid_widget_key(&migration.from_version)
                || !valid_widget_key(&migration.to_version)
                || !valid_widget_key(&migration.adapter_id)
                || migration.from_version == migration.to_version
            {
                return Err(
                    "Widget migration must identify distinct valid versions and an adapter.".into(),
                );
            }
        }
        Ok(())
    }
}

impl CapabilitySpec {
    /// Decode a widget contract when this component's existing input schema
    /// declares `x-doofusdock-widget`. Other capability schemas remain untouched.
    pub fn widget_contract(&self) -> Result<Option<WidgetContract>, String> {
        let Some(schema) = self.contracts.input_schema.as_ref() else {
            return Ok(None);
        };
        let Some(metadata_value) = schema.get(WIDGET_SCHEMA_EXTENSION_KEY) else {
            return Ok(None);
        };
        if self.domain != CapabilityDomain::Ui || self.kind != CapabilityKind::Component {
            return Err(format!(
                "Widget contract metadata is only valid on UI components ('{}').",
                self.id
            ));
        }
        let metadata: WidgetContractMetadata = serde_json::from_value(metadata_value.clone())
            .map_err(|e| format!("Invalid widget metadata for '{}': {e}", self.id))?;
        metadata.validate()?;
        if metadata.version != self.version {
            return Err(format!(
                "Widget '{}' version disagrees with its capability version.",
                self.id
            ));
        }
        if metadata.aliases.iter().any(|alias| alias == &self.id) {
            return Err(format!(
                "Widget '{}' cannot alias its canonical capability ID.",
                self.id
            ));
        }
        if serde_json::to_vec(schema).map_err(|e| e.to_string())?.len() > MAX_WIDGET_SCHEMA_BYTES {
            return Err(format!(
                "Widget '{}' schema exceeds its byte limit.",
                self.id
            ));
        }
        let properties_obj = schema
            .get("properties")
            .and_then(Value::as_object)
            .ok_or_else(|| {
                format!(
                    "Widget '{}' schema requires an object `properties` map.",
                    self.id
                )
            })?;
        if properties_obj.len() > MAX_WIDGET_PROPERTIES {
            return Err("Widget contract exceeds property limit.".into());
        }
        let required: BTreeSet<&str> = schema
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if required
            .iter()
            .any(|name| !properties_obj.contains_key(*name))
        {
            return Err(format!(
                "Widget '{}' required list references an unknown property.",
                self.id
            ));
        }
        let mut properties = BTreeMap::new();
        for (name, raw) in properties_obj {
            let mut property: WidgetPropertySpec = serde_json::from_value(json!({
                "name": name,
                "value_type": WidgetValueType::from_schema(raw)?,
                "required": required.contains(name.as_str()),
                "bindable": raw.get("x-bindable").and_then(Value::as_bool).unwrap_or(true),
                "default": raw.get("default"),
                "allowed_values": raw.get("enum").and_then(Value::as_array).cloned().unwrap_or_default(),
                "constraints": {
                    "minimum": raw.get("minimum"), "maximum": raw.get("maximum"),
                    "min_length": raw.get("minLength"), "max_length": raw.get("maxLength"),
                    "min_items": raw.get("minItems"), "max_items": raw.get("maxItems")
                },
                "description": raw.get("description").and_then(Value::as_str).unwrap_or("")
            })).map_err(|e| format!("Invalid widget property '{name}': {e}"))?;
            if let Some(format) = raw.get("format").and_then(Value::as_str)
                && format == "color"
            {
                property.value_type = WidgetValueType::Color;
            }
            property.validate()?;
            properties.insert(name.clone(), property);
        }
        let contract = WidgetContract {
            capability_id: self.id.clone(),
            version: metadata.version,
            properties,
            state_axes: self.contracts.state_axes.clone(),
            events: metadata.events,
            interactions: metadata.interactions,
            theme_tokens: metadata.theme_tokens,
            geometry: metadata.geometry,
            accessibility: self.contracts.accessibility.clone(),
            aliases: metadata.aliases,
            renderers: metadata.renderers,
            maturity: metadata.maturity,
            migrations: metadata.migrations,
            production_readiness: metadata.production_readiness,
        };
        Ok(Some(contract))
    }

    /// Attach a canonical widget contract without adding fields to the public
    /// `CapabilitySpec` Rust struct or changing the UCM top-level schema.
    pub fn set_widget_contract(&mut self, contract: &WidgetContract) -> Result<(), String> {
        if self.domain != CapabilityDomain::Ui || self.kind != CapabilityKind::Component {
            return Err(format!(
                "Widget contracts can only be attached to UI components ('{}').",
                self.id
            ));
        }
        if contract.capability_id != self.id || contract.version != self.version {
            return Err("Widget contract identity/version must match its capability.".into());
        }
        if self
            .contracts
            .input_schema
            .as_ref()
            .is_some_and(|schema| schema.get(WIDGET_SCHEMA_EXTENSION_KEY).is_none())
        {
            return Err(format!(
                "Capability '{}' already has an input schema; use an explicit compatibility migration before attaching a widget contract.",
                self.id
            ));
        }
        let metadata = WidgetContractMetadata {
            schema_version: WIDGET_CONTRACT_SCHEMA_VERSION,
            version: contract.version.clone(),
            aliases: contract.aliases.clone(),
            events: contract.events.clone(),
            interactions: contract.interactions.clone(),
            theme_tokens: contract.theme_tokens.clone(),
            geometry: contract.geometry.clone(),
            renderers: contract.renderers.clone(),
            maturity: contract.maturity.clone(),
            migrations: contract.migrations.clone(),
            production_readiness: contract.production_readiness.clone(),
        };
        metadata.validate()?;
        if contract.properties.len() > MAX_WIDGET_PROPERTIES {
            return Err("Widget contract exceeds property limit.".into());
        }
        let mut properties = Map::new();
        let mut required = Vec::new();
        for (key, property) in &contract.properties {
            if key != &property.name {
                return Err("Widget property map key does not match property name.".into());
            }
            property.validate()?;
            let mut schema = Map::new();
            schema.insert(
                "type".into(),
                Value::String(property.value_type.json_schema_type().into()),
            );
            if property.value_type == WidgetValueType::Color {
                schema.insert("format".into(), Value::String("color".into()));
            }
            if property.value_type == WidgetValueType::Action {
                schema.insert(
                    "x-doofusdock-widget-value-type".into(),
                    Value::String("action".into()),
                );
            }
            if !property.description.is_empty() {
                schema.insert(
                    "description".into(),
                    Value::String(property.description.clone()),
                );
            }
            if property.required {
                required.push(Value::String(key.clone()));
            }
            if !property.bindable {
                schema.insert("x-bindable".into(), Value::Bool(false));
            }
            if let Some(value) = &property.default {
                schema.insert("default".into(), value.clone());
            }
            if !property.allowed_values.is_empty() {
                schema.insert("enum".into(), Value::Array(property.allowed_values.clone()));
            }
            let c = &property.constraints;
            for (name, value) in [("minimum", c.minimum), ("maximum", c.maximum)] {
                if let Some(value) = value {
                    schema.insert(name.into(), json!(value));
                }
            }
            for (name, value) in [
                ("minLength", c.min_length),
                ("maxLength", c.max_length),
                ("minItems", c.min_items),
                ("maxItems", c.max_items),
            ] {
                if let Some(value) = value {
                    schema.insert(name.into(), json!(value));
                }
            }
            properties.insert(key.clone(), Value::Object(schema));
        }
        let mut schema = Map::new();
        schema.insert("type".into(), Value::String("object".into()));
        schema.insert("properties".into(), Value::Object(properties));
        if !required.is_empty() {
            schema.insert("required".into(), Value::Array(required));
        }
        schema.insert(
            WIDGET_SCHEMA_EXTENSION_KEY.into(),
            serde_json::to_value(metadata).map_err(|e| e.to_string())?,
        );
        let mut candidate = self.clone();
        candidate.contracts.state_axes = contract.state_axes.clone();
        candidate.contracts.accessibility = contract.accessibility.clone();
        candidate.contracts.input_schema = Some(Value::Object(schema));
        candidate
            .widget_contract()?
            .ok_or_else(|| "Widget contract failed to round-trip.".to_owned())
            .map(|_| ())?;
        *self = candidate;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CapabilityContracts, CapabilityImplementation, CapabilitySpec, UCM_SCHEMA_VERSION,
    };

    fn component() -> CapabilitySpec {
        CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.test.fader".into(),
            version: "1.0.0".into(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Fader".into(),
            role: Some("slider".into()),
            provides: vec!["ui.fader.change".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("fader".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts::default(),
            evidence: vec![],
            provenance: None,
        }
    }

    fn contract() -> WidgetContract {
        WidgetContract {
            capability_id: "ui.test.fader".into(),
            version: "1.0.0".into(),
            properties: BTreeMap::from([(
                "value".into(),
                WidgetPropertySpec {
                    name: "value".into(),
                    value_type: WidgetValueType::Number,
                    required: true,
                    bindable: true,
                    default: Some(json!(0.5)),
                    allowed_values: vec![],
                    constraints: WidgetPropertyConstraints {
                        minimum: Some(0.0),
                        maximum: Some(1.0),
                        ..Default::default()
                    },
                    description: "Normalized fader value".into(),
                },
            )]),
            state_axes: vec![StateAxisContract {
                dimension: "interaction".into(),
                values: vec!["idle".into(), "dragging".into()],
                mutually_exclusive: true,
            }],
            events: vec![WidgetEventContract {
                id: "changed".into(),
                payload_schema: Some(json!({"type":"number"})),
                action_capability: Some("ui.fader.change".into()),
            }],
            interactions: vec![WidgetInteractionContract {
                input: WidgetInputKind::Pointer,
                event_id: "changed".into(),
                description: "Drag the thumb".into(),
            }],
            theme_tokens: vec!["control.fader.track".into()],
            geometry: WidgetGeometryContract {
                min_size: Some([18.0, 60.0]),
                preferred_size: Some([24.0, 120.0]),
                resizable: true,
                ..Default::default()
            },
            accessibility: AccessibilityContract {
                role: Some("slider".into()),
                required_properties: vec!["valuenow".into()],
                relations: BTreeMap::new(),
            },
            aliases: vec!["SliderFader".into()],
            renderers: vec![WidgetRendererCompatibility {
                backend: "egui".into(),
                entry_point: "themed_fader".into(),
                maturity: WidgetImplementationMaturity::Implemented,
                limitations: vec![],
            }],
            maturity: WidgetImplementationMaturity::Implemented,
            migrations: vec![],
            production_readiness: WidgetProductionReadiness::default(),
        }
    }

    #[test]
    fn widget_contract_roundtrips_in_existing_ucm_schema_and_keeps_identity() {
        let mut spec = component();
        // Legacy serialized CapabilitySpec without the extension remains readable.
        let legacy = serde_json::to_value(&spec).unwrap();
        assert_eq!(
            serde_json::from_value::<CapabilitySpec>(legacy).unwrap(),
            spec
        );
        spec.set_widget_contract(&contract()).unwrap();
        let decoded = spec.widget_contract().unwrap().unwrap();
        assert_eq!(decoded, contract());
        let encoded = serde_json::to_string(&spec).unwrap();
        let restored: CapabilitySpec = serde_json::from_str(&encoded).unwrap();
        assert_eq!(restored.widget_contract().unwrap().unwrap(), decoded);
    }

    #[test]
    fn widget_contract_validation_rejects_bad_defaults_events_and_geometry() {
        let mut spec = component();
        let original = spec.clone();
        let mut bad_default = contract();
        bad_default.properties.get_mut("value").unwrap().default = Some(json!("bad"));
        assert!(spec.set_widget_contract(&bad_default).is_err());
        assert_eq!(spec, original, "failed registration must be atomic");
        let mut bad_event = contract();
        bad_event.interactions[0].event_id = "missing".into();
        assert!(spec.set_widget_contract(&bad_event).is_err());
        let mut bad_geometry = contract();
        bad_geometry.geometry.min_size = Some([100.0, 20.0]);
        bad_geometry.geometry.max_size = Some([40.0, 10.0]);
        assert!(spec.set_widget_contract(&bad_geometry).is_err());
    }

    #[test]
    fn widget_property_values_enforce_types_ranges_and_enums() {
        let value = contract().properties["value"].clone();
        assert!(value.validate_value(&json!(0.75)).is_ok());
        assert!(value.validate_value(&json!(1.1)).is_err());
        assert!(value.validate_value(&json!("0.5")).is_err());
    }

    #[test]
    fn widget_contract_attachment_preserves_unrelated_input_schema_on_failure() {
        let mut spec = component();
        spec.contracts.input_schema = Some(json!({
            "type": "object",
            "properties": { "legacy": { "type": "string" } }
        }));
        let original = spec.clone();
        assert!(spec.set_widget_contract(&contract()).is_err());
        assert_eq!(spec, original);
    }

    #[test]
    fn widget_contract_is_limited_to_ui_component_capabilities() {
        let mut spec = component();
        spec.kind = CapabilityKind::Operation;
        assert!(spec.set_widget_contract(&contract()).is_err());
    }
}
