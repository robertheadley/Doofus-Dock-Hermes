//! Strict compilation boundary for model-generated, declarative reusable widgets.
//!
//! This module deliberately does not install or execute generated code. It grounds
//! generation in the current shared UCM/A2UI catalog, parses a bounded package,
//! and validates the capability and surface before any later preview/approval step.

use doofusdock_core::ucm::WidgetImplementationMaturity;
use doofusdock_core::{A2uiSurfaceSnapshot, ucm::A2uiCatalog};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION: u32 = 1;
pub const MAX_GENERATED_WIDGET_PACKAGE_BYTES: usize = 256 * 1024;

/// Untrusted JSON returned by the model for one declarative widget candidate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratedWidgetPackage {
    pub schema_version: u32,
    pub capability: doofusdock_core::ucm::CapabilitySpec,
    pub surface: A2uiSurfaceSnapshot,
}

/// A candidate that passed catalog, UCM, and non-executable-surface checks.
#[derive(Clone, Debug, PartialEq)]
pub struct ValidatedWidgetCandidate {
    pub package: GeneratedWidgetPackage,
    pub package_sha256: String,
    pub referenced_components: Vec<String>,
}

/// Build a generation prompt from the actual canonical catalog available to this host.
/// The model receives component and property names as context, but that context is
/// never treated as validation; `validate_generated_widget` remains authoritative.
pub fn generation_prompt(
    request: &str,
    library: &doofusdock_core::ucm::CapabilityLibrary,
    catalog: &A2uiCatalog,
) -> Result<String, String> {
    let request = request.trim();
    if request.is_empty() || request.chars().count() > 8_000 {
        return Err("Widget request must contain 1..=8000 characters.".into());
    }
    catalog.validate()?;

    let mut components = Vec::new();
    for component in catalog.components.values() {
        let properties = component
            .properties
            .values()
            .map(|property| {
                format!(
                    "{}:{}{}",
                    property.name,
                    property.value_type,
                    if property.required { " required" } else { "" }
                )
            })
            .collect::<Vec<_>>();
        components.push(format!(
            "{}::{} [{}] children={}",
            component.catalog_id,
            component.component_type,
            properties.join(", "),
            component.accepts_children
        ));
    }
    components.sort();
    let existing_widget_ids = library
        .capabilities
        .values()
        .filter(|capability| {
            capability.domain == doofusdock_core::ucm::CapabilityDomain::Ui
                && capability.kind == doofusdock_core::ucm::CapabilityKind::Component
        })
        .map(|capability| capability.id.as_str())
        .collect::<Vec<_>>();

    Ok(format!(
        "Create one reusable declarative widget package for this request:\n{request}\n\
         Return only JSON matching GeneratedWidgetPackage schema version 1.\n\
         Use only these catalog components and their listed properties:\n{}\n\
         The surface must use catalog_sha256={} and only basic_catalog or doofusdock_catalog.\n\
         Do not include permissions, renderer calls, agent calls, executable code, scripts, URLs, or external resources.\n\
         Use @path bindings only for values in the surface data_model. Mark simulated values explicitly in fixtures; production data must remain unavailable until an authoritative host data source is bound.\n\
         The capability must be a user.widget.* UI component with a valid x-doofusdock-widget contract.\n\
         Do not reuse an existing capability ID: {}\n\
         Model output is untrusted and will be validated; do not claim implementation or production readiness.",
        components.join("\n"),
        catalog.catalog_sha256,
        existing_widget_ids.join(", ")
    ))
}

