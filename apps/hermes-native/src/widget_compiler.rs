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
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

pub const GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION: u32 = 1;
pub const MAX_GENERATED_WIDGET_PACKAGE_BYTES: usize = 256 * 1024;
/// Maximum capability ID length accepted by the canonical UCM contract.
pub const MAX_WIDGET_ID_BYTES: usize = 256;
const WIDGET_REGISTRY_DATABASE_VERSION: i64 = 3;
const WIDGET_REGISTRY_MAX_ENTRIES: usize = 1024;
const WIDGET_REGISTRY_MAX_HISTORY_ENTRIES: usize = 8192;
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
    // Read-only projections derived from the authoritative profile UCM library.
    discovery: RefCell<Option<(u64, BTreeMap<String, WidgetDiscovery>)>>,
}

/// Shared catalog and URNE identities for an installed declarative widget.
/// The package retains its original base-catalog fingerprint for persistence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetDiscovery {
    pub capability_id: String,
    pub version: String,
    pub catalog_sha256: String,
    pub a2ui_components: Vec<String>,
    pub urne_node_id: String,
    pub urne_state: String,
}

/// Read-only installed definition for agent and studio consumers. The package
/// contains declared defaults, never the user's saved interaction values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WidgetInspection {
    #[serde(flatten)]
    pub discovery: WidgetDiscovery,
    pub package: GeneratedWidgetPackage,
}

