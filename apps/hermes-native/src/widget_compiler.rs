//! Strict compilation boundary for model-generated, declarative reusable widgets.
//!
//! This module deliberately does not install or execute generated code. It grounds
//! generation in the current shared UCM/A2UI catalog, parses a bounded package,
//! and validates the capability and surface before any later preview/approval step.

use doofusdock_core::ucm::WidgetImplementationMaturity;
use doofusdock_core::{A2uiSurfaceSnapshot, ucm::A2uiCatalog};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

pub const GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION: u32 = 1;
pub const MAX_GENERATED_WIDGET_PACKAGE_BYTES: usize = 256 * 1024;
const WIDGET_REGISTRY_DATABASE_VERSION: i64 = 1;
const WIDGET_REGISTRY_MAX_ENTRIES: usize = 1024;
const WIDGET_REGISTRY_FILENAME: &str = "widget-packages.sqlite3";
// Keep the prompt compact while grounding the mockup's common visualizations in
// the canonical catalog. Package validation still uses the complete catalog.
const GENERATION_PROMPT_EXTENSION_WIDGETS: [&str; 4] = [
    "ui.meter",
    "ui.meter_gauge",
    "ui.sparkline_card",
    "ui.telemetry.card",
];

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

/// Successful durable installation receipt. It identifies the exact UCM and
/// A2UI revisions accepted by the transactional package store.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetInstallReceipt {
    pub capability_id: String,
    pub version: String,
    pub package_sha256: String,
    pub catalog_sha256: String,
    pub registry_revision: u64,
}

/// Durable extension storage for widget capabilities and their declarative
/// surfaces. The canonical in-memory registry remains UCM `CapabilityLibrary`;
/// this store holds only user-installed capability rows and reconstructs UCM
/// entries from them on every read.
pub struct WidgetPackageRegistry {
    connection: Connection,
    database_path: PathBuf,
    base_library: doofusdock_core::ucm::CapabilityLibrary,
    catalog: A2uiCatalog,
}