/// Parse and validate a model candidate against the current canonical catalog.
pub fn validate_generated_widget(
    raw: &str,
    library: &doofusdock_core::ucm::CapabilityLibrary,
    catalog: &A2uiCatalog,
) -> Result<ValidatedWidgetCandidate, String> {
    if raw.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
        return Err(format!(
            "Generated widget package is {} bytes; limit is {MAX_GENERATED_WIDGET_PACKAGE_BYTES}.",
            raw.len()
        ));
    }
    catalog.validate()?;
    let package: GeneratedWidgetPackage = serde_json::from_str(raw)
        .map_err(|error| format!("Invalid generated widget package: {error}"))?;
    if package.schema_version != GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported generated widget package schema {}; expected {GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION}.",
            package.schema_version
        ));
    }

    let capability = &package.capability;
    capability.validate()?;
    if capability.domain != doofusdock_core::ucm::CapabilityDomain::Ui
        || capability.kind != doofusdock_core::ucm::CapabilityKind::Component
        || !capability.id.starts_with("user.widget.")
    {
        return Err(
            "Generated widgets must be user.widget.* capabilities in the UI component domain."
                .into(),
        );
    }
    if library.get(&capability.id).is_some() {
        return Err(format!(
            "Generated widget capability ID '{}' already exists in the canonical UCM library.",
            capability.id
        ));
    }
    let widget_contract = capability.widget_contract()?.ok_or_else(|| {
        "Generated widget capability is missing x-doofusdock-widget metadata.".to_owned()
    })?;
    if !matches!(
        widget_contract.maturity,
        WidgetImplementationMaturity::Declared | WidgetImplementationMaturity::Experimental
    ) {
        return Err("Generated widget candidates must remain Declared or Experimental.".into());
    }
    if widget_contract
        .events
        .iter()
        .any(|event| event.action_capability.is_some())
        || !capability.contracts.required_operations.is_empty()
        || !capability.requires.is_empty()
        || !capability.implementations.is_empty()
        || !capability.evidence.is_empty()
        || capability.provenance.is_some()
    {
        return Err(
            "Generated widget candidates cannot declare dependencies, implementations, evidence, provenance, executable actions, or required operations."
                .into(),
        );
    }

    if package.surface.catalog_sha256 != catalog.catalog_sha256 {
        return Err("Generated widget surface was built for a stale A2UI catalog.".into());
    }
    if !package.surface.permissions.is_empty() {
        return Err("Generated widget candidates cannot declare permissions.".into());
    }
    package
        .surface
        .validate(catalog)
        .map_err(|error| format!("Generated widget surface failed validation: {error}"))?;

    let mut referenced_components = BTreeSet::new();
    for node in &package.surface.components {
        let component = catalog
            .lookup_component(&node.catalog_id, &node.component_type)
            .ok_or_else(|| {
                format!(
                    "Generated widget references unavailable component '{}::{}'.",
                    node.catalog_id, node.component_type
                )
            })?;
        referenced_components.insert(format!("{}::{}", node.catalog_id, node.component_type));
        if node.props.values().any(contains_renderer_call) {
            return Err(format!(
                "Generated widget component '{}::{}' contains a renderer or agent call.",
                node.catalog_id, node.component_type
            ));
        }
        if !component.accepts_children && !node.children.is_empty() {
            return Err(format!(
                "Generated widget component '{}::{}' cannot contain children.",
                node.catalog_id, node.component_type
            ));
        }
    }

    let canonical = serde_json::to_vec(&package).map_err(|error| error.to_string())?;
    let package_sha256 = sha256_hex(&canonical);
    Ok(ValidatedWidgetCandidate {
        package,
        package_sha256,
        referenced_components: referenced_components.into_iter().collect(),
    })
}

fn contains_renderer_call(value: &doofusdock_core::A2uiBoundValue) -> bool {
    use doofusdock_core::A2uiBoundValue;
    match value {
        A2uiBoundValue::Call { .. } => true,
        A2uiBoundValue::Literal(value) => json_contains_call_marker(value),
        A2uiBoundValue::Path { .. } => false,
    }
}