/// A bounded semantic summary of the declared surface changes for review.
/// User interaction values are never included.
pub fn surface_change_summary(
    before: &A2uiSurfaceSnapshot,
    after: &A2uiSurfaceSnapshot,
) -> Vec<String> {
    let old: BTreeMap<_, _> = before.components.iter().map(|n| (&n.id, n)).collect();
    let new: BTreeMap<_, _> = after.components.iter().map(|n| (&n.id, n)).collect();
    let mut changes = Vec::new();
    if before.root_id != after.root_id || before.title != after.title {
        changes.push("Surface title or root changed".into());
    }
    for (id, node) in &new {
        match old.get(id) {
            None => changes.push(format!("Added {} · {}", id, node.component_type)),
            Some(prior) if *prior != *node => {
                changes.push(format!("Changed {} · {}", id, node.component_type))
            }
            _ => {}
        }
    }
    for (id, node) in &old {
        if !new.contains_key(id) {
            changes.push(format!("Removed {} · {}", id, node.component_type));
        }
    }
    if before.data_model != after.data_model {
        changes.push("Declared data defaults changed".into());
    }
    if changes.len() > 24 {
        let remaining = changes.len() - 24;
        changes.truncate(24);
        changes.push(format!("{remaining} additional changes"));
    }
    changes
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetDiscoveryPage {
    pub registry_revision: u64,
    pub entries: Vec<WidgetDiscovery>,
    pub next: Option<String>,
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
            discovery: RefCell::new(None),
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

    /// Discover an installed widget through the shared UCM, A2UI and URNE
    /// projections. Rebuild only when the durable registry revision changes.
    pub fn widget_discovery(&self, id: &str) -> Result<WidgetDiscovery, String> {
        if !self.is_installed_widget(id)? {
            return Err(format!("Widget '{id}' is not installed in this profile."));
        }
        let revision = self.revision()?;
        let mut cache = self.discovery.borrow_mut();
        if cache.as_ref().is_none_or(|(cached, _)| *cached != revision) {
            let entries = self.build_widget_discovery()?;
            if self.revision()? != revision {
                return Err("Widget registry changed during discovery; retry.".into());
            }
            *cache = Some((revision, entries));
        }
        cache
            .as_ref()
            .expect("discovery cache initialized")
            .1
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Widget '{id}' is missing from the shared projections."))
    }

    fn build_widget_discovery(&self) -> Result<BTreeMap<String, WidgetDiscovery>, String> {
        let library = self.library()?;
        let mut statement = self
            .connection
            .prepare("SELECT capability_id FROM widget_packages ORDER BY capability_id")
            .map_err(|error| format!("prepare installed widget discovery: {error}"))?;
        let ids = statement
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|error| format!("query installed widget discovery: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("read installed widget discovery: {error}"))?;
        let installed = ids
            .iter()
            .map(|id| {
                library
                    .get(id)
                    .cloned()
                    .ok_or_else(|| format!("Installed widget '{id}' is missing from UCM."))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let catalog = doofusdock_core::export_doofusdock_a2ui_catalog_with_capabilities(&installed)
            .map_err(|error| format!("project profile A2UI catalog: {error}"))?;
        catalog.validate()?;
        let projection = doofusdock_core::project_ucm_to_urne(&library, None)
            .map_err(|error| format!("project profile UCM into URNE: {error}"))?;
        doofusdock_core::validate_a2ui_urne_projection(&projection)?;
        let mut entries = BTreeMap::new();
        for capability in installed {
            let components = catalog
                .components
                .values()
                .filter(|component| component.ucm_id == capability.id)
                .map(|component| format!("{}::{}", component.catalog_id, component.component_type))
                .collect::<Vec<_>>();
            if components.is_empty() {
                return Err(format!(
                    "Widget '{}' has no A2UI catalog entry.",
                    capability.id
                ));
            }
            let node = projection
                .nodes
                .iter()
                .find(|node| node.node_type == "ucm_capability" && node.source_ref == capability.id)
                .ok_or_else(|| {
                    format!("Widget '{}' has no URNE capability node.", capability.id)
                })?;
            entries.insert(
                capability.id.clone(),
                WidgetDiscovery {
                    capability_id: capability.id,
                    version: capability.version,
                    catalog_sha256: catalog.catalog_sha256.clone(),
                    a2ui_components: components,
                    urne_node_id: node.id.clone(),
                    urne_state: node.state.clone(),
                },
            );
        }
        Ok(entries)
    }

    /// Page the current shared projections for read-only agent and inspector use.
    /// A revision fence prevents combining pages from different installations.
    pub fn widget_discovery_page(
        &self,
        after: Option<&str>,
        limit: usize,
        expected_revision: Option<u64>,
    ) -> Result<WidgetDiscoveryPage, String> {
        if !(1..=50).contains(&limit) || after.is_some_and(|id| id.len() > MAX_WIDGET_ID_BYTES) {
            return Err("Widget discovery requires a limit of 1..=50 and a bounded cursor.".into());
        }
        let revision = self.revision()?;
        if expected_revision.is_some_and(|expected| expected != revision) {
            return Err("Widget registry revision changed; restart discovery.".into());
        }
        let mut cache = self.discovery.borrow_mut();
        if cache.as_ref().is_none_or(|(cached, _)| *cached != revision) {
            let entries = self.build_widget_discovery()?;
            if self.revision()? != revision {
                return Err("Widget registry changed during discovery; retry.".into());
            }
            *cache = Some((revision, entries));
        }
        let entries = &cache.as_ref().expect("discovery cache initialized").1;
        let mut page = entries
            .values()
            .filter(|entry| after.is_none_or(|cursor| entry.capability_id.as_str() > cursor))
            .take(limit + 1)
            .cloned()
            .collect::<Vec<_>>();
        let next = if page.len() > limit {
            page.pop();
            page.last().map(|entry| entry.capability_id.clone())
        } else {
            None
        };
        Ok(WidgetDiscoveryPage {
            registry_revision: revision,
            entries: page,
            next,
        })
    }

    /// Inspect the canonical definition without exposing saved user values.
    pub fn inspect_widget(&self, id: &str) -> Result<WidgetInspection, String> {
        let revision = self.revision()?;
        let discovery = self.widget_discovery(id)?;
        let library = self.library()?;
        let capability = library
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Widget '{id}' is missing from UCM."))?;
        let surface = self
            .surface(id)?
            .ok_or_else(|| format!("Widget '{id}' has no installed surface."))?;
        if self.revision()? != revision {
            return Err("Widget registry changed during inspection; retry.".into());
        }
        Ok(WidgetInspection {
            discovery,
            package: GeneratedWidgetPackage {
                schema_version: GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION,
                capability,
                surface,
            },
        })
    }

    /// Ground a user request in the current installed UCM library and the same
    /// catalog this registry validates against.
    pub fn generation_prompt(&self, request: &str) -> Result<String, String> {
        let library = self.library()?;
        let mut prompt = generation_prompt(request, &library, &self.catalog)?;
        // Give the agent the same discoverable identities shown in the inspector.
        // Limit context size for large profiles; the read-only API supports paging.
        if library
            .capabilities
            .keys()
            .any(|id| id.starts_with("user.widget."))
        {
            let page = self.widget_discovery_page(None, 20, None)?;
            let encoded = serde_json::to_string(&page)
                .map_err(|error| format!("Encode widget discovery context: {error}"))?;
            prompt.push_str("\nInstalled widget discovery (read-only): ");
            prompt.push_str(&encoded);
            prompt.push_str("\nUse these UCM IDs to identify existing widgets. A2UI and URNE entries are derived projections. Catalog presence does not imply a native renderer.\n");
        }
        Ok(prompt)
    }

    /// Ground an update in one installed definition without exposing saved user state.
    pub fn update_generation_prompt(
        &self,
        request: &str,
        capability_id: &str,
    ) -> Result<String, String> {
        if !capability_id.starts_with("user.widget.") || !self.is_installed_widget(capability_id)? {
            return Err("Select one installed user.widget.* package to update.".into());
        }
        let library = self.library()?;
        let capability = library
            .get(capability_id)
            .ok_or_else(|| format!("Installed widget '{capability_id}' is missing from UCM."))?;
        let surface = self
            .surface(capability_id)?
            .ok_or_else(|| format!("Installed widget '{capability_id}' has no surface."))?;
        let definition = serde_json::json!({
            "schema_version": GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION,
            "capability": capability,
            "surface": surface
        });
        let encoded = serde_json::to_vec(&definition)
            .map_err(|error| format!("encode installed widget definition: {error}"))?;
        if encoded.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
            return Err(
                "Installed widget definition is too large to include in an update prompt.".into(),
            );
        }
        let definition = String::from_utf8(encoded)
            .map_err(|error| format!("installed widget definition is not UTF-8: {error}"))?;
        let next_version = next_widget_patch_version(&capability.version)?;
        let request = request.trim();
        if request.is_empty() || request.chars().count() > 8_000 {
            return Err("Widget request must contain 1..=8000 characters.".into());
        }
        self.catalog.validate()?;
        let mut components = self
            .catalog
            .components
            .values()
            .filter(|component| {
                component.catalog_id == "basic_catalog"
                    || (component.catalog_id == "doofusdock_catalog"
                        && GENERATION_PROMPT_EXTENSION_WIDGETS.contains(&component.ucm_id.as_str()))
            })
            .map(|component| format!("{}::{}", component.catalog_id, component.component_type))
            .collect::<Vec<_>>();
        components.sort();
        Ok(format!(
            r#"UPDATE MODE: Modify the installed widget JSON below for this request.
Request: {request}
Return exactly one doofus-widget-package-json fenced block containing JSON only.
Copy the entire installed JSON as the starting point. Preserve schema_version, capability and surface. Preserve the entire capability.contracts.input_schema object, especially its required "x-doofusdock-widget" property and all nested fields. Preserve all capability.contracts fields and all other capability fields. Keep the capability ID unchanged. Set capability.version and capability.contracts.input_schema."x-doofusdock-widget".version to exactly "{next_version}".
For layout or display changes, copy surface.data_model unchanged from the installed definition. Keep every existing local data key and JSON type, and each interactive control and its @path binding. Add the requested display component without replacing existing controls. Do not include persisted user interaction values. The host migrates compatible values separately and asks before resetting incompatible values.
Use only these catalog components: {components}.
The reserved _host GPU data is read-only and injected by the host. Keep its existing bindings. Do not add scripts, calls, permissions, URLs or external resources.
Installed package JSON:
{definition}"#,
            components = components.join(", ")
        ))
    }

    /// Validates a model response against the current profile registry and the
    /// exact canonical catalog used to build its generation prompt.
    pub fn validate_candidate_json(&self, raw: &str) -> Result<ValidatedWidgetCandidate, String> {
        if raw.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
            return Err(format!(
                "Generated widget package is {} bytes; limit is {MAX_GENERATED_WIDGET_PACKAGE_BYTES}.",
                raw.len()
            ));
        }
        let mut library = self.library()?;
        let package: GeneratedWidgetPackage = serde_json::from_str(raw)
            .map_err(|error| format!("Invalid generated widget package: {error}"))?;
        let id = package.capability.id.as_str();
        let installed = self.is_installed_widget(id)?;
        if installed {
            let existing = library
                .get(id)
                .ok_or_else(|| format!("Installed widget '{id}' is missing from canonical UCM."))?;
            require_newer_widget_version(&existing.version, &package.capability.version)?;
            library.capabilities.remove(id);
        }
        let candidate = validate_generated_widget(raw, &library, &self.catalog)?;
        Self::validate_shared_catalog_projection(&library, &candidate.package.capability)?;
        Ok(candidate)
    }

    // Use the framework exporter to detect alias and component-name collisions
    // before a candidate is reviewed. Existing package fingerprints remain bound
    // to the base catalog, so the profile projection is never used for storage.
    fn validate_shared_catalog_projection(
        library: &doofusdock_core::ucm::CapabilityLibrary,
        candidate: &doofusdock_core::ucm::CapabilitySpec,
    ) -> Result<(), String> {
        let mut installed = library
            .capabilities
            .values()
            .filter(|capability| capability.id.starts_with("user.widget."))
            .cloned()
            .collect::<Vec<_>>();
        // Check both directions. The exporter rejects alias collisions but
        // canonical component names can normalize distinct UCM IDs to one key.
        // Preserve existing keys and ensure every candidate key survives export.
        let previous =
            doofusdock_core::export_doofusdock_a2ui_catalog_with_capabilities(&installed)
                .map_err(|error| format!("Export existing shared A2UI catalog: {error}"))?;
        let candidate_catalog =
            doofusdock_core::export_doofusdock_a2ui_catalog_with_capabilities(&[candidate.clone()])
                .map_err(|error| {
                    format!("Widget conflicts with the shared A2UI catalog: {error}")
                })?;
        installed.push(candidate.clone());
        let projected = doofusdock_core::export_doofusdock_a2ui_catalog_with_capabilities(
            &installed,
        )
        .map_err(|error| format!("Widget conflicts with the shared A2UI catalog: {error}"))?;
        for (key, component) in previous.components.iter().chain(
            candidate_catalog
                .components
                .iter()
                .filter(|(_, entry)| entry.ucm_id == candidate.id),
        ) {
            if projected
                .components
                .get(key)
                .is_none_or(|next| next.ucm_id != component.ucm_id)
            {
                return Err(format!(
                    "Widget conflicts with shared A2UI component '{key}'."
                ));
            }
        }
        for capability in &installed {
            if !projected
                .components
                .values()
                .any(|component| component.ucm_id == capability.id)
            {
                return Err(format!(
                    "Widget '{}' is missing from the shared A2UI catalog.",
                    capability.id
                ));
            }
        }
        Ok(())
    }

    pub fn is_installed_widget(&self, capability_id: &str) -> Result<bool, String> {
        self.connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM widget_packages WHERE capability_id=?1)",
                [capability_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("check installed widget identity: {error}"))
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
        Self::validate_shared_catalog_projection(&current_library, &candidate.package.capability)?;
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
        ensure_widget_history_capacity(&transaction, 1)?;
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
        insert_widget_history(
            &transaction,
            capability.id.as_str(),
            &capability_json,
            &surface_json,
            &candidate.package_sha256,
            &self.catalog.catalog_sha256,
            next_revision,
            false,
        )?;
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

    /// Replaces an installed user widget at the reviewed registry revision.
    /// The previous package is retained as an eligible rollback target.
    pub fn update_at_revision(
        &mut self,
        candidate: &ValidatedWidgetCandidate,
        expected_revision: u64,
    ) -> Result<WidgetInstallReceipt, String> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("begin widget update transaction: {error}"))?;
        let current_revision = read_registry_revision(&transaction)?;
        if current_revision as u64 != expected_revision {
            return Err(format!(
                "Widget registry revision changed during review (expected {expected_revision}, found {current_revision})."
            ));
        }
        let id = candidate.package.capability.id.as_str();
        let current: Option<(Vec<u8>, Vec<u8>, String, String)> = transaction
            .query_row(
                "SELECT capability_json, surface_json, package_sha256, catalog_sha256 \
                 FROM widget_packages WHERE capability_id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|error| format!("read widget package for update: {error}"))?;
        let Some((old_capability_json, old_surface_json, old_hash, old_catalog_hash)) = current
        else {
            return Err(format!("Widget '{id}' is not installed in this profile."));
        };
        if old_catalog_hash != self.catalog.catalog_sha256 {
            return Err(format!("Installed widget '{id}' targets a stale catalog."));
        }
        let old_capability: doofusdock_core::ucm::CapabilitySpec =
            serde_json::from_slice(&old_capability_json)
                .map_err(|error| format!("decode installed widget before update: {error}"))?;
        let old_surface: A2uiSurfaceSnapshot = serde_json::from_slice(&old_surface_json)
            .map_err(|error| format!("decode installed surface before update: {error}"))?;
        if old_capability.id != id {
            return Err("Installed widget identity changed during update.".into());
        }
        require_newer_widget_version(
            &old_capability.version,
            &candidate.package.capability.version,
        )?;
        let encoded = serde_json::to_vec(&candidate.package)
            .map_err(|error| format!("encode widget package for update: {error}"))?;
        if encoded.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
            return Err("Widget package exceeds the 256 KiB update limit".into());
        }
        let mut current_library =
            load_widget_library(&transaction, &self.base_library, &self.catalog)?;
        current_library.capabilities.remove(id);
        Self::validate_shared_catalog_projection(&current_library, &candidate.package.capability)?;
        let validated = validate_generated_widget(
            std::str::from_utf8(&encoded)
                .map_err(|error| format!("widget package encoding is not UTF-8: {error}"))?,
            &current_library,
            &self.catalog,
        )?;
        if validated.package_sha256 != candidate.package_sha256 {
            return Err("Widget candidate fingerprint changed during update".into());
        }
        let next_revision = current_revision
            .checked_add(1)
            .ok_or_else(|| "Widget registry revision is exhausted".to_owned())?;
        ensure_widget_history_capacity(&transaction, 2)?;
        let capability_json = serde_json::to_vec(&validated.package.capability)
            .map_err(|error| format!("encode updated widget capability: {error}"))?;
        let surface_json = serde_json::to_vec(&validated.package.surface)
            .map_err(|error| format!("encode updated widget surface: {error}"))?;
        let migrated_state = migrate_widget_interaction_state(
            &transaction,
            id,
            &old_hash,
            &old_surface.data_model,
            &validated.package.surface.data_model,
        )?;
        insert_widget_history(
            &transaction,
            id,
            &old_capability_json,
            &old_surface_json,
            &old_hash,
            &old_catalog_hash,
            next_revision,
            true,
        )?;
        transaction
            .execute(
                "UPDATE widget_packages SET version=?1, capability_json=?2, surface_json=?3, \
                 package_sha256=?4, catalog_sha256=?5, installed_revision=?6 WHERE capability_id=?7",
                params![
                    validated.package.capability.version,
                    capability_json,
                    surface_json,
                    validated.package_sha256,
                    self.catalog.catalog_sha256,
                    next_revision,
                    id,
                ],
            )
            .map_err(|error| format!("replace installed widget package: {error}"))?;
        if let Some(state) = migrated_state {
            write_widget_interaction_state(&transaction, id, &validated.package_sha256, &state)?;
        } else {
            transaction
                .execute(
                    "DELETE FROM widget_interaction_state WHERE capability_id=?1",
                    [id],
                )
                .map_err(|error| format!("clear unmatched widget interaction state: {error}"))?;
        }
        insert_widget_history(
            &transaction,
            id,
            &serde_json::to_vec(&validated.package.capability).map_err(|e| e.to_string())?,
            &serde_json::to_vec(&validated.package.surface).map_err(|e| e.to_string())?,
            &validated.package_sha256,
            &self.catalog.catalog_sha256,
            next_revision,
            false,
        )?;
        transaction
            .execute(
                "UPDATE widget_registry_meta SET revision=?1 WHERE singleton=1",
                [next_revision],
            )
            .map_err(|error| format!("advance widget registry revision after update: {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("commit widget package update: {error}"))?;
        Ok(WidgetInstallReceipt {
            capability_id: id.to_owned(),
            version: validated.package.capability.version,
            package_sha256: validated.package_sha256,
            catalog_sha256: self.catalog.catalog_sha256.clone(),
            registry_revision: next_revision as u64,
        })
    }

    pub fn rollback_available(&self, capability_id: &str) -> Result<bool, String> {
        self.connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM widget_package_history WHERE capability_id=?1 AND rollback_eligible=1)",
                [capability_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("check widget rollback history: {error}"))
    }

    pub fn rollback_surface(
        &self,
        capability_id: &str,
    ) -> Result<Option<A2uiSurfaceSnapshot>, String> {
        let raw: Option<Vec<u8>> = self
            .connection
            .query_row(
                "SELECT surface_json FROM widget_package_history \
                 WHERE capability_id=?1 AND rollback_eligible=1 ORDER BY history_id DESC LIMIT 1",
                [capability_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("read retained widget rollback surface: {error}"))?;
        let Some(raw) = raw else {
            return Ok(None);
        };
        if raw.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
            return Err("Rollback widget surface exceeds the 256 KiB limit".into());
        }
        let surface: A2uiSurfaceSnapshot = serde_json::from_slice(&raw)
            .map_err(|error| format!("decode retained rollback surface: {error}"))?;
        surface
            .validate(&self.catalog)
            .map_err(|error| format!("retained rollback surface failed validation: {error}"))?;
        Ok(Some(surface))
    }

    /// Restores the most recently retained prior package, consuming that rollback
    /// target so a second rollback continues further back in known-good history.
    pub fn rollback_at_revision(
        &mut self,
        capability_id: &str,
        expected_revision: u64,
    ) -> Result<WidgetInstallReceipt, String> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("begin widget rollback transaction: {error}"))?;
        let current_revision = read_registry_revision(&transaction)?;
        if current_revision as u64 != expected_revision {
            return Err(format!(
                "Widget registry revision changed before rollback (expected {expected_revision}, found {current_revision})."
            ));
        }
        let previous: Option<(i64, String, Vec<u8>, Vec<u8>, String, String)> = transaction
            .query_row(
                "SELECT history_id, version, capability_json, surface_json, package_sha256, catalog_sha256 \
                 FROM widget_package_history WHERE capability_id=?1 AND rollback_eligible=1 \
                 ORDER BY history_id DESC LIMIT 1",
                [capability_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)),
            )
            .optional()
            .map_err(|error| format!("read last-known-good widget package: {error}"))?;
        let Some((
            history_id,
            version,
            capability_json,
            surface_json,
            package_sha256,
            catalog_sha256,
        )) = previous
        else {
            return Err(format!(
                "Widget '{capability_id}' has no eligible rollback version."
            ));
        };
        if catalog_sha256 != self.catalog.catalog_sha256 {
            return Err(format!(
                "Rollback version for '{capability_id}' targets a stale catalog."
            ));
        }
        let current: Option<(Vec<u8>, Vec<u8>, String, String)> = transaction
            .query_row(
                "SELECT capability_json, surface_json, package_sha256, catalog_sha256 \
                 FROM widget_packages WHERE capability_id=?1",
                [capability_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|error| format!("read active widget package for rollback: {error}"))?;
        let Some((active_capability, active_surface_json, active_hash, active_catalog)) = current
        else {
            return Err(format!("Widget '{capability_id}' is no longer installed."));
        };
        let active_surface: A2uiSurfaceSnapshot = serde_json::from_slice(&active_surface_json)
            .map_err(|error| format!("decode active widget surface for rollback: {error}"))?;
        let mut library = load_widget_library(&transaction, &self.base_library, &self.catalog)?;
        library.capabilities.remove(capability_id);
        let restored_capability: doofusdock_core::ucm::CapabilitySpec =
            serde_json::from_slice(&capability_json)
                .map_err(|error| format!("decode rollback UCM capability: {error}"))?;
        let restored_surface: A2uiSurfaceSnapshot = serde_json::from_slice(&surface_json)
            .map_err(|error| format!("decode rollback surface: {error}"))?;
        let package = GeneratedWidgetPackage {
            schema_version: GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION,
            capability: restored_capability,
            surface: restored_surface,
        };
        if package.capability.id != capability_id {
            return Err("Rollback package identity does not match its history key.".into());
        }
        Self::validate_shared_catalog_projection(&library, &package.capability)?;
        let validated = validate_generated_widget(
            &serde_json::to_string(&package).map_err(|error| error.to_string())?,
            &library,
            &self.catalog,
        )?;
        if validated.package_sha256 != package_sha256 || package.capability.version != version {
            return Err("Rollback package does not match its retained receipt.".into());
        }
        let migrated_state = migrate_widget_interaction_state(
            &transaction,
            capability_id,
            &active_hash,
            &active_surface.data_model,
            &package.surface.data_model,
        )?;
        let next_revision = current_revision
            .checked_add(1)
            .ok_or_else(|| "Widget registry revision is exhausted".to_owned())?;
        ensure_widget_history_capacity(&transaction, 1)?;
        insert_widget_history(
            &transaction,
            capability_id,
            &active_capability,
            &active_surface_json,
            &active_hash,
            &active_catalog,
            next_revision,
            false,
        )?;
        transaction
            .execute(
                "UPDATE widget_package_history SET rollback_eligible=0 WHERE history_id=?1",
                [history_id],
            )
            .map_err(|error| format!("consume widget rollback target: {error}"))?;
        transaction
            .execute(
                "UPDATE widget_packages SET version=?1, capability_json=?2, surface_json=?3, \
                 package_sha256=?4, catalog_sha256=?5, installed_revision=?6 WHERE capability_id=?7",
                params![version, capability_json, surface_json, package_sha256, catalog_sha256, next_revision, capability_id],
            )
            .map_err(|error| format!("restore widget package from rollback: {error}"))?;
        if let Some(state) = migrated_state {
            write_widget_interaction_state(
                &transaction,
                capability_id,
                &validated.package_sha256,
                &state,
            )?;
        } else {
            transaction
                .execute(
                    "DELETE FROM widget_interaction_state WHERE capability_id=?1",
                    [capability_id],
                )
                .map_err(|error| {
                    format!("clear unmatched widget interaction state after rollback: {error}")
                })?;
        }
        transaction
            .execute(
                "UPDATE widget_registry_meta SET revision=?1 WHERE singleton=1",
                [next_revision],
            )
            .map_err(|error| format!("advance widget registry revision after rollback: {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("commit widget package rollback: {error}"))?;
        Ok(WidgetInstallReceipt {
            capability_id: capability_id.to_owned(),
            version,
            package_sha256,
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

    /// Loads an installed surface with its profile-scoped, package-bound user
    /// interaction values merged into the current defaults.
    pub fn surface_with_interaction_state(
        &self,
        capability_id: &str,
    ) -> Result<Option<(A2uiSurfaceSnapshot, String)>, String> {
        let library = self.library()?;
        if library.get(capability_id).is_none() {
            return Ok(None);
        }
        let row: Option<(Vec<u8>, String, Option<Vec<u8>>)> = self
            .connection
            .query_row(
                "SELECT p.surface_json, p.package_sha256, s.data_model_json \
                 FROM widget_packages p LEFT JOIN widget_interaction_state s \
                   ON s.capability_id=p.capability_id AND s.package_sha256=p.package_sha256 \
                 WHERE p.capability_id=?1",
                [capability_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("read widget surface and state snapshot: {error}"))?;
        let Some((surface_json, package_sha256, saved_state)) = row else {
            return Ok(None);
        };
        if surface_json.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
            return Err("Installed widget surface exceeds the 256 KiB limit".into());
        }
        let mut snapshot: A2uiSurfaceSnapshot = serde_json::from_slice(&surface_json)
            .map_err(|error| format!("decode installed widget surface: {error}"))?;
        snapshot
            .validate(&self.catalog)
            .map_err(|error| format!("installed widget surface failed validation: {error}"))?;
        if let Some(raw) = saved_state {
            if raw.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
                return Err("Persisted widget interaction state exceeds the 256 KiB limit".into());
            }
            let previous: serde_json::Value = serde_json::from_slice(&raw)
                .map_err(|error| format!("decode persisted widget interaction state: {error}"))?;
            if !same_widget_value_shape(&previous, &snapshot.data_model) {
                return Err(
                    "Persisted widget interaction state no longer matches its package schema"
                        .into(),
                );
            }
            let defaults = snapshot.data_model.clone();
            merge_compatible_widget_values(&previous, &defaults, &mut snapshot.data_model);
        }
        Ok(Some((snapshot, package_sha256)))
    }

    /// Persists a widget's current data model only while its installed package
    /// fingerprint still matches the open surface. The registry write is atomic.
    pub fn save_interaction_state(
        &mut self,
        capability_id: &str,
        expected_package_sha256: &str,
        data_model: &serde_json::Value,
    ) -> Result<(), String> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("begin widget interaction-state write: {error}"))?;
        let installed: Option<(String, Vec<u8>)> = transaction
            .query_row(
                "SELECT package_sha256, surface_json FROM widget_packages WHERE capability_id=?1",
                [capability_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| format!("read widget package for interaction-state write: {error}"))?;
        let Some((package_sha256, surface_json)) = installed else {
            return Err(format!("Widget '{capability_id}' is no longer installed."));
        };
        if package_sha256 != expected_package_sha256 {
            return Err(
                "Widget package changed while its interaction state was being edited.".into(),
            );
        }
        let surface: A2uiSurfaceSnapshot =
            serde_json::from_slice(&surface_json).map_err(|error| {
                format!("decode widget surface for interaction-state write: {error}")
            })?;
        if !same_widget_value_shape(data_model, &surface.data_model) {
            return Err(
                "Widget interaction state does not match the installed data-model schema.".into(),
            );
        }
        write_widget_interaction_state(&transaction, capability_id, &package_sha256, data_model)?;
        transaction
            .commit()
            .map_err(|error| format!("commit widget interaction-state write: {error}"))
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
    if version != 0 && version != 1 && version != 2 && version != WIDGET_REGISTRY_DATABASE_VERSION {
        return Err(format!(
            "Unsupported widget registry database version {version}."
        ));
    }
    if version == 0 {
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| format!("begin widget registry initialization: {error}"))?;
        transaction
            .execute_batch(
                "CREATE TABLE widget_packages (\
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
             CREATE TABLE widget_package_history (\
                 history_id INTEGER PRIMARY KEY AUTOINCREMENT,\
                 capability_id TEXT NOT NULL,\
                 version TEXT NOT NULL,\
                 capability_json BLOB NOT NULL,\
                 surface_json BLOB NOT NULL,\
                 package_sha256 TEXT NOT NULL,\
                 catalog_sha256 TEXT NOT NULL,\
                 registry_revision INTEGER NOT NULL CHECK(registry_revision>=0),\
                 rollback_eligible INTEGER NOT NULL CHECK(rollback_eligible IN (0,1))\
             );\
             CREATE TABLE widget_interaction_state (\
                 capability_id TEXT PRIMARY KEY NOT NULL,\
                 package_sha256 TEXT NOT NULL,\
                 data_model_json BLOB NOT NULL,\
                 FOREIGN KEY(capability_id) REFERENCES widget_packages(capability_id) ON DELETE CASCADE\
             );\
             INSERT OR IGNORE INTO widget_registry_meta(singleton, revision) VALUES(1,0);\
             PRAGMA user_version=3;",
            )
            .map_err(|error| format!("initialize widget registry schema: {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("commit widget registry schema: {error}"))?;
    } else if version == 1 {
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| format!("begin widget history migration: {error}"))?;
        transaction
            .execute_batch(
                "CREATE TABLE widget_package_history (\
                 history_id INTEGER PRIMARY KEY AUTOINCREMENT,\
                 capability_id TEXT NOT NULL,\
                 version TEXT NOT NULL,\
                 capability_json BLOB NOT NULL,\
                 surface_json BLOB NOT NULL,\
                 package_sha256 TEXT NOT NULL,\
                 catalog_sha256 TEXT NOT NULL,\
                 registry_revision INTEGER NOT NULL CHECK(registry_revision>=0),\
                 rollback_eligible INTEGER NOT NULL CHECK(rollback_eligible IN (0,1))\
             );\
             CREATE TABLE widget_interaction_state (\
                 capability_id TEXT PRIMARY KEY NOT NULL,\
                 package_sha256 TEXT NOT NULL,\
                 data_model_json BLOB NOT NULL,\
                 FOREIGN KEY(capability_id) REFERENCES widget_packages(capability_id) ON DELETE CASCADE\
             );\
             INSERT INTO widget_package_history(\
                 capability_id, version, capability_json, surface_json, package_sha256,\
                 catalog_sha256, registry_revision, rollback_eligible\
             ) SELECT capability_id, version, capability_json, surface_json, package_sha256,\
                      catalog_sha256, installed_revision, 0 FROM widget_packages;\
             PRAGMA user_version=3;",
            )
            .map_err(|error| format!("create widget package history migration: {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("commit widget history migration: {error}"))?;
    } else if version == 2 {
        let transaction = connection
            .unchecked_transaction()
            .map_err(|error| format!("begin widget interaction-state migration: {error}"))?;
        transaction
            .execute_batch(
                "CREATE TABLE widget_interaction_state (\
                 capability_id TEXT PRIMARY KEY NOT NULL,\
                 package_sha256 TEXT NOT NULL,\
                 data_model_json BLOB NOT NULL,\
                 FOREIGN KEY(capability_id) REFERENCES widget_packages(capability_id) ON DELETE CASCADE\
             );\
             PRAGMA user_version=3;",
            )
            .map_err(|error| format!("create widget interaction-state table: {error}"))?;
        transaction
            .commit()
            .map_err(|error| format!("commit widget interaction-state migration: {error}"))?;
    }
    Ok(())
}

fn insert_widget_history(
    connection: &Connection,
    capability_id: &str,
    capability_json: &[u8],
    surface_json: &[u8],
    package_sha256: &str,
    catalog_sha256: &str,
    revision: i64,
    rollback_eligible: bool,
) -> Result<(), String> {
    let capability: doofusdock_core::ucm::CapabilitySpec = serde_json::from_slice(capability_json)
        .map_err(|error| format!("decode capability for widget history: {error}"))?;
    connection
        .execute(
            "INSERT INTO widget_package_history(\
                 capability_id, version, capability_json, surface_json, package_sha256,\
                 catalog_sha256, registry_revision, rollback_eligible\
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                capability_id,
                capability.version,
                capability_json,
                surface_json,
                package_sha256,
                catalog_sha256,
                revision,
                rollback_eligible,
            ],
        )
        .map_err(|error| format!("append widget package history: {error}"))?;
    Ok(())
}

fn migrate_widget_interaction_state(
    connection: &Connection,
    capability_id: &str,
    active_package_sha256: &str,
    old_defaults: &serde_json::Value,
    next_defaults: &serde_json::Value,
) -> Result<Option<serde_json::Value>, String> {
    let saved: Option<(String, Vec<u8>)> = connection
        .query_row(
            "SELECT package_sha256, data_model_json FROM widget_interaction_state WHERE capability_id=?1",
            [capability_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| format!("read widget interaction state during package migration: {error}"))?;
    let Some((saved_package_sha256, raw)) = saved else {
        return Ok(None);
    };
    if saved_package_sha256 != active_package_sha256 {
        return Ok(None);
    }
    if raw.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
        return Err(
            "Persisted widget interaction state exceeds the 256 KiB migration limit".into(),
        );
    }
    let previous: serde_json::Value = serde_json::from_slice(&raw).map_err(|error| {
        format!("decode widget interaction state during package migration: {error}")
    })?;
    if !same_widget_value_shape(&previous, old_defaults) {
        return Err(
            "Persisted widget interaction state does not match the active package schema".into(),
        );
    }
    let mut next = next_defaults.clone();
    merge_compatible_widget_values(&previous, old_defaults, &mut next);
    Ok(Some(next))
}

fn write_widget_interaction_state(
    connection: &Connection,
    capability_id: &str,
    package_sha256: &str,
    data_model: &serde_json::Value,
) -> Result<(), String> {
    let encoded = serde_json::to_vec(data_model)
        .map_err(|error| format!("encode widget interaction state: {error}"))?;
    if encoded.len() > MAX_GENERATED_WIDGET_PACKAGE_BYTES {
        return Err("Widget interaction state exceeds the 256 KiB storage limit".into());
    }
    connection
        .execute(
            "INSERT INTO widget_interaction_state(capability_id, package_sha256, data_model_json) \
             VALUES(?1, ?2, ?3) \
             ON CONFLICT(capability_id) DO UPDATE SET package_sha256=excluded.package_sha256, \
             data_model_json=excluded.data_model_json",
            params![capability_id, package_sha256, encoded],
        )
        .map_err(|error| format!("store widget interaction state: {error}"))?;
    Ok(())
}

fn same_widget_value_shape(value: &serde_json::Value, schema: &serde_json::Value) -> bool {
    match (value, schema) {
        (serde_json::Value::Null, serde_json::Value::Null)
        | (serde_json::Value::Bool(_), serde_json::Value::Bool(_))
        | (serde_json::Value::String(_), serde_json::Value::String(_))
        | (serde_json::Value::Number(_), serde_json::Value::Number(_)) => true,
        (serde_json::Value::Array(values), serde_json::Value::Array(defaults)) => {
            values.len() == defaults.len()
                && values
                    .iter()
                    .zip(defaults)
                    .all(|(value, default)| same_widget_value_shape(value, default))
        }
        (serde_json::Value::Object(values), serde_json::Value::Object(defaults)) => {
            values.iter().all(|(key, value)| {
                defaults
                    .get(key)
                    .is_some_and(|default| same_widget_value_shape(value, default))
            })
        }
        _ => false,
    }
}

fn merge_compatible_widget_values(
    previous: &serde_json::Value,
    old_defaults: &serde_json::Value,
    next: &mut serde_json::Value,
) {
    match (previous, old_defaults, next) {
        (
            serde_json::Value::Object(previous),
            serde_json::Value::Object(old_defaults),
            serde_json::Value::Object(next),
        ) => {
            for (key, next_value) in next {
                let (Some(previous_value), Some(old_default)) =
                    (previous.get(key), old_defaults.get(key))
                else {
                    continue;
                };
                merge_compatible_widget_values(previous_value, old_default, next_value);
            }
        }
        (
            serde_json::Value::Bool(previous),
            serde_json::Value::Bool(old),
            next @ serde_json::Value::Bool(_),
        ) => {
            if previous != old {
                *next = serde_json::Value::Bool(*previous);
            }
        }
        (
            serde_json::Value::Number(previous),
            serde_json::Value::Number(old),
            next @ serde_json::Value::Number(_),
        ) => {
            if previous != old {
                *next = serde_json::Value::Number(previous.clone());
            }
        }
        (
            serde_json::Value::String(previous),
            serde_json::Value::String(old),
            next @ serde_json::Value::String(_),
        ) => {
            if previous != old {
                *next = serde_json::Value::String(previous.clone());
            }
        }
        (
            serde_json::Value::Array(previous),
            serde_json::Value::Array(old),
            next @ serde_json::Value::Array(_),
        ) => {
            if previous != old
                && same_widget_value_shape(&serde_json::Value::Array(previous.clone()), next)
            {
                *next = serde_json::Value::Array(previous.clone());
            }
        }
        _ => {}
    }
}

fn ensure_widget_history_capacity(
    connection: &Connection,
    additional_entries: usize,
) -> Result<(), String> {
    let current: i64 = connection
        .query_row("SELECT COUNT(*) FROM widget_package_history", [], |row| {
            row.get(0)
        })
        .map_err(|error| format!("count widget package history: {error}"))?;
    if current < 0 || current as usize + additional_entries > WIDGET_REGISTRY_MAX_HISTORY_ENTRIES {
        return Err(format!(
            "Widget package history reached its {}-entry limit.",
            WIDGET_REGISTRY_MAX_HISTORY_ENTRIES
        ));
    }
    Ok(())
}

fn next_widget_patch_version(current: &str) -> Result<String, String> {
    let mut parts = current.split('.');
    let (Some(major), Some(minor), Some(patch), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("Widget updates require numeric major.minor.patch versions.".into());
    };
    let (Ok(major), Ok(minor), Ok(patch)) = (
        major.parse::<u64>(),
        minor.parse::<u64>(),
        patch.parse::<u64>(),
    ) else {
        return Err("Widget updates require numeric major.minor.patch versions.".into());
    };
    let patch = patch
        .checked_add(1)
        .ok_or_else(|| "Widget patch version overflow.".to_owned())?;
    Ok(format!("{major}.{minor}.{patch}"))
}

fn require_newer_widget_version(current: &str, candidate: &str) -> Result<(), String> {
    fn release_tuple(version: &str) -> Option<(u64, u64, u64)> {
        let mut parts = version.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next()?.parse().ok()?;
        if parts.next().is_some() {
            return None;
        }
        Some((major, minor, patch))
    }
    let current_release = release_tuple(current);
    let candidate_release = release_tuple(candidate);
    if current_release.is_none() || candidate_release.is_none() {
        return Err("Widget updates require numeric major.minor.patch versions.".into());
    }
    if candidate_release <= current_release {
        return Err(format!(
            "Widget update version {candidate} must be newer than installed version {current}."
        ));
    }
    Ok(())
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
    let package_example = generation_package_example(library, catalog)?;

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
        .map(|capability| format!("{}@{}", capability.id, capability.version))
        .collect::<Vec<_>>();

    Ok(format!(
        "Create one reusable declarative widget package for this request:\n{request}\n\
         Return exactly one `doofus-widget-package-json` fenced block containing only JSON matching GeneratedWidgetPackage schema version 1.\n\
         The following complete package is a validated structural example. Create a new package that fulfills the actual request. Replace the example identity, title and surface components. Copy the example capability.contracts.input_schema object in full. Its x-doofusdock-widget property is mandatory and must retain every nested field. Keep capability version and widget-contract version consistent. Preserve empty execution/evidence fields. Return exactly this format with the requested content:\n```doofus-widget-package-json\n{package_example}\n```\n\
         Prefer these catalog components and their listed properties; do not invent component schemas:\n{}\n\
         The surface must use catalog_sha256={} and only basic_catalog or doofusdock_catalog. The full catalog remains the validation authority.\n\
         Do not include permissions, renderer calls, agent calls, executable code, scripts, URLs, or external resources.\n\
         Each component has a unique id, catalog_id, component_type, props and children. Children are arrays of component ID strings. Bind a value using {{\"@path\":\"/field\"}}. Include no surrounding prose. Use @path bindings only for values in the surface data_model. Mark simulated values explicitly in fixtures; production data must remain unavailable until an authoritative host data source is bound.\n\
         The host exposes read-only live NVIDIA telemetry under the reserved runtime namespace _host.gpu: available, stale, status, and, only when available, name, utilization_percent, memory_free_mib, memory_total_mib, and utilization_history (up to 60 real samples). Bind telemetry with @path values such as /_host/gpu/utilization_percent. Bind sparkline samples to /_host/gpu/utilization_history using @path. Never declare _host in package data_model; the host injects it transiently and removes it before profile persistence. Treat these values as display-only data, not permissions or executable capabilities. Render status and avoid numeric telemetry fields when available is false.\n\
         The capability must be a user.widget.* UI component with a valid x-doofusdock-widget contract.\n\
         Existing installed widget IDs: {}\n\
         For a new widget, choose a new ID. Only reuse an existing ID when the user explicitly asked to update that widget; then increment its numeric major.minor.patch version.\n\
         Model output is untrusted and will be validated; do not claim implementation or production readiness.",
        components.join("\n"),
        catalog.catalog_sha256,
        existing_widget_ids.join(", ")
    ))
}

/// Build and validate a complete structural example from the current catalog.
/// It is prompt context only and never becomes a candidate without model output.
fn generation_package_example(
    library: &doofusdock_core::ucm::CapabilityLibrary,
    catalog: &A2uiCatalog,
) -> Result<String, String> {
    let capability: serde_json::Value =
        serde_json::from_str(&generation_capability_template(library)?)
            .map_err(|error| format!("Decode widget capability example: {error}"))?;
    let example = serde_json::json!({
        "schema_version": GENERATED_WIDGET_PACKAGE_SCHEMA_VERSION,
        "capability": capability,
        "surface": {
            "schema_version": 1,
            "protocol_version": catalog.protocol_version,
            "catalog_sha256": catalog.catalog_sha256,
            "surface_id": "example_surface",
            "title": "Example status",
            "catalog_ids": ["basic_catalog"],
            "root_id": "root",
            "components": [
                {"id":"root","catalog_id":"basic_catalog","component_type":"Column","props":{},"children":["status"]},
                {"id":"status","catalog_id":"basic_catalog","component_type":"Text","props":{"text":{"@path":"/status"}},"children":[]}
            ],
            "data_model": {"status":"Example status"},
            "permissions": []
        }
    });
    let raw = serde_json::to_string_pretty(&example)
        .map_err(|error| format!("Serialize widget package example: {error}"))?;
    validate_generated_widget(&raw, library, catalog)?;
    Ok(raw)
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
    let mut example_id = "user.widget.example".to_owned();
    let mut suffix = 1u32;
    while library.get(&example_id).is_some() {
        example_id = format!("user.widget.example{suffix}");
        suffix += 1;
    }
    capability.id = example_id;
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
    // A new widget has its own identity. Built-in aliases belong to the
    // template capability and would collide in the shared A2UI catalog.
    contract.aliases.clear();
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
    if package
        .surface
        .data_model
        .get(crate::host_gpu_telemetry::HOST_WIDGET_DATA_KEY)
        .is_some()
    {
        return Err(
            "Generated widgets cannot declare the reserved _host runtime telemetry namespace."
                .into(),
        );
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

    #[test]
    fn surface_change_summary_reports_declarations_without_values() {
        let package: GeneratedWidgetPackage = serde_json::from_value(package_json()).unwrap();
        let before = package.surface;
        let mut after = before.clone();
        after.components[0].props.insert(
            "example".into(),
            doofusdock_core::A2uiBoundValue::Literal(json!("private value")),
        );
        after.data_model = json!({"private": "secret"});
        let summary = surface_change_summary(&before, &after);
        assert!(summary.iter().any(|s| s.starts_with("Changed ")));
        assert!(
            summary
                .iter()
                .any(|s| s == "Declared data defaults changed")
        );
        assert!(!summary.join(" ").contains("private value"));
        assert!(!summary.join(" ").contains("secret"));
    }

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
        contract.aliases.clear();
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
        assert!(prompt.contains("reserved runtime namespace _host.gpu"));
        assert!(prompt.contains("memory_total_mib"));
        assert!(prompt.contains("complete package is a validated structural example"));
        let example = generation_package_example(&library, &catalog).unwrap();
        assert!(validate_generated_widget(&example, &library, &catalog).is_ok());
        assert!(prompt.contains(&example));
        assert!(generation_prompt(" ", &library, &catalog).is_err());
    }

    #[test]
    fn update_prompt_is_bound_to_one_installed_definition_without_saved_state() {
        let catalog = catalog();
        let library = library();
        let directory = std::env::temp_dir().join(format!(
            "HermesNative-widget-update-prompt-{}-{}",
            std::process::id(),
            TEST_DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&directory).expect("create update-prompt fixture registry");
        let mut registry = WidgetPackageRegistry::open(&directory, library, catalog.clone())
            .expect("open update-prompt registry");
        let mut package = package_json();
        package["surface"]["data_model"] = json!({"enabled": false});
        let candidate =
            validate_generated_widget(&package.to_string(), &registry.library().unwrap(), &catalog)
                .expect("validate widget fixture");
        let receipt = registry.install(&candidate).expect("install fixture");
        registry
            .save_interaction_state(
                "user.widget.fixture",
                &receipt.package_sha256,
                &json!({"enabled": true}),
            )
            .expect("persist user-edited state");
        let prompt = registry
            .update_generation_prompt("Add a threshold control", "user.widget.fixture")
            .expect("build target-bound update prompt");
        assert!(prompt.contains("UPDATE MODE: Modify the installed widget"));
        assert!(prompt.contains("user.widget.fixture"));
        let installed_version = registry
            .library()
            .unwrap()
            .get("user.widget.fixture")
            .unwrap()
            .version
            .clone();
        let expected_version = next_widget_patch_version(&installed_version).unwrap();
        assert!(prompt.contains("to exactly"));
        assert!(prompt.contains(&expected_version));
        assert!(prompt.contains("x-doofusdock-widget"));
        assert!(prompt.contains("copy surface.data_model unchanged"));
        assert!(prompt.contains("Preserve schema_version, capability and surface"));
        assert!(prompt.contains("Preserve the entire capability.contracts.input_schema object"));
        assert!(prompt.contains("\"schema_version\":1"));
        assert_eq!(next_widget_patch_version("2.9.7").unwrap(), "2.9.8");
        assert!(next_widget_patch_version("2.9").is_err());
        assert!(next_widget_patch_version("2.9.18446744073709551615").is_err());
        let version = registry
            .library()
            .expect("read installed fixture library")
            .get("user.widget.fixture")
            .expect("installed fixture capability")
            .version
            .clone();
        assert!(prompt.contains(&format!("\"version\":\"{version}\"")));
        assert!(prompt.contains("\"title\":\"Fixture widget\""));
        assert!(prompt.contains("\"enabled\":false"));
        assert!(!prompt.contains("\"enabled\":true"));
        assert!(
            registry
                .update_generation_prompt("Update it", "user.widget.unknown")
                .is_err()
        );
        drop(registry);
        std::fs::remove_dir_all(directory).expect("remove update-prompt fixture registry");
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
    fn rejects_package_defaults_in_reserved_host_runtime_namespace() {
        let catalog = catalog();
        let library = library();
        let mut value = package_json();
        value["surface"]["data_model"] = json!({
            "_host": {"gpu": {"utilization_percent": 0}}
        });
        assert!(
            validate_generated_widget(&value.to_string(), &library, &catalog)
                .unwrap_err()
                .contains("reserved _host runtime telemetry namespace")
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
    fn installed_widget_discovery_projects_catalog_and_urne_across_reopen() {
        let directory = temporary_registry_directory();
        let base = library();
        let catalog = catalog();
        let mut registry =
            WidgetPackageRegistry::open(&directory, base.clone(), catalog.clone()).unwrap();
        assert!(registry.widget_discovery("user.widget.fixture").is_err());
        let candidate = validated_fixture_candidate();
        registry.install(&candidate).unwrap();
        let discovered = registry.widget_discovery("user.widget.fixture").unwrap();
        assert_eq!(discovered.version, candidate.package.capability.version);
        assert!(!discovered.a2ui_components.is_empty());
        assert_ne!(discovered.catalog_sha256, catalog.catalog_sha256);
        assert!(discovered.urne_node_id.starts_with("ucm_capability:"));
        let page = registry.widget_discovery_page(None, 1, Some(1)).unwrap();
        assert_eq!(page.entries, vec![discovered.clone()]);
        assert!(page.next.is_none());
        assert!(registry.widget_discovery_page(None, 0, None).is_err());
        assert!(
            registry
                .widget_discovery_page(Some(&"a".repeat(MAX_WIDGET_ID_BYTES)), 1, None)
                .is_ok()
        );
        assert!(
            registry
                .widget_discovery_page(Some(&"a".repeat(MAX_WIDGET_ID_BYTES + 1)), 1, None)
                .is_err()
        );
        assert!(registry.widget_discovery_page(None, 1, Some(0)).is_err());
        let inspection = registry.inspect_widget("user.widget.fixture").unwrap();
        assert_eq!(inspection.discovery, discovered);
        assert_eq!(inspection.package, candidate.package);
        assert!(
            registry
                .generation_prompt("Create another widget")
                .unwrap()
                .contains(&discovered.urne_node_id)
        );

        let mut update = candidate.package.clone();
        let mut contract = update.capability.widget_contract().unwrap().unwrap();
        update.capability.version = "2.0.0".into();
        contract.version = update.capability.version.clone();
        update.capability.set_widget_contract(&contract).unwrap();
        let update = registry
            .validate_candidate_json(&serde_json::to_string(&update).unwrap())
            .unwrap();
        registry.update_at_revision(&update, 1).unwrap();
        assert_eq!(
            registry
                .widget_discovery("user.widget.fixture")
                .unwrap()
                .version,
            "2.0.0"
        );
        assert!(registry.widget_discovery_page(None, 1, Some(1)).is_err());
        registry
            .rollback_at_revision("user.widget.fixture", 2)
            .unwrap();
        assert_eq!(
            registry
                .widget_discovery("user.widget.fixture")
                .unwrap()
                .version,
            discovered.version
        );
        drop(registry);

        let reopened = WidgetPackageRegistry::open(&directory, base, catalog).unwrap();
        assert_eq!(
            reopened.widget_discovery("user.widget.fixture").unwrap(),
            discovered
        );
        drop(reopened);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn shared_catalog_rejects_normalized_component_collisions_in_either_order() {
        for (first_id, second_id) in [
            ("user.widget.foo_bar", "user.widget.foo.bar"),
            ("user.widget.foo.bar", "user.widget.foo_bar"),
        ] {
            let directory = temporary_registry_directory();
            let mut registry =
                WidgetPackageRegistry::open(&directory, library(), catalog()).unwrap();
            let with_id = |id: &str| {
                let mut package = validated_fixture_candidate().package;
                package.capability.id = id.into();
                let mut contract = package.capability.widget_contract().unwrap().unwrap();
                contract.capability_id = id.into();
                package.capability.set_widget_contract(&contract).unwrap();
                serde_json::to_string(&package).unwrap()
            };
            let first = registry
                .validate_candidate_json(&with_id(first_id))
                .unwrap();
            registry.install(&first).unwrap();
            let error = registry
                .validate_candidate_json(&with_id(second_id))
                .unwrap_err();
            assert!(
                error.contains("conflicts with shared A2UI component"),
                "{error}"
            );
            assert_eq!(registry.revision().unwrap(), 1);
            drop(registry);
            std::fs::remove_dir_all(directory).unwrap();
        }
    }

    #[test]
    fn shared_catalog_rejects_colliding_widget_aliases_before_install() {
        let directory = temporary_registry_directory();
        let mut registry = WidgetPackageRegistry::open(&directory, library(), catalog()).unwrap();
        let mut package = validated_fixture_candidate().package;
        let mut contract = package.capability.widget_contract().unwrap().unwrap();
        contract.aliases = vec!["AbsoluteCanvas".into()];
        package.capability.set_widget_contract(&contract).unwrap();
        let error = registry
            .validate_candidate_json(&serde_json::to_string(&package).unwrap())
            .unwrap_err();
        assert!(error.contains("shared A2UI catalog"), "{error}");
        assert_eq!(registry.revision().unwrap(), 0);
        // Direct callers cannot bypass the transaction's shared catalog check.
        let candidate = validate_generated_widget(
            &serde_json::to_string(&package).unwrap(),
            &library(),
            &catalog(),
        )
        .unwrap();
        assert!(
            registry
                .install(&candidate)
                .unwrap_err()
                .contains("shared A2UI catalog")
        );
        assert_eq!(registry.revision().unwrap(), 0);
        drop(registry);
        std::fs::remove_dir_all(directory).unwrap();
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