impl WidgetPackageRegistry {
    /// Opens the profile-scoped durable widget store without modifying the
    /// canonical framework UCM library or any application data outside the path.
    pub fn open(
        data_directory: &Path,
        base_library: doofusdock_core::ucm::CapabilityLibrary,
        catalog: A2uiCatalog,
    ) -> Result<Self, String> {
        validate_catalog_library(&base_library, &catalog)?;
        let metadata = fs::symlink_metadata(data_directory)
            .map_err(|error| format!("inspect widget data directory: {error}"))?;
        if !metadata.is_dir() {
            return Err("Widget data directory must be an existing directory".into());
        }
        let database_path = data_directory.join(WIDGET_REGISTRY_FILENAME);
        match fs::symlink_metadata(&database_path) {
            Ok(metadata) if !metadata.file_type().is_file() => {
                return Err("Widget registry database must be a regular file".into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("inspect widget registry database: {error}")),
        }

        let connection = Connection::open(&database_path)
            .map_err(|error| format!("open widget registry database: {error}"))?;
        connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(|error| format!("set widget registry lock timeout: {error}"))?;
        connection
            .execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")
            .map_err(|error| format!("configure widget registry durability: {error}"))?;
        initialize_widget_registry(&connection)?;

        let registry = Self {
            connection,
            database_path,
            base_library,
            catalog,
        };
        registry.library()?;
        Ok(registry)
    }

    /// Returns the canonical UCM library with all installed widget capabilities
    /// validated and merged. Any corrupt, stale or colliding record fails closed.
    pub fn library(&self) -> Result<doofusdock_core::ucm::CapabilityLibrary, String> {
        load_widget_library(&self.connection, &self.base_library, &self.catalog)
    }

    /// Borrows the exact canonical catalog used to validate stored and generated widgets.
    pub fn catalog(&self) -> &A2uiCatalog {
        &self.catalog
    }

    /// Ground a user request in the current installed UCM library and the same
    /// catalog this registry validates against.
    pub fn generation_prompt(&self, request: &str) -> Result<String, String> {
        let library = self.library()?;
        generation_prompt(request, &library, &self.catalog)
    }

    /// Validates a model response against the current profile registry and the
    /// exact canonical catalog used to build its generation prompt.
    pub fn validate_candidate_json(&self, raw: &str) -> Result<ValidatedWidgetCandidate, String> {
        let library = self.library()?;
        validate_generated_widget(raw, &library, &self.catalog)
    }

    /// Revalidates the candidate under a write transaction, stores its UCM
    /// capability and surface together, then advances one registry revision.
    pub fn install(
        &mut self,
        candidate: &ValidatedWidgetCandidate,
    ) -> Result<WidgetInstallReceipt, String> {
        self.install_with_expected_revision(candidate, None)
    }

    /// Installs only if the profile registry still has the revision shown during
    /// candidate review. Validation and revision checking share the write transaction.
    pub fn install_at_revision(
        &mut self,
        candidate: &ValidatedWidgetCandidate,
        expected_revision: u64,
    ) -> Result<WidgetInstallReceipt, String> {
        self.install_with_expected_revision(candidate, Some(expected_revision))
    }

    fn install_with_expected_revision(
        &mut self,
        candidate: &ValidatedWidgetCandidate,
        expected_revision: Option<u64>,
    ) -> Result<WidgetInstallReceipt, String> {
        let expected_package_sha256 = candidate.package_sha256.clone();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("begin widget install transaction: {error}"))?;
        let current_library = load_widget_library(&transaction, &self.base_library, &self.catalog)?;
        let encoded = serde_json::to_vec(&candidate.package)
            .map_err(|error| format!("encode widget package for install: {error}"))?;
        if encoded.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
            return Err("Widget package exceeds the 256 KiB install limit".into());
        }
        let candidate = validate_generated_widget(
            std::str::from_utf8(&encoded)
                .map_err(|error| format!("widget package encoding is not UTF-8: {error}"))?,
            &current_library,
            &self.catalog,
        )?;
        if candidate.package_sha256 != expected_package_sha256 {
            return Err("Widget candidate fingerprint changed during installation".into());
        }
        let installed_count: i64 = transaction
            .query_row("SELECT COUNT(*) FROM widget_packages", [], |row| row.get(0))
            .map_err(|error| format!("count installed widget packages: {error}"))?;
        if installed_count < 0 || installed_count as usize >= WIDGET_REGISTRY_MAX_ENTRIES {
            return Err("Widget registry reached its 1024 package limit".into());
        }
        let current_revision = read_registry_revision(&transaction)?;
        if expected_revision.is_some_and(|expected| current_revision as u64 != expected) {
            return Err(format!(
                "Widget registry revision changed during review (expected {}, found {current_revision}).",
                expected_revision.unwrap_or_default()
            ));
        }
        let next_revision = current_revision
            .checked_add(1)
            .ok_or_else(|| "Widget registry revision is exhausted".to_owned())?;
        let capability = &candidate.package.capability;
        let surface = &candidate.package.surface;
        let capability_json = serde_json::to_vec(capability)
            .map_err(|error| format!("encode widget UCM capability: {error}"))?;
        let surface_json = serde_json::to_vec(surface)
            .map_err(|error| format!("encode widget A2UI surface: {error}"))?;
        transaction
            .execute(
                "INSERT INTO widget_packages \
                 (capability_id, version, capability_json, surface_json, package_sha256, catalog_sha256, installed_revision) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    capability.id,
                    capability.version,
                    capability_json,
                    surface_json,
                    candidate.package_sha256,
                    self.catalog.catalog_sha256,
                    next_revision,
                ],
            )
            .map_err(|error| format!("store widget package in canonical UCM extension table: {error}"))?;
        transaction
            .execute(
                "UPDATE widget_registry_meta SET revision=?1 WHERE singleton=1",
                [next_revision],
            )
            .map_err(|error| format!("advance widget registry revision: {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("commit widget package installation: {error}"))?;

        Ok(WidgetInstallReceipt {
            capability_id: capability.id.clone(),
            version: capability.version.clone(),
            package_sha256: candidate.package_sha256,
            catalog_sha256: self.catalog.catalog_sha256.clone(),
            registry_revision: next_revision as u64,
        })
    }

    /// Retrieves one installed declarative surface after confirming that its UCM
    /// capability remains part of the reconstructed canonical library.
    pub fn surface(&self, capability_id: &str) -> Result<Option<A2uiSurfaceSnapshot>, String> {
        let library = self.library()?;
        if library.get(capability_id).is_none() {
            return Ok(None);
        }
        let raw: Option<Vec<u8>> = self
            .connection
            .query_row(
                "SELECT surface_json FROM widget_packages WHERE capability_id=?1",
                [capability_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("read installed widget surface: {error}"))?;
        let Some(raw) = raw else {
            return Ok(None);
        };
        if raw.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
            return Err("Installed widget surface exceeds the 256 KiB limit".into());
        }
        let snapshot: A2uiSurfaceSnapshot = serde_json::from_slice(&raw)
            .map_err(|error| format!("decode installed widget surface: {error}"))?;
        snapshot
            .validate(&self.catalog)
            .map_err(|error| format!("installed widget surface failed validation: {error}"))?;
        Ok(Some(snapshot))
    }

    pub fn revision(&self) -> Result<u64, String> {
        read_registry_revision(&self.connection).map(|revision| revision as u64)
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }
}