fn json_contains_call_marker(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Array(items) => items.iter().any(json_contains_call_marker),
        serde_json::Value::Object(map) => {
            map.contains_key("@call") || map.values().any(json_contains_call_marker)
        }
        _ => false,
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::ucm::{CapabilityDomain, CapabilityKind};
    use serde_json::json;

    fn catalog() -> doofusdock_core::ucm::A2uiCatalog {
        doofusdock_core::export_doofusdock_a2ui_catalog().expect("canonical catalog")
    }

    fn library() -> doofusdock_core::ucm::CapabilityLibrary {
        doofusdock_core::discover_doofusdock_a2ui_capability_library()
            .expect("canonical UCM library")
    }

    fn package_json() -> serde_json::Value {
        let catalog = catalog();
        let library = library();
        let mut capability = library
            .capabilities
            .values()
            .find(|candidate| {
                candidate.domain == CapabilityDomain::Ui
                    && candidate.kind == CapabilityKind::Component
                    && candidate.widget_contract().ok().flatten().is_some()
            })
            .expect("catalog contains a widget contract")
            .clone();
        let mut contract = capability.widget_contract().unwrap().unwrap();
        contract.events.clear();
        contract.interactions.clear();
        contract.renderers.clear();
        contract.maturity = WidgetImplementationMaturity::Declared;
        capability.id = "user.widget.fixture".into();
        capability.name = "Fixture Widget".into();
        capability.contracts.required_operations.clear();
        capability.requires.clear();
        capability.implementations.clear();
        capability.evidence.clear();
        capability.provenance = None;
        capability
            .set_widget_contract(&doofusdock_core::ucm::WidgetContract {
                capability_id: capability.id.clone(),
                ..contract
            })
            .unwrap();

        json!({
            "schema_version": 1,
            "capability": capability,
            "surface": {
                "schema_version": 1,
                "protocol_version": doofusdock_core::ucm::A2UI_PROTOCOL_VERSION,
                "catalog_sha256": catalog.catalog_sha256,
                "surface_id": "fixture_surface",
                "title": "Fixture widget",
                "catalog_ids": ["basic_catalog"],
                "root_id": "root",
                "components": [{
                    "id": "root",
                    "catalog_id": "basic_catalog",
                    "component_type": "Column",
                    "props": {},
                    "children": []
                }],
                "data_model": {},
                "permissions": []
            }
        })
    }

    #[test]
    fn prompt_is_grounded_in_current_catalog_and_rejects_empty_request() {
        let catalog = catalog();
        let library = library();
        let prompt = generation_prompt("Build a GPU monitor", &library, &catalog).unwrap();
        assert!(prompt.contains("basic_catalog::"));
        assert!(prompt.contains(&catalog.catalog_sha256));
        assert!(generation_prompt(" ", &library, &catalog).is_err());
    }

    #[test]
    fn validates_widget_contract_and_hashes_deterministically() {
        let catalog = catalog();
        let library = library();
        let raw = package_json().to_string();
        let first = validate_generated_widget(&raw, &library, &catalog).unwrap();
        let second = validate_generated_widget(&raw, &library, &catalog).unwrap();
        assert_eq!(first.package_sha256, second.package_sha256);
        assert_eq!(first.referenced_components, vec!["basic_catalog::Column"]);
    }

    #[test]
    fn rejects_permissions_executable_calls_and_stale_catalog() {
        let catalog = catalog();
        let library = library();
        let mut value = package_json();
        value["surface"]["permissions"] = json!([{
            "permission_id":"host.local.read",
            "sensitivity":"local_read",
            "policy":"prompt_required",
            "justification":"fixture"
        }]);
        assert!(
            validate_generated_widget(&value.to_string(), &library, &catalog)
                .unwrap_err()
                .contains("cannot declare permissions")
        );

        let mut value = package_json();
        value["surface"]["catalog_sha256"] = json!("stale");
        assert!(
            validate_generated_widget(&value.to_string(), &library, &catalog)
                .unwrap_err()
                .contains("stale A2UI catalog")
        );

        let mut value = package_json();
        value["surface"]["components"][0]["props"] = json!({
            "onClick": {"@call":"agent.run"}
        });
        assert!(
            validate_generated_widget(&value.to_string(), &library, &catalog)
                .unwrap_err()
                .contains("renderer or agent call")
        );

        let mut value = package_json();
        value["capability"]["requires"] = json!(["missing.capability"]);
        assert!(
            validate_generated_widget(&value.to_string(), &library, &catalog)
                .unwrap_err()
                .contains("cannot declare dependencies")
        );
    }

    #[test]
    fn rejects_unknown_fields_wrong_identity_and_oversized_candidates() {
        let catalog = catalog();
        let library = library();
        let mut value = package_json();
        value["untrusted_extra"] = json!(true);
        assert!(validate_generated_widget(&value.to_string(), &library, &catalog).is_err());

        let mut value = package_json();
        value["capability"]["id"] = json!("ui.widget.not_user_owned");
        assert!(
            validate_generated_widget(&value.to_string(), &library, &catalog)
                .unwrap_err()
                .contains("user.widget.*")
        );

        let oversized = " ".repeat(MAX_GENERATED_WIDGET_PACKAGE_BYTES + 1);
        assert!(
            validate_generated_widget(&oversized, &library, &catalog)
                .unwrap_err()
                .contains("limit is")
        );
    }

    #[test]
    fn rejects_candidate_id_already_registered_in_canonical_ucm() {
        let catalog = catalog();
        let mut library = library();
        let value = package_json();
        let candidate: GeneratedWidgetPackage =
            serde_json::from_value(value.clone()).expect("valid fixture package");
        library.register(candidate.capability).unwrap();
        assert!(
            validate_generated_widget(&value.to_string(), &library, &catalog)
                .unwrap_err()
                .contains("already exists in the canonical UCM library")
        );
    }
}
