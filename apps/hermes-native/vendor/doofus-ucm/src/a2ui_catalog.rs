//! Deterministic A2UI v1.0 catalog projection from UCM `CapabilityLibrary`.
//!
//! Zero GUI or windowing dependencies: all A2UI `basic_catalog` and
//! `doofusdock_catalog` components and callable functions are derived directly
//! from canonical UCM `CapabilitySpec` entries plus structured extension seeds so
//! no hand-maintained duplicate catalog schema can drift.

use crate::{
    CapabilityDomain, CapabilityKind, CapabilityLibrary, CapabilitySpec, SensitivityClass,
    WidgetImplementationMaturity, WidgetRendererCompatibility, sha256_hex,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const A2UI_PROTOCOL_VERSION: &str = "1.0";
pub const A2UI_BASIC_CATALOG_ID: &str = "basic_catalog";
pub const A2UI_DOOFUSDOCK_CATALOG_ID: &str = "doofusdock_catalog";

/// Typed property contract exported inside an A2UI v1.0 component definition.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct A2uiPropertyDef {
    pub name: String,
    pub value_type: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default = "default_true")]
    pub bindable: bool,
    pub description: String,
}

fn default_true() -> bool {
    true
}

/// Extension component seed merged into an exported A2UI catalog alongside UCM UI components.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct A2uiComponentSeed {
    pub catalog_id: String,
    pub component_type: String,
    pub ucm_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub description: String,
    #[serde(default)]
    pub accepts_children: bool,
    #[serde(default)]
    pub properties: Vec<A2uiPropertyDef>,
    #[serde(default)]
    pub events: Vec<String>,
}

/// Exported A2UI v1.0 component definition preserving UCM capability lineage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct A2uiComponentDef {
    pub catalog_id: String,
    pub component_type: String,
    pub ucm_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    pub description: String,
    #[serde(default)]
    pub accepts_children: bool,
    #[serde(default)]
    pub properties: BTreeMap<String, A2uiPropertyDef>,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accessibility_role: Option<String>,
    /// Derived maturity from the canonical UCM widget contract, when one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_maturity: Option<WidgetImplementationMaturity>,
    /// Derived backend compatibility; UCM remains authoritative for this data.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub renderer_compatibility: Vec<WidgetRendererCompatibility>,
}

/// Exported A2UI v1.0 callable renderer function definition projected from UCM.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct A2uiFunctionDef {
    pub function_id: String,
    pub catalog_id: String,
    pub ucm_id: String,
    pub description: String,
    pub sensitivity: SensitivityClass,
    pub requires_permission: bool,
    pub deterministic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<Value>,
}

/// Versioned A2UI v1.0 catalog document generated deterministically from UCM.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct A2uiCatalog {
    pub protocol_version: String,
    pub catalogs: Vec<String>,
    pub components: BTreeMap<String, A2uiComponentDef>,
    pub functions: BTreeMap<String, A2uiFunctionDef>,
    pub prompt_guidance: Vec<String>,
    pub catalog_sha256: String,
}

impl A2uiCatalog {
    /// Look up a component definition by catalog ID and component type.
    pub fn lookup_component(
        &self,
        catalog_id: &str,
        component_type: &str,
    ) -> Option<&A2uiComponentDef> {
        let key = component_key(catalog_id, component_type);
        self.components.get(&key)
    }

    /// Look up a callable function definition by function ID or UCM ID.
    pub fn lookup_function(&self, function_id: &str) -> Option<&A2uiFunctionDef> {
        self.functions
            .get(function_id)
            .or_else(|| self.functions.values().find(|f| f.ucm_id == function_id))
    }

    /// Verify catalog invariants and digest integrity.
    pub fn validate(&self) -> Result<(), String> {
        if self.protocol_version != A2UI_PROTOCOL_VERSION {
            return Err(format!(
                "Unsupported A2UI protocol version '{}'; expected '{A2UI_PROTOCOL_VERSION}'.",
                self.protocol_version
            ));
        }
        if self.catalogs.is_empty() {
            return Err("A2uiCatalog must declare at least one catalog_id.".into());
        }
        let declared: BTreeSet<&str> = self.catalogs.iter().map(String::as_str).collect();
        for (key, def) in &self.components {
            let expected = component_key(&def.catalog_id, &def.component_type);
            if key != &expected {
                return Err(format!(
                    "Component map key '{key}' does not match '{expected}'."
                ));
            }
            if !declared.contains(def.catalog_id.as_str()) {
                return Err(format!(
                    "Component '{key}' references undeclared catalog '{}'.",
                    def.catalog_id
                ));
            }
            if def.ucm_id.trim().is_empty() || def.component_type.trim().is_empty() {
                return Err(format!(
                    "Component '{key}' has empty ucm_id or component_type."
                ));
            }
        }
        for (fn_id, def) in &self.functions {
            if fn_id != &def.function_id || def.ucm_id.trim().is_empty() {
                return Err(format!("Function entry '{fn_id}' is inconsistent."));
            }
            if def.sensitivity != SensitivityClass::Benign && !def.requires_permission {
                return Err(format!(
                    "Sensitive function '{fn_id}' ({:?}) must require permission.",
                    def.sensitivity
                ));
            }
        }
        let expected_sha = compute_catalog_sha256(self)?;
        if self.catalog_sha256 != expected_sha {
            return Err(format!(
                "A2uiCatalog sha256 mismatch: expected {expected_sha}, got {}.",
                self.catalog_sha256
            ));
        }
        Ok(())
    }