fn validate_catalog_library(
    library: &doofusdock_core::ucm::CapabilityLibrary,
    catalog: &A2uiCatalog,
) -> Result<(), String> {
    use doofusdock_core::ucm::{MAX_UCM_CAPABILITIES, UCM_SCHEMA_VERSION};
    catalog.validate()?;
    if library.schema_version != UCM_SCHEMA_VERSION
        || library.capabilities.len() > MAX_UCM_CAPABILITIES
    {
        return Err("Canonical UCM library has an unsupported schema or size".into());
    }
    for (id, capability) in &library.capabilities {
        if id != &capability.id {
            return Err(format!(
                "Canonical UCM key '{id}' disagrees with capability ID '{}'.",
                capability.id
            ));
        }
        capability.validate()?;
    }
    Ok(())
}

fn initialize_widget_registry(connection: &Connection) -> Result<(), String> {
    let version: i64 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(|error| format!("read widget registry schema version: {error}"))?;
    if version != 0 && version != WIDGET_REGISTRY_DATABASE_VERSION {
        return Err(format!(
            "Unsupported widget registry database version {version}."
        ));
    }
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS widget_packages (\
                 capability_id TEXT PRIMARY KEY NOT NULL,\
                 version TEXT NOT NULL,\
                 capability_json BLOB NOT NULL,\
                 surface_json BLOB NOT NULL,\
                 package_sha256 TEXT NOT NULL,\
                 catalog_sha256 TEXT NOT NULL,\
                 installed_revision INTEGER NOT NULL\
             );\
             CREATE TABLE IF NOT EXISTS widget_registry_meta (\
                 singleton INTEGER PRIMARY KEY CHECK(singleton=1),\
                 revision INTEGER NOT NULL CHECK(revision>=0)\
             );\
             INSERT OR IGNORE INTO widget_registry_meta(singleton, revision) VALUES(1,0);\
             PRAGMA user_version=1;",
        )
        .map_err(|error| format!("initialize widget registry schema: {error}"))
}

