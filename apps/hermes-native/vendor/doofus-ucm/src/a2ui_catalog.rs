//! Deterministic A2UI v1.0 catalog projection from UCM `CapabilityLibrary`.
//!
//! Zero GUI or windowing dependencies: all A2UI `basic_catalog` and
//! `doofusdock_catalog` components and callable functions are derived directly
//! from canonical UCM `CapabilitySpec` entries plus structured extension seeds so
//! no hand-maintained duplicate catalog schema can drift.

use crate::{
    CapabilityDomain, CapabilityKind, CapabilityLibrary, CapabilitySpec, SensitivityClass,
    sha256_hex,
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
            &resolve_lineage(library, &["ui.statusbar"], "ucm.a2ui.basic.text"),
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
            &resolve_lineage(library, &["ui.docking.panel"], "ucm.a2ui.basic.column"),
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
            &resolve_lineage(library, &["ui.docking.container"], "ucm.a2ui.basic.list"),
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
        "ui.docking.tab" => "Tabs".into(),
        "ui.docking.container" => "DockingContainer".into(),
        "ui.docking.splitter" => "Splitter".into(),
        "ui.button" => "ThemedButton".into(),
        "ui.window_control" => "WindowControl".into(),
        "ui.checkbox" => "ThemedCheckBox".into(),
        "ui.radio" => "RadioGroup".into(),
        "ui.dropdown" => "Dropdown".into(),
        "ui.text_input" => "ThemedTextInput".into(),
        "ui.slider" => "ThemedSlider".into(),
        "ui.rotary_dial" => "RotaryDial".into(),
        "ui.meter" => "LevelMeter".into(),
        "ui.toolbar" => "Toolbar".into(),
        "ui.statusbar" => "StatusBar".into(),
        "ui.menu_bar" => "MenuBar".into(),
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

fn props_map_from_spec(spec: &CapabilitySpec) -> BTreeMap<String, A2uiPropertyDef> {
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
    map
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

    for seed_item in standard_basic_catalog_seeds(library) {
        let mut properties = BTreeMap::new();
        for p in seed_item.properties {
            properties.insert(p.name.clone(), p);
        }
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
                events: seed_item.events,
                accessibility_role: None,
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
                properties: props_map_from_spec(spec),
                events: spec.provides.clone(),
                accessibility_role: spec.contracts.accessibility.role.clone(),
            },
        );
    }

    for extra in extra_components {
        if extra.catalog_id.trim().is_empty() || extra.component_type.trim().is_empty() {
            return Err(
                "Extra A2UI component seed requires non-empty catalog_id and component_type."
                    .into(),
            );
        }
        catalog_set.insert(extra.catalog_id.clone());
        let mut properties = BTreeMap::new();
        for p in &extra.properties {
            properties.insert(p.name.clone(), p.clone());
        }
        let key = component_key(&extra.catalog_id, &extra.component_type);
        let accessibility_role = library
            .get(&extra.ucm_id)
            .and_then(|spec| spec.contracts.accessibility.role.clone());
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
                events: extra.events.clone(),
                accessibility_role,
            },
        );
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

    let prompt_guidance = vec![
        format!("Emit newline-delimited JSON (JSONL) A2UI v{A2UI_PROTOCOL_VERSION} envelopes: createSurface, updateComponents, updateDataModel, deleteSurface, callRendererFunction, callAgentFunction."),
        format!("Combine '{A2UI_BASIC_CATALOG_ID}' primitives (Text, Button, TextField, Slider, CheckBox, Card, Row, Column, List) with '{A2UI_DOOFUSDOCK_CATALOG_ID}' panels, meters, rotary dials, and Hermes workflow components."),
        "Bind reactive values using RFC 6901 JSON Pointers: {\"@path\": \"/metrics/cpu_pct\"} and invoke registered functions via {\"@call\": \"dock.float_panel\", \"args\": {...}}.".into(),
        "Keep component graphs acyclic (<= 32 depth, <= 512 components per surface) and do not mutate LayoutDocument outside canonical docking Operations.".into(),
        "Sensitive renderer functions (HardwareCapture, Destructive, Network, LocalRead/Write) fail closed unless explicitly authorized via PermissionManifestEntry.".into(),
    ];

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
    use crate::default_functional_capability_library;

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
}