    /// Serialize this catalog to deterministic pretty-printed JSON.
    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
}

pub fn component_key(catalog_id: &str, component_type: &str) -> String {
    format!("{catalog_id}:{component_type}")
}

fn prop(
    name: &str,
    value_type: &str,
    required: bool,
    bindable: bool,
    description: &str,
) -> A2uiPropertyDef {
    A2uiPropertyDef {
        name: name.to_owned(),
        value_type: value_type.to_owned(),
        required,
        bindable,
        description: description.to_owned(),
    }
}

fn seed(
    component_type: &str,
    ucm_id: &str,
    role: Option<&str>,
    description: &str,
    accepts_children: bool,
    properties: Vec<A2uiPropertyDef>,
    events: &[&str],
) -> A2uiComponentSeed {
    A2uiComponentSeed {
        catalog_id: A2UI_BASIC_CATALOG_ID.to_owned(),
        component_type: component_type.to_owned(),
        ucm_id: ucm_id.to_owned(),
        role: role.map(str::to_owned),
        description: description.to_owned(),
        accepts_children,
        properties,
        events: events.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn resolve_lineage(library: &CapabilityLibrary, preferred_ids: &[&str], fallback: &str) -> String {
    preferred_ids
        .iter()
        .find(|id| library.get(id).is_some())
        .copied()
        .unwrap_or(fallback)
        .to_owned()
}

fn standard_basic_catalog_seeds(library: &CapabilityLibrary) -> Vec<A2uiComponentSeed> {
    vec![
        seed(
            "Text",
            &resolve_lineage(library, &["ui.text"], "ucm.a2ui.basic.text"),
            Some("text"),
            "Static or data-bound text label or body copy.",
            false,
            vec![
                prop(
                    "text",
                    "string",
                    true,
                    true,
                    "Rendered UTF-8 text or @path binding.",
                ),
                prop(
                    "variant",
                    "string",
                    false,
                    false,
                    "Optional typography variant (title|body|caption|mono).",
                ),
            ],
            &[],
        ),
        seed(
            "Button",
            &resolve_lineage(library, &["ui.button"], "ucm.a2ui.basic.button"),
            Some("button"),
            "Themed action button triggering an @call renderer or agent action.",
            true,
            vec![
                prop(
                    "label",
                    "string",
                    true,
                    true,
                    "Accessible button label or @path binding.",
                ),
                prop(
                    "action",
                    "call",
                    false,
                    true,
                    "Bound @call invocation emitted when pressed.",
                ),
                prop(
                    "disabled",
                    "boolean",
                    false,
                    true,
                    "Disables interaction while preserving focus tree.",
                ),
            ],
            &["press"],
        ),
        seed(
            "SplitButton",
            &resolve_lineage(library, &["ui.split_button"], "ucm.a2ui.basic.split_button"),
            Some("button"),
            "Split button composition: main half invokes an @call action like Button, arrow half selects from options and patches the bound value like Dropdown.",
            false,
            vec![
                prop(
                    "label",
                    "string",
                    true,
                    true,
                    "Accessible label for the main half (or @path binding).",
                ),
                prop(
                    "action",
                    "call",
                    false,
                    true,
                    "Bound @call invocation emitted when the main half is pressed.",
                ),
                prop(
                    "options",
                    "array",
                    false,
                    true,
                    "Option strings offered by the arrow half.",
                ),
                prop(
                    "value",
                    "string",
                    false,
                    true,
                    "Bound selected option (@path recommended).",
                ),
                prop(
                    "disabled",
                    "boolean",
                    false,
                    true,
                    "A2UI compatibility alias for the canonical `enabled` property; true disables both halves.",
                ),
            ],
            &["press", "select"],
        ),
        seed(
            "MenuButton",
            &resolve_lineage(library, &["ui.menu_button"], "ucm.a2ui.basic.menu_button"),
            Some("button"),
            "Menu button composition: a button that opens a flat popup menu; menu items are Button child nodes, each with its own @call action. Flat menu only — no nested submenus.",
            true,
            vec![
                prop(
                    "label",
                    "string",
                    true,
                    true,
                    "Accessible button label (or @path binding).",
                ),
                prop(
                    "disabled",
                    "boolean",
                    false,
                    true,
                    "A2UI compatibility alias for the canonical `enabled` property; true disables the button and keeps the menu closed.",
                ),
            ],
            &["press", "select"],
        ),
        seed(
            "TextField",
            &resolve_lineage(library, &["ui.text_input"], "ucm.a2ui.basic.text_field"),
            Some("text_input"),
            "Editable single- or multi-line text field bound to a @path string.",
            false,
            vec![
                prop(
                    "value",
                    "string",
                    true,
                    true,
                    "Bound string value (@path recommended).",
                ),
                prop(
                    "placeholder",
                    "string",
                    false,
                    true,
                    "Hint text when empty.",
                ),
                prop(
                    "multiline",
                    "boolean",
                    false,
                    false,
                    "Allow multiple lines.",
                ),
                prop(
                    "input_type",
                    "string",
                    false,
                    true,
                    "Typed input kind: text, number, decimal, currency, percent, unit, scientific, phone, email, or url; spinbox adds step up/down buttons (default text).",
                ),
                prop(
                    "min",
                    "number",
                    false,
                    true,
                    "Optional lower bound for numeric kinds.",
                ),
                prop(
                    "max",
                    "number",
                    false,
                    true,
                    "Optional upper bound for numeric kinds.",
                ),
                prop(
                    "step",
                    "number",
                    false,
                    true,
                    "Step for the spinbox up/down buttons.",
                ),
                prop(
                    "decimal_places",
                    "number",
                    false,
                    true,
                    "Maximum fractional digits for decimal, currency, and percent kinds (default 2).",
                ),
                prop(
                    "currency",
                    "string",
                    false,
                    true,
                    "Currency symbol or code; the bound value holds the plain amount.",
                ),
                prop(
                    "unit",
                    "string",
                    false,
                    true,
                    "Unit suffix for unit-aware input (for example kg, px).",
                ),
                prop(
                    "password",
                    "boolean",
                    false,
                    false,
                    "Mask the entered value (password entry); the bound value itself is unchanged.",
                ),
            ],
            &["change", "submit"],
        ),
        seed(
            "Slider",
            &resolve_lineage(library, &["ui.slider"], "ucm.a2ui.basic.slider"),
            Some("slider"),
            "Continuous numeric slider with finite min/max bounds.",
            false,
            vec![
                prop(
                    "value",
                    "number",
                    true,
                    true,
                    "Bound finite number (@path recommended).",
                ),
                prop(
                    "min",
                    "number",
                    false,
                    false,
                    "Minimum finite value (default 0.0).",
                ),
                prop(
                    "max",
                    "number",
                    false,
                    false,
                    "Maximum finite value (default 1.0).",
                ),
                prop("label", "string", false, true, "Accessible label."),
                prop(
                    "orientation",
                    "string",
                    false,
                    false,
                    "Layout orientation: 'horizontal' (default) or 'vertical'.",
                ),
            ],
            &["change"],
        ),
        seed(
            "CheckBox",
            &resolve_lineage(library, &["ui.checkbox"], "ucm.a2ui.basic.checkbox"),
            Some("checkbox"),
            "Boolean toggle checkbox bound to a @path boolean.",
            false,
            vec![
                prop(
                    "checked",
                    "boolean",
                    true,
                    true,
                    "Checked state (@path recommended).",
                ),
                prop("label", "string", true, true, "Accessible toggle label."),
                prop(
                    "indeterminate",
                    "boolean",
                    false,
                    true,
                    "Tri-state: true renders the indeterminate (dash) state instead of the checked state.",
                ),
                prop(
                    "disabled",
                    "boolean",
                    false,
                    true,
                    "A2UI compatibility alias for the canonical `enabled` property; true disables interaction.",
                ),
            ],
            &["change"],
        ),
        seed(
            "Switch",
            &resolve_lineage(library, &["ui.switch"], "ucm.a2ui.basic.switch"),
            Some("switch"),
            "On/off switch toggle bound to a @path boolean.",
            false,
            vec![
                prop(
                    "checked",
                    "boolean",
                    true,
                    true,
                    "Checked (on) state (@path recommended).",
                ),
                prop("label", "string", true, true, "Accessible switch label."),
                prop(
                    "disabled",
                    "boolean",
                    false,
                    true,
                    "A2UI compatibility alias for the canonical `enabled` property; true disables interaction.",
                ),
            ],
            &["change"],
        ),
        seed(
            "RangeSlider",
            &resolve_lineage(library, &["ui.range_slider"], "ucm.a2ui.basic.range_slider"),
            Some("slider"),
            "Two-thumb range slider with low/high bounds on a finite min/max range.",
            false,
            vec![
                prop(
                    "low",
                    "number",
                    true,
                    true,
                    "Bound lower value (@path recommended).",
                ),
                prop(
                    "high",
                    "number",
                    true,
                    true,
                    "Bound upper value (@path recommended).",
                ),
                prop(
                    "min",
                    "number",
                    false,
                    false,
                    "Minimum finite value (default 0.0).",
                ),
                prop(
                    "max",
                    "number",
                    false,
                    false,
                    "Maximum finite value (default 1.0).",
                ),
                prop("label", "string", false, true, "Accessible label."),
                prop(
                    "discrete",
                    "boolean",
                    false,
                    true,
                    "Snap low/high to the step grid when true; continuous otherwise.",
                ),
                prop(
                    "disabled",
                    "boolean",
                    false,
                    true,
                    "A2UI compatibility alias for the canonical `enabled` property; true disables interaction.",
                ),
            ],
            &["change"],
        ),
        seed(
            "Card",
            &resolve_lineage(library, &["ui.docking.panel"], "ucm.a2ui.basic.card"),
            Some("container"),
            "Framed container card inheriting Context-Aware Theme Composition rules.",
            true,
            vec![
                prop("title", "string", false, true, "Optional card heading."),
                prop(
                    "emphasis",
                    "string",
                    false,
                    false,
                    "Visual hierarchy tier (quiet|standard|prominent).",
                ),
            ],
            &[],
        ),
        seed(
            "Row",
            &resolve_lineage(library, &["ui.toolbar"], "ucm.a2ui.basic.row"),
            Some("layout"),
            "Horizontal flex/stack container arranging child IDs.",
            true,
            vec![
                prop(
                    "gap_px",
                    "number",
                    false,
                    false,
                    "Horizontal spacing in logical pixels.",
                ),
                prop(
                    "align",
                    "string",
                    false,
                    false,
                    "Cross-axis alignment (start|center|end|stretch).",
                ),
            ],
            &[],
        ),
        seed(
            "Column",
            &resolve_lineage(library, &["ui.column"], "ucm.a2ui.basic.column"),
            Some("layout"),
            "Vertical stack container arranging child IDs.",
            true,
            vec![
                prop(
                    "gap_px",
                    "number",
                    false,
                    false,
                    "Vertical spacing in logical pixels.",
                ),
                prop(
                    "align",
                    "string",
                    false,
                    false,
                    "Cross-axis alignment (start|center|end|stretch).",
                ),
            ],
            &[],
        ),
        seed(
            "List",
            &resolve_lineage(library, &["ui.list"], "ucm.a2ui.basic.list"),
            Some("collection"),
            "Scrollable collection binding array items or child IDs.",
            true,
            vec![
                prop(
                    "items",
                    "array",
                    false,
                    true,
                    "Array data source via @path.",
                ),
                prop(
                    "selection_index",
                    "integer",
                    false,
                    true,
                    "Zero-based selected item index.",
                ),
            ],
            &["select"],
        ),
    ]
}

fn pascal_component_name_from_ui_id(ucm_id: &str) -> String {
    match ucm_id {
        "ui.docking.panel" => "Panel".into(),
        "ui.docking.tab" => "DockingTab".into(),
        "ui.docking.container" => "DockingContainer".into(),
        "ui.docking.splitter" => "Splitter".into(),
        "ui.button" => "ThemedButton".into(),
        "ui.window_control" => "WindowControl".into(),
        "ui.checkbox" => "ThemedCheckBox".into(),
        "ui.switch" => "ThemedSwitch".into(),
        "ui.radio" => "RadioGroup".into(),
        "ui.dropdown" => "Dropdown".into(),
        "ui.text_input" => "ThemedTextInput".into(),
        "ui.slider" => "ThemedSlider".into(),
        "ui.range_slider" => "ThemedRangeSlider".into(),
        "ui.rotary_dial" => "RotaryDial".into(),
        "ui.meter" => "LevelMeter".into(),
        "ui.toolbar" => "Toolbar".into(),
        "ui.statusbar" => "StatusBar".into(),
        "ui.menu_bar" => "MenuBar".into(),
        "ui.context_menu" => "ContextMenu".into(),
        "ui.split_button" => "SplitButton".into(),
        "ui.menu_button" => "MenuButton".into(),
        "ui.scroll_bar" => "ScrollBar".into(),
        other => {
            let trimmed = other.strip_prefix("ui.").unwrap_or(other);
            trimmed
                .split(['.', '_', '-'])
                .filter(|seg| !seg.is_empty())
                .map(|seg| {
                    let mut chars = seg.chars();
                    match chars.next() {
                        Some(first) => {
                            format!("{}{}", first.to_ascii_uppercase(), chars.as_str())
                        }
                        None => String::new(),
                    }
                })
                .collect()
        }
    }
}

fn props_map_from_spec(spec: &CapabilitySpec) -> Result<BTreeMap<String, A2uiPropertyDef>, String> {
    if let Some(contract) = spec.widget_contract()? {
        return Ok(contract
            .properties
            .values()
            .map(|property| {
                let (value_type, detail) = match property.value_type {
                    crate::WidgetValueType::Boolean => ("boolean", None),
                    crate::WidgetValueType::Integer | crate::WidgetValueType::Number => {
                        ("number", None)
                    }
                    crate::WidgetValueType::String | crate::WidgetValueType::Color => {
                        ("string", None)
                    }
                    crate::WidgetValueType::Enum => (
                        "string",
                        Some(format!(
                            "Allowed values: {}.",
                            property
                                .allowed_values
                                .iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(", ")
                        )),
                    ),
                    crate::WidgetValueType::Action => ("call", None),
                    crate::WidgetValueType::Object => ("object", None),
                    crate::WidgetValueType::Array => ("array", None),
                };
                let mut description = property.description.clone();
                if let Some(detail) = detail {
                    if !description.is_empty() {
                        description.push(' ');
                    }
                    description.push_str(&detail);
                }
                if property.default.is_some()
                    || property.constraints.minimum.is_some()
                    || property.constraints.maximum.is_some()
                    || property.constraints.min_length.is_some()
                    || property.constraints.max_length.is_some()
                    || property.constraints.min_items.is_some()
                    || property.constraints.max_items.is_some()
                {
                    if !description.is_empty() {
                        description.push(' ');
                    }
                    description.push_str(
                        "Defaults and validation bounds remain authoritative in the linked UCM widget contract.",
                    );
                }
                (
                    property.name.clone(),
                    prop(
                        &property.name,
                        value_type,
                        property.required,
                        property.bindable,
                        &description,
                    ),
                )
            })
            .collect());
    }
    let mut map = BTreeMap::new();
    for axis in &spec.contracts.state_axes {
        let desc = if axis.values.is_empty() {
            format!("State axis '{}' inherited from UCM spec.", axis.dimension)
        } else {
            format!(
                "State axis '{}' ({}).",
                axis.dimension,
                axis.values.join(" | ")
            )
        };
        map.insert(
            axis.dimension.clone(),
            prop(&axis.dimension, "string", false, true, &desc),
        );
    }
    if !spec.provides.is_empty() {
        map.insert(
            "enabled".into(),
            prop(
                "enabled",
                "boolean",
                false,
                true,
                "Controls whether component interactions are active.",
            ),
        );
    }
    Ok(map)
}

pub(crate) fn classify_capability_sensitivity(spec: &CapabilitySpec) -> SensitivityClass {
    let id = spec.id.to_ascii_lowercase();
    let name = spec.name.to_ascii_lowercase();
    if id.contains("capture") || id.contains("mic") || id.contains("record") {
        SensitivityClass::HardwareCapture
    } else if id.contains("delete")
        || id.contains("destroy")
        || id.contains("clear_layout")
        || id.contains("close_panel_group")
        || name.contains("destructive")
    {
        SensitivityClass::Destructive
    } else if id.contains("network") || id.contains("http") || id.contains("remote") {
        SensitivityClass::Network
    } else if id.contains("save")
        || id.contains("write")
        || id.contains("export")
        || id.contains("apply")
    {
        SensitivityClass::LocalWrite
    } else if id.contains("telemetry")
        || id.contains("chooser")
        || id.contains("file.")
        || id.contains("read")
        || id.contains("host")
    {
        SensitivityClass::LocalRead
    } else {
        SensitivityClass::Benign
    }
}

fn canonical_function_id(spec: &CapabilitySpec) -> String {
    if let Some(op_name) = spec.id.strip_prefix("doofusdock.op.") {
        format!("dock.{op_name}")
    } else {
        spec.id.clone()
    }
}

fn protocol_property_alias_target(component_type: &str, property: &str) -> Option<&'static str> {
    match (component_type, property) {
        ("CheckBox", "disabled") => Some("enabled"),
        ("SplitButton", "disabled") => Some("enabled"),
        ("MenuButton", "disabled") => Some("enabled"),
        ("Switch", "disabled") => Some("enabled"),
        ("RangeSlider", "disabled") => Some("enabled"),
        _ => None,
    }
}

fn compute_catalog_sha256(catalog: &A2uiCatalog) -> Result<String, String> {
    let mut normalized = catalog.clone();
    normalized.catalog_sha256.clear();
    let json = serde_json::to_string(&normalized).map_err(|e| e.to_string())?;
    Ok(sha256_hex(json.as_bytes()))
}

/// Deterministically project an A2UI v1.0 catalog from UCM `CapabilityLibrary` plus extension seeds.
pub fn export_a2ui_catalog(
    library: &CapabilityLibrary,
    extra_components: &[A2uiComponentSeed],
) -> Result<A2uiCatalog, String> {
    let mut catalog_set = BTreeSet::new();
    catalog_set.insert(A2UI_BASIC_CATALOG_ID.to_owned());
    catalog_set.insert(A2UI_DOOFUSDOCK_CATALOG_ID.to_owned());

    let mut components = BTreeMap::new();

    let mut projection_diagnostics = Vec::new();
    for seed_item in standard_basic_catalog_seeds(library) {
        let canonical = library
            .get(&seed_item.ucm_id)
            .map(|spec| {
                Ok::<_, String>((spec, spec.widget_contract()?, props_map_from_spec(spec)?))
            })
            .transpose()?;
        let projected = canonical.and_then(|(spec, contract, properties)| {
            contract
                .filter(|contract| contract.aliases.contains(&seed_item.component_type))
                .map(|contract| (spec, contract, properties))
        });
        let (properties, events, accessibility_role) = if let Some((spec, contract, canonical)) =
            projected
        {
            let canonical_events: Vec<_> = contract
                .events
                .iter()
                .map(|event| event.id.clone())
                .collect();
            let mut events = seed_item.events.clone();
            for event in &canonical_events {
                if !events.contains(event) {
                    events.push(event.clone());
                }
            }
            if seed_item.events != canonical_events {
                projection_diagnostics.push(format!(
                    "A2UI `{}` retains protocol event aliases {:?} alongside canonical UCM event IDs for `{}`: {:?}.",
                    seed_item.component_type, seed_item.events, spec.id, canonical_events
                ));
            }
            let missing: Vec<_> = seed_item
                .properties
                .iter()
                .filter(|property| {
                    !canonical.contains_key(&property.name)
                        && protocol_property_alias_target(&seed_item.component_type, &property.name)
                            .is_none_or(|target| !canonical.contains_key(target))
                })
                .map(|property| property.name.as_str())
                .collect();
            if missing.is_empty() {
                let mut properties = canonical;
                for property in &seed_item.properties {
                    if let Some(target) =
                        protocol_property_alias_target(&seed_item.component_type, &property.name)
                        && properties.contains_key(target)
                    {
                        properties.insert(property.name.clone(), property.clone());
                    }
                }
                (properties, events, contract.accessibility.role.clone())
            } else {
                projection_diagnostics.push(format!(
                    "A2UI `{}` retains its protocol property schema because {:?} are not declared by canonical UCM widget `{}`.",
                    seed_item.component_type, missing, spec.id
                ));
                let properties = seed_item
                    .properties
                    .into_iter()
                    .map(|property| (property.name.clone(), property))
                    .collect();
                (properties, events, contract.accessibility.role.clone())
            }
        } else {
            let properties = seed_item
                .properties
                .iter()
                .cloned()
                .map(|property| (property.name.clone(), property))
                .collect();
            (properties, seed_item.events.clone(), None)
        };
        let key = component_key(&seed_item.catalog_id, &seed_item.component_type);
        components.insert(
            key,
            A2uiComponentDef {
                catalog_id: seed_item.catalog_id,
                component_type: seed_item.component_type,
                ucm_id: seed_item.ucm_id,
                role: seed_item.role,
                description: seed_item.description,
                accepts_children: seed_item.accepts_children,
                properties,
                events,
                accessibility_role,
                widget_maturity: None,
                renderer_compatibility: Vec::new(),
            },
        );
    }

    for spec in library.capabilities.values() {
        if spec.kind != CapabilityKind::Component || spec.domain != CapabilityDomain::Ui {
            continue;
        }
        let component_type = pascal_component_name_from_ui_id(&spec.id);
        let key = component_key(A2UI_DOOFUSDOCK_CATALOG_ID, &component_type);
        let accepts_children = matches!(
            spec.id.as_str(),
            "ui.docking.panel"
                | "ui.docking.container"
                | "ui.docking.splitter"
                | "ui.toolbar"
                | "ui.menu_bar"
                // Menu items nest under `ui.button` parents (a submenu parent
                // is a button with button children), and under
                // `ui.context_menu`; the adapter rejects those graphs unless
                // the projection allows children here.
                | "ui.button"
                | "ui.context_menu"
                | "ui.menu_button"
                | "ui.column"
                | "ui.list"
        );
        components.insert(
            key,
            A2uiComponentDef {
                catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.to_owned(),
                component_type,
                ucm_id: spec.id.clone(),
                role: spec.role.clone(),
                description: spec.name.clone(),
                accepts_children,
                properties: props_map_from_spec(spec)?,
                events: spec.provides.clone(),
                accessibility_role: spec.contracts.accessibility.role.clone(),
                widget_maturity: None,
                renderer_compatibility: Vec::new(),
            },
        );

        if let Some(contract) = spec.widget_contract()? {
            for alias in contract.aliases {
                let alias_key = component_key(A2UI_DOOFUSDOCK_CATALOG_ID, &alias);
                if let Some(existing) = components.get(&alias_key) {
                    if existing.ucm_id != spec.id {
                        return Err(format!(
                            "Widget alias '{}' collides between '{}' and '{}'.",
                            alias, existing.ucm_id, spec.id
                        ));
                    }
                    continue;
                }
                components.insert(
                    alias_key,
                    A2uiComponentDef {
                        catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.to_owned(),
                        component_type: alias,
                        ucm_id: spec.id.clone(),
                        role: spec.role.clone(),
                        description: spec.name.clone(),
                        accepts_children,
                        properties: props_map_from_spec(spec)?,
                        events: contract
                            .events
                            .iter()
                            .map(|event| event.id.clone())
                            .collect(),
                        accessibility_role: contract.accessibility.role.clone(),
                        widget_maturity: None,
                        renderer_compatibility: Vec::new(),
                    },
                );
            }
        }
    }

    for extra in extra_components {
        if extra.catalog_id.trim().is_empty() || extra.component_type.trim().is_empty() {
            return Err(
                "Extra A2UI component seed requires non-empty catalog_id and component_type."
                    .into(),
            );
        }
        catalog_set.insert(extra.catalog_id.clone());
        let fallback_accessibility_role = library
            .get(&extra.ucm_id)
            .and_then(|spec| spec.contracts.accessibility.role.clone());
        let canonical = library
            .get(&extra.ucm_id)
            .map(|spec| {
                Ok::<_, String>((spec, spec.widget_contract()?, props_map_from_spec(spec)?))
            })
            .transpose()?;
        let projected = canonical.and_then(|(spec, contract, properties)| {
            contract
                .filter(|contract| contract.aliases.contains(&extra.component_type))
                .map(|contract| (spec, contract, properties))
        });
        let (properties, events, accessibility_role) = if let Some((spec, contract, canonical)) =
            projected
        {
            let missing: Vec<_> = extra
                .properties
                .iter()
                .filter(|property| !canonical.contains_key(&property.name))
                .map(|property| property.name.as_str())
                .collect();
            let mut events = extra.events.clone();
            let canonical_events: Vec<_> = contract
                .events
                .iter()
                .map(|event| event.id.clone())
                .collect();
            for event in &canonical_events {
                if !events.contains(event) {
                    events.push(event.clone());
                }
            }
            if extra.events != canonical_events {
                projection_diagnostics.push(format!(
                    "A2UI `{}` retains protocol event aliases {:?} alongside canonical UCM event IDs for `{}`: {:?}.",
                    extra.component_type, extra.events, spec.id, canonical_events
                ));
            }
            for limitation in contract
                .renderers
                .iter()
                .flat_map(|renderer| &renderer.limitations)
            {
                projection_diagnostics.push(format!(
                    "A2UI `{}` uses canonical widget `{}` with renderer limitation: {}",
                    extra.component_type, spec.id, limitation
                ));
            }
            if missing.is_empty() {
                (canonical, events, contract.accessibility.role.clone())
            } else {
                projection_diagnostics.push(format!(
                    "A2UI `{}` retains its protocol property schema because {:?} are not declared by canonical UCM widget `{}`.",
                    extra.component_type, missing, spec.id
                ));
                let properties = extra
                    .properties
                    .iter()
                    .cloned()
                    .map(|property| (property.name.clone(), property))
                    .collect();
                (properties, events, contract.accessibility.role.clone())
            }
        } else {
            let properties = extra
                .properties
                .iter()
                .cloned()
                .map(|property| (property.name.clone(), property))
                .collect();
            (
                properties,
                extra.events.clone(),
                fallback_accessibility_role,
            )
        };
        let key = component_key(&extra.catalog_id, &extra.component_type);
        components.insert(
            key,
            A2uiComponentDef {
                catalog_id: extra.catalog_id.clone(),
                component_type: extra.component_type.clone(),
                ucm_id: extra.ucm_id.clone(),
                role: extra.role.clone(),
                description: extra.description.clone(),
                accepts_children: extra.accepts_children,
                properties,
                events,
                accessibility_role,
                widget_maturity: None,
                renderer_compatibility: Vec::new(),
            },
        );
    }

    for component in components.values_mut() {
        let Some(spec) = library.get(&component.ucm_id) else {
            continue;
        };
        if let Some(contract) = spec.widget_contract()? {
            component.widget_maturity = Some(contract.maturity);
            component.renderer_compatibility = contract.renderers;
        }
    }

    let mut functions = BTreeMap::new();
    for spec in library.capabilities.values() {
        if !matches!(
            spec.kind,
            CapabilityKind::Operation | CapabilityKind::Provider | CapabilityKind::Strategy
        ) {
            continue;
        }
        let function_id = canonical_function_id(spec);
        let sensitivity = classify_capability_sensitivity(spec);
        let requires_permission = sensitivity != SensitivityClass::Benign;
        let deterministic = spec.implementations.iter().any(|im| im.deterministic);
        functions.insert(
            function_id.clone(),
            A2uiFunctionDef {
                function_id,
                catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.to_owned(),
                ucm_id: spec.id.clone(),
                description: spec.name.clone(),
                sensitivity,
                requires_permission,
                deterministic,
                input_schema: spec.contracts.input_schema.clone(),
            },
        );
    }

    let mut prompt_guidance = vec![
        format!("Emit newline-delimited JSON (JSONL) A2UI v{A2UI_PROTOCOL_VERSION} envelopes: createSurface, updateComponents, updateDataModel, deleteSurface, callRendererFunction, callAgentFunction."),
        format!("Combine '{A2UI_BASIC_CATALOG_ID}' primitives (Text, Button, TextField, Slider, CheckBox, Card, Row, Column, List) with '{A2UI_DOOFUSDOCK_CATALOG_ID}' panels, meters, rotary dials, and Hermes workflow components."),
        "Bind reactive values using RFC 6901 JSON Pointers: {\"@path\": \"/metrics/cpu_pct\"} and invoke registered functions via {\"@call\": \"dock.float_panel\", \"args\": {...}}.".into(),
        "Keep component graphs acyclic (<= 32 depth, <= 512 components per surface) and do not mutate LayoutDocument outside canonical docking Operations.".into(),
        "Sensitive renderer functions (HardwareCapture, Destructive, Network, LocalRead/Write) fail closed unless explicitly authorized via PermissionManifestEntry.".into(),
    ];
    prompt_guidance.extend(projection_diagnostics);

    let mut catalog = A2uiCatalog {
        protocol_version: A2UI_PROTOCOL_VERSION.to_owned(),
        catalogs: catalog_set.into_iter().collect(),
        components,
        functions,
        prompt_guidance,
        catalog_sha256: String::new(),
    };
    catalog.catalog_sha256 = compute_catalog_sha256(&catalog)?;
    catalog.validate()?;
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AccessibilityContract, CapabilityContracts, CapabilityImplementation, CapabilitySpec,
        StateAxisContract, UCM_SCHEMA_VERSION, WidgetContract, WidgetEventContract,
        WidgetGeometryContract, WidgetImplementationMaturity, WidgetInputKind,
        WidgetInteractionContract, WidgetPropertyConstraints, WidgetPropertySpec,
        WidgetRendererCompatibility, WidgetValueType, default_functional_capability_library,
    };

    fn library_with_widget() -> CapabilityLibrary {
        let mut library = CapabilityLibrary::new();
        let mut spec = CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.test.widget".into(),
            version: "1.0.0".into(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Test Widget".into(),
            role: Some("slider".into()),
            provides: vec!["ui.test.change".into()],
            requires: Vec::new(),
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "renderer".into(),
                symbol: Some("widgets::test".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts::default(),
            evidence: Vec::new(),
            provenance: None,
        };
        spec.set_widget_contract(&WidgetContract {
            capability_id: spec.id.clone(),
            version: spec.version.clone(),
            properties: BTreeMap::from([(
                "value".into(),
                WidgetPropertySpec {
                    name: "value".into(),
                    value_type: WidgetValueType::Number,
                    required: true,
                    bindable: true,
                    default: Some(serde_json::json!(0.5)),
                    allowed_values: Vec::new(),
                    constraints: WidgetPropertyConstraints {
                        minimum: Some(0.0),
                        maximum: Some(1.0),
                        ..Default::default()
                    },
                    description: "Normalized value".into(),
                },
            )]),
            state_axes: vec![StateAxisContract {
                dimension: "interaction".into(),
                values: vec!["idle".into()],
                mutually_exclusive: true,
            }],
            events: vec![WidgetEventContract {
                id: "ui.test.change".into(),
                payload_schema: None,
                action_capability: Some("ui.test.change".into()),
            }],
            interactions: vec![WidgetInteractionContract {
                input: WidgetInputKind::Pointer,
                event_id: "ui.test.change".into(),
                description: String::new(),
            }],
            theme_tokens: vec!["control.value".into()],
            geometry: WidgetGeometryContract::default(),
            accessibility: AccessibilityContract {
                role: Some("slider".into()),
                required_properties: vec!["valuenow".into()],
                relations: BTreeMap::new(),
            },
            aliases: vec!["LegacyWidget".into()],
            renderers: vec![WidgetRendererCompatibility {
                backend: "egui".into(),
                entry_point: "widgets::test".into(),
                maturity: WidgetImplementationMaturity::Implemented,
                limitations: Vec::new(),
            }],
            maturity: WidgetImplementationMaturity::Implemented,
            migrations: Vec::new(),
            production_readiness: Default::default(),
        })
        .unwrap();
        library.register(spec).unwrap();
        library
    }

    #[test]
    fn exported_catalog_is_deterministic_and_projects_lineage() {
        let lib = default_functional_capability_library();
        let c1 = export_a2ui_catalog(&lib, &[]).unwrap();
        let c2 = export_a2ui_catalog(&lib, &[]).unwrap();
        assert_eq!(c1.catalog_sha256, c2.catalog_sha256);
        assert_eq!(c1.protocol_version, "1.0");
        assert!(
            c1.lookup_component(A2UI_BASIC_CATALOG_ID, "Button")
                .is_some()
        );
        assert!(
            c1.lookup_component(A2UI_BASIC_CATALOG_ID, "Slider")
                .is_some()
        );
        assert!(c1.lookup_function("audio.dsp.biquad_eq").is_some());

        let capture_fn = c1.lookup_function("audio.input.capture").unwrap();
        assert_eq!(capture_fn.sensitivity, SensitivityClass::HardwareCapture);
        assert!(capture_fn.requires_permission);
    }

    #[test]
    fn exported_widget_metadata_is_derived_and_legacy_catalogs_still_deserialize() {
        let lib = library_with_widget();
        let catalog = export_a2ui_catalog(&lib, &[]).unwrap();
        let widget = catalog
            .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "LegacyWidget")
            .unwrap();
        assert_eq!(
            widget.widget_maturity,
            Some(WidgetImplementationMaturity::Implemented)
        );
        assert_eq!(widget.renderer_compatibility.len(), 1);
        assert_eq!(widget.renderer_compatibility[0].backend, "egui");

        let mut legacy_catalog = catalog.clone();
        for component in legacy_catalog.components.values_mut() {
            component.widget_maturity = None;
            component.renderer_compatibility.clear();
        }
        legacy_catalog.catalog_sha256 = compute_catalog_sha256(&legacy_catalog).unwrap();
        let legacy_json = serde_json::to_value(&legacy_catalog).unwrap();
        let restored = serde_json::from_value::<A2uiCatalog>(legacy_json).unwrap();
        assert!(restored.validate().is_ok());
    }

    #[test]
    fn extra_component_seeds_extend_catalog_cleanly() {
        let lib = default_functional_capability_library();
        let seeds = vec![A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "SpectrumDisplay".into(),
            ucm_id: "audio.fft.spectrum".into(),
            role: Some("visualization".into()),
            description: "Real-time FFT spectrum display.".into(),
            accepts_children: false,
            properties: vec![prop(
                "stream_id",
                "string",
                true,
                false,
                "Capability stream identifier.",
            )],
            events: vec![],
        }];
        let cat = export_a2ui_catalog(&lib, &seeds).unwrap();
        let spec = cat
            .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "SpectrumDisplay")
            .expect("custom seed present");
        assert_eq!(spec.ucm_id, "audio.fft.spectrum");
        assert!(spec.properties.contains_key("stream_id"));
    }

    #[test]
    fn canonical_widget_properties_and_aliases_project_to_a2ui() {
        let library = library_with_widget();
        let catalog = export_a2ui_catalog(&library, &[]).unwrap();
        let alias = catalog
            .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "LegacyWidget")
            .unwrap();
        assert_eq!(alias.ucm_id, "ui.test.widget");
        assert_eq!(alias.properties["value"].value_type, "number");
        assert!(alias.properties["value"].required);
        assert!(
            alias.properties["value"]
                .description
                .contains("UCM widget contract")
        );
        assert_eq!(alias.events, ["ui.test.change"]);
    }
}