fn read_registry_revision(connection: &Connection) -> Result<i64, String> {
    connection
        .query_row(
            "SELECT revision FROM widget_registry_meta WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .map_err(|error| format!("read widget registry revision: {error}"))
}

fn load_widget_library(
    connection: &Connection,
    base_library: &doofusdock_core::ucm::CapabilityLibrary,
    catalog: &A2uiCatalog,
) -> Result<doofusdock_core::ucm::CapabilityLibrary, String> {
    validate_catalog_library(base_library, catalog)?;
    let mut library = base_library.clone();
    let mut statement = connection
        .prepare(
            "SELECT capability_id, capability_json, surface_json, package_sha256, catalog_sha256 \
             FROM widget_packages ORDER BY capability_id",
        )
        .map_err(|error| format!("prepare installed widget query: {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Vec<u8>>(1)?,
                row.get::<_, Vec<u8>>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|error| format!("query installed widgets: {error}"))?;
    let mut count = 0usize;
    for row in rows {
        let (id, capability_raw, surface_raw, stored_hash, stored_catalog_hash) =
            row.map_err(|error| format!("read installed widget row: {error}"))?;
        count += 1;
        if count > WIDGET_REGISTRY_MAX_ENTRIES
            || capability_raw.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES
            || surface_raw.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES
        {
            return Err("Installed widget registry exceeds its entry or byte limit".into());
        }
        let capability: doofusdock_core::ucm::CapabilitySpec =
            serde_json::from_slice(&capability_raw)
                .map_err(|error| format!("decode installed widget UCM capability: {error}"))?;
        let surface: A2uiSurfaceSnapshot = serde_json::from_slice(&surface_raw)
            .map_err(|error| format!("decode installed widget A2UI surface: {error}"))?;
        if capability.id != id || stored_catalog_hash != catalog.catalog_sha256 {
            return Err(format!(
                "Installed widget '{id}' has mismatched identity or stale catalog metadata."
            ));
        }
        let package = GeneratedWidgetPackage {
            schema_version: GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION,
            capability,
            surface,
        };
        let validated = validate_generated_widget(
            &serde_json::to_string(&package).map_err(|error| error.to_string())?,
            &library,
            catalog,
        )?;
        if validated.package_sha256 != stored_hash {
            return Err(format!(
                "Installed widget '{id}' package fingerprint does not match its stored receipt."
            ));
        }
        library
            .register(validated.package.capability)
            .map_err(|error| format!("register installed widget '{id}' in UCM library: {error}"))?;
    }
    Ok(library)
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
    let capability_template = generation_capability_template(library)?;

    let mut components = Vec::new();
    for component in catalog.components.values().filter(|component| {
        component.catalog_id == "basic_catalog"
            || (component.catalog_id == "doofusdock_catalog"
                && GENERATION_PROMPT_EXTENSION_WIDGETS.contains(&component.ucm_id.as_str()))
    }) {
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
                && capability.id.starts_with("user.widget.")
        })
        .map(|capability| capability.id.as_str())
        .collect::<Vec<_>>();

    Ok(format!(
        "Create one reusable declarative widget package for this request:\n{request}\n\
         Return exactly one `doofus-widget-package-json` fenced block containing only JSON matching GeneratedWidgetPackage schema version 1.\n\
         Use this valid canonical UCM capability shape; replace its identity and keep capability version, widget-contract version, and capability_id identical. Preserve the x-doofusdock-widget extension and empty execution/evidence fields:\n{capability_template}\n\
         Prefer these catalog components and their listed properties; do not invent component schemas:\n{}\n\
         The surface must use catalog_sha256={} and only basic_catalog or doofusdock_catalog. The full catalog remains the validation authority.\n\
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

/// Provide the model with a real, minimally declared widget capability shape from
/// the canonical library. This is generation context only; validation still
/// decodes and validates every returned field independently.
fn generation_capability_template(
    library: &doofusdock_core::ucm::CapabilityLibrary,
) -> Result<String, String> {
    use doofusdock_core::ucm::{CapabilityDomain, CapabilityKind};

    let mut capability = library
        .capabilities
        .values()
        .find(|candidate| {
            candidate.domain == CapabilityDomain::Ui
                && candidate.kind == CapabilityKind::Component
                && candidate.widget_contract().ok().flatten().is_some()
        })
        .cloned()
        .ok_or_else(|| "Canonical UCM library has no widget capability template.".to_owned())?;
    let mut contract = capability
        .widget_contract()?
        .ok_or_else(|| "Canonical UCM widget template disappeared during lookup.".to_owned())?;
    capability.id = "user.widget.example".into();
    capability.version = "1.0.0".into();
    capability.name = "Example reusable widget".into();
    capability.provides.clear();
    capability.requires.clear();
    capability.implementations.clear();
    capability.evidence.clear();
    capability.provenance = None;
    capability.contracts.required_operations.clear();
    contract.capability_id = capability.id.clone();
    contract.version = capability.version.clone();
    contract.events.clear();
    contract.interactions.clear();
    contract.renderers.clear();
    contract.maturity = WidgetImplementationMaturity::Declared;
    capability
        .set_widget_contract(&contract)
        .map_err(|error| format!("prepare canonical widget capability template: {error}"))?;
    serde_json::to_string_pretty(&capability)
        .map_err(|error| format!("serialize canonical widget capability template: {error}"))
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
        || !capability.provides.is_empty()
        || !capability.implementations.is_empty()
        || !capability.evidence.is_empty()
        || capability.provenance.is_some()
    {
        return Err(
            "Generated widget candidates cannot declare dependencies, provided-capability claims, implementations, evidence, provenance, executable actions, or required operations."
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
    use std::sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    };

    static TEST_DIRECTORY_SEQUENCE: AtomicU64 = AtomicU64::new(1);
    static TEST_CATALOG: OnceLock<doofusdock_core::ucm::A2uiCatalog> = OnceLock::new();
    static TEST_LIBRARY: OnceLock<doofusdock_core::ucm::CapabilityLibrary> = OnceLock::new();

    fn catalog() -> doofusdock_core::ucm::A2uiCatalog {
        TEST_CATALOG
            .get_or_init(|| {
                doofusdock_core::export_doofusdock_a2ui_catalog().expect("canonical catalog")
            })
            .clone()
    }

    fn library() -> doofusdock_core::ucm::CapabilityLibrary {
        TEST_LIBRARY
            .get_or_init(|| {
                doofusdock_core::discover_doofusdock_a2ui_capability_library()
                    .expect("canonical UCM library")
            })
            .clone()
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
        capability.provides.clear();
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

    fn validated_fixture_candidate() -> ValidatedWidgetCandidate {
        let catalog = catalog();
        validate_generated_widget(&package_json().to_string(), &library(), &catalog).unwrap()
    }

    fn temporary_registry_directory() -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "doofus-widget-registry-{}-{}",
            std::process::id(),
            TEST_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&directory).expect("create isolated widget registry directory");
        directory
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

        let mut value = package_json();
        value["capability"]["provides"] = json!(["host.execute"]);
        assert!(
            validate_generated_widget(&value.to_string(), &library, &catalog)
                .unwrap_err()
                .contains("provided-capability claims")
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

    #[test]
    fn registry_install_is_atomic_revisioned_and_survives_reopen() {
        let directory = temporary_registry_directory();
        let catalog = catalog();
        let base_library = library();
        let candidate = validated_fixture_candidate();
        let receipt;
        {
            let mut registry =
                WidgetPackageRegistry::open(&directory, base_library.clone(), catalog.clone())
                    .unwrap();
            receipt = registry.install(&candidate).unwrap();
            assert_eq!(receipt.registry_revision, 1);
            assert_eq!(registry.revision().unwrap(), 1);
            assert!(
                registry
                    .library()
                    .unwrap()
                    .get("user.widget.fixture")
                    .is_some()
            );
            assert_eq!(
                registry
                    .surface("user.widget.fixture")
                    .unwrap()
                    .unwrap()
                    .surface_id,
                "fixture_surface"
            );

            let duplicate_error = registry.install(&candidate).unwrap_err();
            assert!(duplicate_error.contains("already exists in the canonical UCM library"));
            assert_eq!(registry.revision().unwrap(), 1);
        }
        {
            let registry = WidgetPackageRegistry::open(&directory, base_library, catalog).unwrap();
            assert_eq!(registry.revision().unwrap(), receipt.registry_revision);
            assert_eq!(
                registry
                    .library()
                    .unwrap()
                    .get("user.widget.fixture")
                    .unwrap()
                    .version,
                receipt.version
            );
            assert_eq!(
                registry
                    .surface("user.widget.fixture")
                    .unwrap()
                    .unwrap()
                    .title,
                "Fixture widget"
            );
        }
        std::fs::remove_dir_all(directory).expect("remove isolated widget registry");
    }

    #[test]
    fn rejected_registry_install_does_not_advance_revision_or_leave_a_package() {
        let directory = temporary_registry_directory();
        let catalog = catalog();
        let mut registry = WidgetPackageRegistry::open(&directory, library(), catalog).unwrap();
        let mut candidate = validated_fixture_candidate();
        candidate.package_sha256 = "tampered".into();
        assert!(
            registry
                .install(&candidate)
                .unwrap_err()
                .contains("fingerprint changed")
        );
        assert_eq!(registry.revision().unwrap(), 0);
        assert!(
            registry
                .library()
                .unwrap()
                .get("user.widget.fixture")
                .is_none()
        );
        drop(registry);
        std::fs::remove_dir_all(directory).expect("remove isolated widget registry");
    }

    #[test]
    fn registry_fails_closed_when_a_persisted_package_fingerprint_is_corrupt() {
        let directory = temporary_registry_directory();
        let catalog = catalog();
        let mut registry = WidgetPackageRegistry::open(&directory, library(), catalog).unwrap();
        registry.install(&validated_fixture_candidate()).unwrap();
        registry
            .connection
            .execute(
                "UPDATE widget_packages SET package_sha256='corrupt' WHERE capability_id='user.widget.fixture'",
                [],
            )
            .unwrap();
        assert!(
            registry
                .library()
                .unwrap_err()
                .contains("fingerprint does not match")
        );
        drop(registry);
        std::fs::remove_dir_all(directory).expect("remove isolated widget registry");
    }
}
