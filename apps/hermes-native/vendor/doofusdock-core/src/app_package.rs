//! Self-contained versioned Application Package manifest, SHA-256 integrity
//! verification, ExtensionRegistry bridge (`P15-05`), and runtime/package unit tests.

use crate::{
    ApiVersion, AppStateSnapshot, ApplicationIr, CompatibilityRange, DockError, ErrorCode,
    ExtensionDescriptor, ExtensionFallbackPolicy, ExtensionRegistry, ModalityExtension,
    UrneProjection, project_application_ir_to_urne,
};
use doofus_ucm::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

pub const APPLICATION_PACKAGE_SCHEMA_VERSION: u32 = 1;
pub const NUMERIC_CONTROL_MAPPINGS_PATH: &str = "compilation/numeric-control-mappings.json";
pub const DATA_FLOW_BUFFER_POLICIES_PATH: &str = "compilation/data-flow-buffer-policies.json";
pub const DATA_FLOW_PORT_CONTRACTS_PATH: &str = "compilation/data-flow-port-contracts.json";
pub const DATA_FLOW_PORT_SIGNAL_CONTRACTS_PATH: &str =
    "compilation/data-flow-port-signal-contracts.json";
pub const DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH: &str =
    "compilation/data-flow-port-clock-contracts.json";
pub const DATA_FLOW_NUMERIC_ADAPTERS_PATH: &str = "compilation/data-flow-numeric-adapters.json";
pub const DATA_FLOW_UNIT_CONVERSIONS_PATH: &str = "compilation/data-flow-unit-conversions.json";
pub const DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH: &str =
    "compilation/data-flow-float-series-adapters.json";
pub const DATA_FLOW_INT_ADAPTERS_PATH: &str = "compilation/data-flow-int-adapters.json";
pub const COMMAND_EXECUTION_POLICIES_PATH: &str = "compilation/command-execution-policies.json";
pub const COMMAND_PRESENTATIONS_PATH: &str = "compilation/command-presentations.json";
pub const NUMERIC_AUTOMATION_LANES_PATH: &str = "compilation/numeric-automation-lanes.json";
const NUMERIC_AUTOMATION_LANES_GENERATION_PREFIX: &str = "compilation/numeric-automation-lanes-";
pub const NUMERIC_AUTOMATION_LANES_SCHEMA_VERSION: u32 = 1;
pub const NUMERIC_CONTROL_AUTHORIZATIONS_PATH: &str =
    "compilation/numeric-control-authorizations.json";
const NUMERIC_CONTROL_AUTHORIZATIONS_GENERATION_PREFIX: &str =
    "compilation/numeric-control-authorizations-";
pub const NUMERIC_CONTROL_AUTHORIZATIONS_SCHEMA_VERSION: u32 = 1;
pub const NUMERIC_MODULATION_OVERLAYS_PATH: &str = "compilation/numeric-modulation-overlays.json";
const NUMERIC_MODULATION_OVERLAYS_GENERATION_PREFIX: &str =
    "compilation/numeric-modulation-overlays-";
pub const NUMERIC_MODULATION_OVERLAYS_SCHEMA_VERSION: u32 = 1;
static PACKAGE_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumericAutomationLanesFile {
    pub schema_version: u32,
    pub lanes: Vec<crate::NumericAutomationLane>,
}

/// Optional, independently versioned authorization bindings for numeric controls.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumericControlAuthorizationsFile {
    pub schema_version: u32,
    pub authorizations: Vec<crate::NumericControlAuthorizationSpec>,
}

/// Optional, independently versioned oscillator modulation assignments.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumericModulationOverlaysFile {
    pub schema_version: u32,
    pub overlays: Vec<crate::NumericModulationOverlay>,
}

/// Optional independently versioned runtime sidecars for a compiled application package.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationRuntimeSidecars {
    #[serde(default)]
    pub numeric_control_mappings: Vec<crate::NumericControlMappingSpec>,
    #[serde(default)]
    pub data_flow_buffer_policies: Vec<crate::DataFlowBufferPolicy>,
    #[serde(default)]
    pub data_flow_port_contracts: Vec<crate::DataFlowPortContract>,
    #[serde(default)]
    pub command_execution_policies: Vec<crate::CommandExecutionPolicySpec>,
}

/// Additive data-flow contracts that are returned separately from legacy runtime sidecars.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApplicationDataFlowAdapterContracts {
    pub runtime_sidecars: ApplicationRuntimeSidecars,
    pub signal_contracts: Vec<crate::DataFlowPortSignalContract>,
    pub numeric_adapters: Vec<crate::DataFlowNumericAdapterSpec>,
}

/// Loaded package state plus validated signal-family and sampled-clock declarations.
#[derive(Clone, Debug, PartialEq)]
pub struct ApplicationStreamClockContracts {
    pub manifest: ApplicationPackageManifest,
    pub app_ir: ApplicationIr,
    pub runtime_sidecars: ApplicationRuntimeSidecars,
    pub signal_contracts: Vec<crate::DataFlowPortSignalContract>,
    pub clock_contracts: Vec<crate::DataFlowPortClockContract>,
}

/// Optional data-flow contract inputs for package writing.
pub struct DataFlowAdapterPackageOptions<'a> {
    pub runtime_sidecars: &'a ApplicationRuntimeSidecars,
    pub signal_contracts: &'a [crate::DataFlowPortSignalContract],
    pub numeric_adapters: &'a [crate::DataFlowNumericAdapterSpec],
}

/// Combined optional data-flow adapter inputs for one package write.
pub struct DataFlowAllAdaptersPackageOptions<'a> {
    pub runtime_sidecars: &'a ApplicationRuntimeSidecars,
    pub signal_contracts: &'a [crate::DataFlowPortSignalContract],
    pub numeric_adapters: &'a [crate::DataFlowNumericAdapterSpec],
    pub unit_conversions: &'a [crate::DataFlowUnitConversionSpec],
    pub series_adapters: &'a [crate::DataFlowFloatSeriesAdapterSpec],
    pub int_adapters: &'a [crate::DataFlowIntAdapterSpec],
}

/// Authoritative manifest for a compiled DoofusDock application package directory (`P15-01`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationPackageManifest {
    pub schema_version: u32,
    pub app_id: String,
    pub name: String,
    pub version: String,
    pub theme_package_path: String,
    pub application_ir_path: String,
    pub layout_ir_path: String,
    pub semantic_spec_path: String,
    pub capability_plan_path: String,
    pub provenance_path: String,
    pub urne_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_snapshot_path: Option<String>,
    pub cache_fingerprint: String,
    #[serde(default)]
    pub file_digests: BTreeMap<String, String>,
    #[serde(default)]
    pub promoted_capabilities: Vec<String>,
    pub extension_id: String,
}

impl ApplicationPackageManifest {
    pub fn default_paths(
        app_id: &str,
        name: &str,
        version: &str,
        theme_package_path: &str,
        cache_fingerprint: &str,
    ) -> Self {
        let clean = sanitize_ext_token(app_id);
        Self {
            schema_version: APPLICATION_PACKAGE_SCHEMA_VERSION,
            app_id: app_id.to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
            theme_package_path: theme_package_path.to_owned(),
            application_ir_path: "compilation/application-ir.json".into(),
            layout_ir_path: "compilation/layout-ir.json".into(),
            semantic_spec_path: "compilation/semantic-spec.json".into(),
            capability_plan_path: "compilation/capability-plan.json".into(),
            provenance_path: "evidence/provenance.json".into(),
            urne_path: "compilation/app-urne.json".into(),
            state_snapshot_path: Some("state/default-snapshot.json".into()),
            cache_fingerprint: cache_fingerprint.to_owned(),
            file_digests: BTreeMap::new(),
            promoted_capabilities: Vec::new(),
            extension_id: format!("app:{clean}"),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != APPLICATION_PACKAGE_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported ApplicationPackageManifest schema_version {}; expected {APPLICATION_PACKAGE_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.app_id.trim().is_empty()
            || self.name.trim().is_empty()
            || self.theme_package_path.trim().is_empty()
        {
            return Err("ApplicationPackageManifest requires non-empty app_id, name, and theme_package_path.".into());
        }
        for rel in [
            self.application_ir_path.as_str(),
            self.layout_ir_path.as_str(),
            self.semantic_spec_path.as_str(),
            self.capability_plan_path.as_str(),
            self.provenance_path.as_str(),
            self.urne_path.as_str(),
        ] {
            ensure_safe_rel_path(rel)?;
        }
        if let Some(ref snap) = self.state_snapshot_path {
            ensure_safe_rel_path(snap)?;
        }
        for key in self.file_digests.keys() {
            ensure_safe_rel_path(key)?;
        }
        Ok(())
    }
}

/// Write a validated, SHA-256 sealed application package directory (`P15-01`, `P17-16`).
pub fn write_application_package_dir(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
) -> Result<(), String> {
    app_ir.validate()?;
    manifest.validate()?;

    fs::create_dir_all(dir.join("compilation")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join("evidence")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join("state")).map_err(|e| e.to_string())?;

    let mut digests = BTreeMap::new();
    let mut write_hashed = |rel: &str, bytes: &[u8]| -> Result<(), String> {
        ensure_safe_rel_path(rel)?;
        let dst = dir.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&dst, bytes).map_err(|e| format!("Failed writing {}: {e}", dst.display()))?;
        digests.insert(rel.to_owned(), sha256_hex(bytes));
        Ok(())
    };

    write_hashed(
        &manifest.application_ir_path,
        serde_json::to_string_pretty(app_ir)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.layout_ir_path,
        serde_json::to_string_pretty(&app_ir.layout_ir)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.semantic_spec_path,
        serde_json::to_string_pretty(&app_ir.semantic_spec)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.capability_plan_path,
        serde_json::to_string_pretty(&app_ir.capability_plan)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.provenance_path,
        serde_json::to_string_pretty(&app_ir.provenance)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.urne_path,
        serde_json::to_string_pretty(urne)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    if let Some(ref snap_rel) = manifest.state_snapshot_path {
        let default_snap = app_ir.initial_state_snapshot();
        let snap = snapshot.unwrap_or(&default_snap);
        write_hashed(
            snap_rel,
            serde_json::to_string_pretty(snap)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )?;
    }

    manifest.file_digests = digests;
    let manifest_bytes = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?;
    fs::write(dir.join("app-manifest.json"), manifest_bytes)
        .map_err(|e| format!("Failed writing app-manifest.json: {e}"))
}

/// Write a package with an optional, independently versioned numeric-control mapping sidecar.
/// The existing Application IR and manifest layouts stay unchanged; the sidecar path is sealed
/// through the manifest's existing file digest map.
pub fn write_application_package_dir_with_numeric_mappings(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    mappings: &[crate::NumericControlMappingSpec],
) -> Result<(), String> {
    app_ir.validate_numeric_control_mappings(mappings)?;
    write_application_package_dir(dir, manifest, app_ir, urne, snapshot)?;
    if mappings.is_empty() {
        return Ok(());
    }

    let bytes = serde_json::to_vec_pretty(mappings).map_err(|error| error.to_string())?;
    let sidecar_path = dir.join(NUMERIC_CONTROL_MAPPINGS_PATH);
    atomic_write_file(&sidecar_path, &bytes)?;

    let mut next_manifest = manifest.clone();
    next_manifest
        .file_digests
        .insert(NUMERIC_CONTROL_MAPPINGS_PATH.into(), sha256_hex(&bytes));
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    *manifest = next_manifest;
    Ok(())
}

/// Write optional normalized-control and streaming-buffer policies as separately sealed
/// compilation sidecars. Existing package and Application IR schemas remain unchanged.
pub fn write_application_package_dir_with_runtime_sidecars(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    sidecars: &ApplicationRuntimeSidecars,
) -> Result<(), String> {
    app_ir.validate_numeric_control_mappings(&sidecars.numeric_control_mappings)?;
    crate::ApplicationDataFlowStreams::from_ir(app_ir, &sidecars.data_flow_buffer_policies)?;
    crate::validate_data_flow_port_contracts(app_ir, &sidecars.data_flow_port_contracts)?;
    app_ir.validate_command_execution_policies(&sidecars.command_execution_policies)?;
    write_application_package_dir(dir, manifest, app_ir, urne, snapshot)?;

    let mut next_manifest = manifest.clone();
    if !sidecars.numeric_control_mappings.is_empty() {
        let bytes = serde_json::to_vec_pretty(&sidecars.numeric_control_mappings)
            .map_err(|error| format!("Failed serializing numeric control mappings: {error}"))?;
        atomic_write_file(&dir.join(NUMERIC_CONTROL_MAPPINGS_PATH), &bytes)?;
        next_manifest
            .file_digests
            .insert(NUMERIC_CONTROL_MAPPINGS_PATH.into(), sha256_hex(&bytes));
    }
    if !sidecars.data_flow_buffer_policies.is_empty() {
        let bytes = serde_json::to_vec_pretty(&sidecars.data_flow_buffer_policies)
            .map_err(|error| format!("Failed serializing data-flow buffer policies: {error}"))?;
        atomic_write_file(&dir.join(DATA_FLOW_BUFFER_POLICIES_PATH), &bytes)?;
        next_manifest
            .file_digests
            .insert(DATA_FLOW_BUFFER_POLICIES_PATH.into(), sha256_hex(&bytes));
    }
    if !sidecars.data_flow_port_contracts.is_empty() {
        let envelope = crate::data_flow_contracts::DataFlowPortContractsFile {
            schema_version: crate::DATA_FLOW_PORT_CONTRACTS_SCHEMA_VERSION,
            contracts: sidecars.data_flow_port_contracts.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&envelope)
            .map_err(|error| format!("Failed serializing data-flow port contracts: {error}"))?;
        atomic_write_file(&dir.join(DATA_FLOW_PORT_CONTRACTS_PATH), &bytes)?;
        next_manifest
            .file_digests
            .insert(DATA_FLOW_PORT_CONTRACTS_PATH.into(), sha256_hex(&bytes));
    }
    if !sidecars.command_execution_policies.is_empty() {
        let bytes = serde_json::to_vec_pretty(&sidecars.command_execution_policies)
            .map_err(|error| format!("Failed serializing command execution policies: {error}"))?;
        atomic_write_file(&dir.join(COMMAND_EXECUTION_POLICIES_PATH), &bytes)?;
        next_manifest
            .file_digests
            .insert(COMMAND_EXECUTION_POLICIES_PATH.into(), sha256_hex(&bytes));
    }
    if next_manifest != *manifest {
        let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
            .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
        atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
        *manifest = next_manifest;
    }
    Ok(())
}

/// Atomically add or replace the optional, digest-sealed command presentation sidecar.
/// The package and unrelated sidecars remain untouched; declarations reference existing IDs.
pub fn write_application_command_presentations_sidecar(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    presentations: &[crate::CommandPresentationSpec],
) -> Result<(), String> {
    crate::validate_command_presentations(&app_ir.commands, presentations)?;
    let (disk_manifest, disk_ir, _) = load_application_package_with_runtime_sidecars(dir)?;
    if &disk_manifest != manifest || &disk_ir != app_ir {
        return Err(
            "Command presentation write rejected a stale package manifest or Application IR."
                .into(),
        );
    }
    let envelope = crate::CommandPresentationsFile {
        schema_version: crate::COMMAND_PRESENTATIONS_SCHEMA_VERSION,
        commands: presentations.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&envelope)
        .map_err(|error| format!("Failed serializing command presentations: {error}"))?;
    let sidecar_path = dir.join(COMMAND_PRESENTATIONS_PATH);
    let previous_sidecar = match fs::read(&sidecar_path) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(format!(
                "Failed reading previous command presentations: {error}"
            ));
        }
    };
    atomic_write_file(&sidecar_path, &bytes)?;
    let mut next_manifest = disk_manifest;
    next_manifest
        .file_digests
        .insert(COMMAND_PRESENTATIONS_PATH.into(), sha256_hex(&bytes));
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    if let Err(error) = atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes) {
        match previous_sidecar {
            Some(previous) => atomic_write_file(&sidecar_path, &previous).map_err(|restore| {
                format!("Manifest publication failed ({error}); restoring previous command presentations also failed: {restore}")
            })?,
            None => fs::remove_file(&sidecar_path).map_err(|restore| {
                format!("Manifest publication failed ({error}); removing unreferenced command presentations also failed: {restore}")
            })?,
        }
        return Err(error);
    }
    *manifest = next_manifest;
    Ok(())
}

/// Load a package and its validated optional command presentation declarations.
pub fn load_application_package_with_command_presentations(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        Vec<crate::CommandPresentationSpec>,
    ),
    String,
> {
    let (manifest, app_ir, _) = load_application_package_with_runtime_sidecars(dir)?;
    let presentations = load_command_presentations_from_manifest(dir, &manifest, &app_ir)?;
    Ok((manifest, app_ir, presentations))
}

/// Load a package using the legacy host loader's validation scope plus command presentations.
///
/// This is for hosts that historically used `load_and_validate_application_package_dir` and
/// must not begin validating unrelated runtime sidecars as part of presentation adoption.
pub fn load_application_package_with_command_presentations_for_host_compat(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        Vec<crate::CommandPresentationSpec>,
    ),
    String,
> {
    let (manifest, app_ir) = load_and_validate_application_package_dir(dir)?;
    let presentations = load_command_presentations_from_manifest(dir, &manifest, &app_ir)?;
    Ok((manifest, app_ir, presentations))
}

fn load_command_presentations_from_manifest(
    dir: &Path,
    manifest: &ApplicationPackageManifest,
    app_ir: &ApplicationIr,
) -> Result<Vec<crate::CommandPresentationSpec>, String> {
    if !manifest
        .file_digests
        .contains_key(COMMAND_PRESENTATIONS_PATH)
    {
        return Ok(Vec::new());
    }
    let path = dir.join(COMMAND_PRESENTATIONS_PATH);
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("Failed reading command presentations: {error}"))?;
    let envelope: crate::CommandPresentationsFile = serde_json::from_str(&raw)
        .map_err(|error| format!("Invalid command presentations JSON: {error}"))?;
    if envelope.schema_version != crate::COMMAND_PRESENTATIONS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported command presentations schema_version {}; expected {}.",
            envelope.schema_version,
            crate::COMMAND_PRESENTATIONS_SCHEMA_VERSION
        ));
    }
    crate::validate_command_presentations(&app_ir.commands, &envelope.commands)?;
    Ok(envelope.commands)
}

/// Write runtime sidecars plus an optional versioned signal-family sidecar.
/// Existing `ApplicationRuntimeSidecars` and port-contract APIs remain unchanged.
pub fn write_application_package_dir_with_signal_contracts(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    sidecars: &ApplicationRuntimeSidecars,
    signal_contracts: &[crate::DataFlowPortSignalContract],
) -> Result<(), String> {
    crate::validate_data_flow_port_signal_contracts(
        app_ir,
        &sidecars.data_flow_port_contracts,
        signal_contracts,
    )?;
    write_application_package_dir_with_runtime_sidecars(
        dir, manifest, app_ir, urne, snapshot, sidecars,
    )?;
    if signal_contracts.is_empty() {
        return Ok(());
    }
    let envelope = crate::data_flow_contracts::DataFlowPortSignalContractsFile {
        schema_version: crate::DATA_FLOW_PORT_SIGNAL_CONTRACTS_SCHEMA_VERSION,
        contracts: signal_contracts.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&envelope)
        .map_err(|error| format!("Failed serializing data-flow signal contracts: {error}"))?;
    atomic_write_file(&dir.join(DATA_FLOW_PORT_SIGNAL_CONTRACTS_PATH), &bytes)?;
    let mut next_manifest = manifest.clone();
    next_manifest.file_digests.insert(
        DATA_FLOW_PORT_SIGNAL_CONTRACTS_PATH.into(),
        sha256_hex(&bytes),
    );
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    *manifest = next_manifest;
    Ok(())
}

/// Write runtime sidecars, signal declarations, and explicit numeric edge adapters.
pub fn write_application_package_dir_with_data_flow_adapters(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    options: &DataFlowAdapterPackageOptions<'_>,
) -> Result<(), String> {
    crate::validate_data_flow_numeric_adapters(
        app_ir,
        &options.runtime_sidecars.data_flow_port_contracts,
        options.numeric_adapters,
    )?;
    write_application_package_dir_with_signal_contracts(
        dir,
        manifest,
        app_ir,
        urne,
        snapshot,
        options.runtime_sidecars,
        options.signal_contracts,
    )?;
    if options.numeric_adapters.is_empty() {
        return Ok(());
    }
    let envelope = crate::data_flow_contracts::DataFlowNumericAdaptersFile {
        schema_version: crate::DATA_FLOW_NUMERIC_ADAPTERS_SCHEMA_VERSION,
        adapters: options.numeric_adapters.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&envelope)
        .map_err(|error| format!("Failed serializing data-flow numeric adapters: {error}"))?;
    atomic_write_file(&dir.join(DATA_FLOW_NUMERIC_ADAPTERS_PATH), &bytes)?;
    let mut next_manifest = manifest.clone();
    next_manifest
        .file_digests
        .insert(DATA_FLOW_NUMERIC_ADAPTERS_PATH.into(), sha256_hex(&bytes));
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    *manifest = next_manifest;
    Ok(())
}

/// Write explicit physical data-flow unit conversions as a separate digest-sealed sidecar.
/// Existing package and adapter APIs remain source-compatible.
pub fn write_application_package_dir_with_data_flow_unit_conversions(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    options: &DataFlowAdapterPackageOptions<'_>,
    conversions: &[crate::DataFlowUnitConversionSpec],
) -> Result<(), String> {
    let all_options = DataFlowAllAdaptersPackageOptions {
        runtime_sidecars: options.runtime_sidecars,
        signal_contracts: options.signal_contracts,
        numeric_adapters: options.numeric_adapters,
        unit_conversions: conversions,
        series_adapters: &[],
        int_adapters: &[],
    };
    write_application_package_dir_with_data_flow_all_adapters(
        dir,
        manifest,
        app_ir,
        urne,
        snapshot,
        &all_options,
    )
}

/// Persist explicit FloatSeries range adapters in their own digest-sealed sidecar.
pub fn write_application_package_dir_with_data_flow_series_adapters(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    options: &DataFlowAdapterPackageOptions<'_>,
    series_adapters: &[crate::DataFlowFloatSeriesAdapterSpec],
) -> Result<(), String> {
    let all_options = DataFlowAllAdaptersPackageOptions {
        runtime_sidecars: options.runtime_sidecars,
        signal_contracts: options.signal_contracts,
        numeric_adapters: options.numeric_adapters,
        unit_conversions: &[],
        series_adapters,
        int_adapters: &[],
    };
    write_application_package_dir_with_data_flow_all_adapters(
        dir,
        manifest,
        app_ir,
        urne,
        snapshot,
        &all_options,
    )
}

/// Persist exact integer affine adapters in the digest-sealed application package.
pub fn write_application_package_dir_with_data_flow_int_adapters(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    options: &DataFlowAdapterPackageOptions<'_>,
    int_adapters: &[crate::DataFlowIntAdapterSpec],
) -> Result<(), String> {
    let all_options = DataFlowAllAdaptersPackageOptions {
        runtime_sidecars: options.runtime_sidecars,
        signal_contracts: options.signal_contracts,
        numeric_adapters: options.numeric_adapters,
        unit_conversions: &[],
        series_adapters: &[],
        int_adapters,
    };
    write_application_package_dir_with_data_flow_all_adapters(
        dir,
        manifest,
        app_ir,
        urne,
        snapshot,
        &all_options,
    )
}

/// Write scalar, physical-unit, and FloatSeries adapters together so one package operation keeps
/// all supplied data-flow contracts in the manifest digest map.
pub fn write_application_package_dir_with_data_flow_all_adapters(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    options: &DataFlowAllAdaptersPackageOptions<'_>,
) -> Result<(), String> {
    crate::validate_data_flow_unit_conversions(
        app_ir,
        &options.runtime_sidecars.data_flow_port_contracts,
        options.unit_conversions,
    )?;
    crate::validate_data_flow_float_series_adapters(
        app_ir,
        &options.runtime_sidecars.data_flow_port_contracts,
        options.series_adapters,
    )?;
    crate::validate_data_flow_int_adapters(
        app_ir,
        &options.runtime_sidecars.data_flow_port_contracts,
        options.int_adapters,
    )?;
    validate_data_flow_adapter_kind_collisions(
        options.numeric_adapters,
        options.unit_conversions,
        options.series_adapters,
        options.int_adapters,
    )?;
    let base_options = DataFlowAdapterPackageOptions {
        runtime_sidecars: options.runtime_sidecars,
        signal_contracts: options.signal_contracts,
        numeric_adapters: options.numeric_adapters,
    };
    write_application_package_dir_with_data_flow_adapters(
        dir,
        manifest,
        app_ir,
        urne,
        snapshot,
        &base_options,
    )?;
    let mut next_manifest = manifest.clone();
    if !options.unit_conversions.is_empty() {
        let envelope = crate::data_flow_contracts::DataFlowUnitConversionsFile {
            schema_version: crate::DATA_FLOW_UNIT_CONVERSIONS_SCHEMA_VERSION,
            conversions: options.unit_conversions.to_vec(),
        };
        let bytes = serde_json::to_vec_pretty(&envelope)
            .map_err(|error| format!("Failed serializing data-flow unit conversions: {error}"))?;
        atomic_write_file(&dir.join(DATA_FLOW_UNIT_CONVERSIONS_PATH), &bytes)?;
        next_manifest
            .file_digests
            .insert(DATA_FLOW_UNIT_CONVERSIONS_PATH.into(), sha256_hex(&bytes));
    }
    if !options.series_adapters.is_empty() {
        let envelope = crate::data_flow_contracts::DataFlowFloatSeriesAdaptersFile {
            schema_version: crate::DATA_FLOW_FLOAT_SERIES_ADAPTERS_SCHEMA_VERSION,
            adapters: options.series_adapters.to_vec(),
        };
        let bytes = serde_json::to_vec_pretty(&envelope)
            .map_err(|error| format!("Failed serializing FloatSeries adapters: {error}"))?;
        atomic_write_file(&dir.join(DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH), &bytes)?;
        next_manifest.file_digests.insert(
            DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH.into(),
            sha256_hex(&bytes),
        );
    }
    if !options.int_adapters.is_empty() {
        let envelope = crate::data_flow_contracts::DataFlowIntAdaptersFile {
            schema_version: crate::DATA_FLOW_INT_ADAPTERS_SCHEMA_VERSION,
            adapters: options.int_adapters.to_vec(),
        };
        let bytes = serde_json::to_vec_pretty(&envelope)
            .map_err(|error| format!("Failed serializing integer adapters: {error}"))?;
        atomic_write_file(&dir.join(DATA_FLOW_INT_ADAPTERS_PATH), &bytes)?;
        next_manifest
            .file_digests
            .insert(DATA_FLOW_INT_ADAPTERS_PATH.into(), sha256_hex(&bytes));
    }
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    *manifest = next_manifest;
    Ok(())
}

/// Write the full set of current data-flow adapters plus optional sampled-port clock bindings.
/// The clock sidecar is appended after all existing writers so their digests remain intact.
pub fn write_application_package_dir_with_data_flow_adapters_and_clocks(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    options: &DataFlowAllAdaptersPackageOptions<'_>,
    clock_contracts: &[crate::DataFlowPortClockContract],
) -> Result<(), String> {
    crate::validate_data_flow_port_clock_contracts(
        app_ir,
        &options.runtime_sidecars.data_flow_port_contracts,
        options.signal_contracts,
        clock_contracts,
    )?;
    write_application_package_dir_with_data_flow_all_adapters(
        dir, manifest, app_ir, urne, snapshot, options,
    )?;
    if clock_contracts.is_empty() {
        return Ok(());
    }
    let envelope = crate::data_flow_contracts::DataFlowPortClockContractsFile {
        schema_version: crate::DATA_FLOW_PORT_CLOCK_CONTRACTS_SCHEMA_VERSION,
        contracts: clock_contracts.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&envelope)
        .map_err(|error| format!("Failed serializing data-flow port clock contracts: {error}"))?;
    atomic_write_file(&dir.join(DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH), &bytes)?;
    let mut next_manifest = manifest.clone();
    next_manifest.file_digests.insert(
        DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH.into(),
        sha256_hex(&bytes),
    );
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    *manifest = next_manifest;
    Ok(())
}

/// Write runtime sidecars plus optional numeric automation lanes as a separately versioned,
/// digest-sealed package artifact. Each lane must target a declared numeric mapping.
pub fn write_application_package_dir_with_automation_lanes(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
    sidecars: &ApplicationRuntimeSidecars,
    automation_lanes: &[crate::NumericAutomationLane],
) -> Result<(), String> {
    validate_numeric_automation_lanes(automation_lanes, &sidecars.numeric_control_mappings)?;
    write_application_package_dir_with_runtime_sidecars(
        dir, manifest, app_ir, urne, snapshot, sidecars,
    )?;
    if automation_lanes.is_empty() {
        return Ok(());
    }
    let envelope = NumericAutomationLanesFile {
        schema_version: NUMERIC_AUTOMATION_LANES_SCHEMA_VERSION,
        lanes: automation_lanes.to_vec(),
    };
    let bytes = serde_json::to_vec_pretty(&envelope)
        .map_err(|error| format!("Failed serializing numeric automation lanes: {error}"))?;
    atomic_write_file(&dir.join(NUMERIC_AUTOMATION_LANES_PATH), &bytes)?;
    let mut next_manifest = manifest.clone();
    next_manifest
        .file_digests
        .insert(NUMERIC_AUTOMATION_LANES_PATH.into(), sha256_hex(&bytes));
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    *manifest = next_manifest;
    Ok(())
}

/// Load a package with validated runtime sidecars and optional persisted automation lanes.
/// Legacy packages without automation data return an empty lane vector.
pub fn load_application_package_with_automation_lanes(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        ApplicationRuntimeSidecars,
        Vec<crate::NumericAutomationLane>,
    ),
    String,
> {
    let (manifest, app_ir, sidecars) = load_application_package_with_runtime_sidecars(dir)?;
    let lane_paths = numeric_automation_lane_paths(&manifest);
    if lane_paths.len() > 1 {
        return Err(
            "Application package contains multiple numeric automation lane sidecars.".into(),
        );
    }
    let lanes = if let Some(lane_path) = lane_paths.first() {
        let raw = fs::read_to_string(dir.join(lane_path))
            .map_err(|error| format!("Failed reading numeric automation lanes: {error}"))?;
        let envelope: NumericAutomationLanesFile = serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid numeric automation lanes JSON: {error}"))?;
        if envelope.schema_version != NUMERIC_AUTOMATION_LANES_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported numeric automation lanes schema_version {}; expected {}.",
                envelope.schema_version, NUMERIC_AUTOMATION_LANES_SCHEMA_VERSION
            ));
        }
        validate_numeric_automation_lanes(&envelope.lanes, &sidecars.numeric_control_mappings)?;
        envelope.lanes
    } else {
        Vec::new()
    };
    Ok((manifest, app_ir, sidecars, lanes))
}

/// Save committed automation edits into an existing, digest-verified package.
/// The lane file is written under a content-addressed name before the manifest is
/// atomically switched, so interruption leaves the previous package readable.
pub fn save_application_package_automation_lanes(
    dir: &Path,
    lanes: &[crate::NumericAutomationLane],
) -> Result<ApplicationPackageManifest, String> {
    let (mut manifest, _, sidecars, _) = load_application_package_with_automation_lanes(dir)?;
    validate_numeric_automation_lanes(lanes, &sidecars.numeric_control_mappings)?;

    let mut next_manifest = manifest.clone();
    next_manifest
        .file_digests
        .retain(|path, _| !is_numeric_automation_lane_path(path));
    if !lanes.is_empty() {
        let envelope = NumericAutomationLanesFile {
            schema_version: NUMERIC_AUTOMATION_LANES_SCHEMA_VERSION,
            lanes: lanes.to_vec(),
        };
        let bytes = serde_json::to_vec_pretty(&envelope)
            .map_err(|error| format!("Failed serializing numeric automation lanes: {error}"))?;
        let path = format!(
            "{NUMERIC_AUTOMATION_LANES_GENERATION_PREFIX}{}.json",
            sha256_hex(&bytes)
        );
        atomic_write_file(&dir.join(&path), &bytes)?;
        next_manifest.file_digests.insert(path, sha256_hex(&bytes));
    }
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    manifest = next_manifest;
    Ok(manifest)
}

fn is_numeric_automation_lane_path(path: &str) -> bool {
    path == NUMERIC_AUTOMATION_LANES_PATH
        || (path.starts_with(NUMERIC_AUTOMATION_LANES_GENERATION_PREFIX) && path.ends_with(".json"))
}

fn numeric_automation_lane_paths(manifest: &ApplicationPackageManifest) -> Vec<String> {
    manifest
        .file_digests
        .keys()
        .filter(|path| is_numeric_automation_lane_path(path))
        .cloned()
        .collect()
}

/// Load optional numeric-control authorization bindings from a validated package.
/// Legacy packages return an empty vector and retain their existing runtime behavior.
pub fn load_application_package_numeric_control_authorizations(
    dir: &Path,
) -> Result<Vec<crate::NumericControlAuthorizationSpec>, String> {
    let (manifest, app_ir, _) = load_application_package_with_runtime_sidecars(dir)?;
    let paths = numeric_control_authorization_paths(&manifest);
    if paths.len() > 1 {
        return Err(
            "Application package contains multiple numeric control authorization sidecars.".into(),
        );
    }
    let Some(path) = paths.first() else {
        return Ok(Vec::new());
    };
    let raw = fs::read_to_string(dir.join(path))
        .map_err(|error| format!("Failed reading numeric control authorizations: {error}"))?;
    let envelope: NumericControlAuthorizationsFile = serde_json::from_str(&raw)
        .map_err(|error| format!("Invalid numeric control authorizations JSON: {error}"))?;
    if envelope.schema_version != NUMERIC_CONTROL_AUTHORIZATIONS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported numeric control authorizations schema_version {}; expected {}.",
            envelope.schema_version, NUMERIC_CONTROL_AUTHORIZATIONS_SCHEMA_VERSION
        ));
    }
    app_ir.validate_numeric_control_authorizations(&envelope.authorizations)?;
    Ok(envelope.authorizations)
}

/// Save optional numeric-control authorization bindings into an existing validated package.
/// A content-addressed sidecar is published before its manifest reference, preserving the prior
/// package if a write is interrupted before the atomic manifest replacement.
pub fn save_application_package_numeric_control_authorizations(
    dir: &Path,
    authorizations: &[crate::NumericControlAuthorizationSpec],
) -> Result<ApplicationPackageManifest, String> {
    let (manifest, app_ir, _) = load_application_package_with_runtime_sidecars(dir)?;
    app_ir.validate_numeric_control_authorizations(authorizations)?;
    let mut next_manifest = manifest;
    next_manifest
        .file_digests
        .retain(|path, _| !is_numeric_control_authorization_path(path));
    if !authorizations.is_empty() {
        let envelope = NumericControlAuthorizationsFile {
            schema_version: NUMERIC_CONTROL_AUTHORIZATIONS_SCHEMA_VERSION,
            authorizations: authorizations.to_vec(),
        };
        let bytes = serde_json::to_vec_pretty(&envelope).map_err(|error| {
            format!("Failed serializing numeric control authorizations: {error}")
        })?;
        let path = format!(
            "{NUMERIC_CONTROL_AUTHORIZATIONS_GENERATION_PREFIX}{}.json",
            sha256_hex(&bytes)
        );
        atomic_write_file(&dir.join(&path), &bytes)?;
        next_manifest.file_digests.insert(path, sha256_hex(&bytes));
    }
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    Ok(next_manifest)
}

fn is_numeric_control_authorization_path(path: &str) -> bool {
    path == NUMERIC_CONTROL_AUTHORIZATIONS_PATH
        || (path.starts_with(NUMERIC_CONTROL_AUTHORIZATIONS_GENERATION_PREFIX)
            && path.ends_with(".json"))
}

fn numeric_control_authorization_paths(manifest: &ApplicationPackageManifest) -> Vec<String> {
    manifest
        .file_digests
        .keys()
        .filter(|path| is_numeric_control_authorization_path(path))
        .cloned()
        .collect()
}

/// Load optional oscillator overlays from a validated package and confirm they target persisted
/// automation lanes and declared numeric mappings.
pub fn load_application_package_numeric_modulation_overlays(
    dir: &Path,
) -> Result<Vec<crate::NumericModulationOverlay>, String> {
    let (manifest, _, sidecars, lanes) = load_application_package_with_automation_lanes(dir)?;
    let paths = numeric_modulation_overlay_paths(&manifest);
    if paths.len() > 1 {
        return Err("Application package contains multiple numeric modulation sidecars.".into());
    }
    let Some(path) = paths.first() else {
        return Ok(Vec::new());
    };
    let raw = fs::read_to_string(dir.join(path))
        .map_err(|error| format!("Failed reading numeric modulation overlays: {error}"))?;
    let envelope: NumericModulationOverlaysFile = serde_json::from_str(&raw)
        .map_err(|error| format!("Invalid numeric modulation overlays JSON: {error}"))?;
    if envelope.schema_version != NUMERIC_MODULATION_OVERLAYS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported numeric modulation overlays schema_version {}; expected {}.",
            envelope.schema_version, NUMERIC_MODULATION_OVERLAYS_SCHEMA_VERSION
        ));
    }
    crate::validate_numeric_modulation_overlays(
        &envelope.overlays,
        &lanes,
        &sidecars.numeric_control_mappings,
    )?;
    Ok(envelope.overlays)
}

/// Save oscillator overlays into an existing package after validating their lane/mapping targets.
/// Sidecar generations are content-addressed and the manifest switches atomically last.
pub fn save_application_package_numeric_modulation_overlays(
    dir: &Path,
    overlays: &[crate::NumericModulationOverlay],
) -> Result<ApplicationPackageManifest, String> {
    let (manifest, _, sidecars, lanes) = load_application_package_with_automation_lanes(dir)?;
    crate::validate_numeric_modulation_overlays(
        overlays,
        &lanes,
        &sidecars.numeric_control_mappings,
    )?;
    let mut next_manifest = manifest;
    next_manifest
        .file_digests
        .retain(|path, _| !is_numeric_modulation_overlay_path(path));
    if !overlays.is_empty() {
        let envelope = NumericModulationOverlaysFile {
            schema_version: NUMERIC_MODULATION_OVERLAYS_SCHEMA_VERSION,
            overlays: overlays.to_vec(),
        };
        let bytes = serde_json::to_vec_pretty(&envelope)
            .map_err(|error| format!("Failed serializing numeric modulation overlays: {error}"))?;
        let path = format!(
            "{NUMERIC_MODULATION_OVERLAYS_GENERATION_PREFIX}{}.json",
            sha256_hex(&bytes)
        );
        atomic_write_file(&dir.join(&path), &bytes)?;
        next_manifest.file_digests.insert(path, sha256_hex(&bytes));
    }
    let manifest_bytes = serde_json::to_vec_pretty(&next_manifest)
        .map_err(|error| format!("Failed serializing application manifest: {error}"))?;
    atomic_write_file(&dir.join("app-manifest.json"), &manifest_bytes)?;
    Ok(next_manifest)
}

fn is_numeric_modulation_overlay_path(path: &str) -> bool {
    path == NUMERIC_MODULATION_OVERLAYS_PATH
        || (path.starts_with(NUMERIC_MODULATION_OVERLAYS_GENERATION_PREFIX)
            && path.ends_with(".json"))
}

fn numeric_modulation_overlay_paths(manifest: &ApplicationPackageManifest) -> Vec<String> {
    manifest
        .file_digests
        .keys()
        .filter(|path| is_numeric_modulation_overlay_path(path))
        .cloned()
        .collect()
}

fn validate_numeric_automation_lanes(
    lanes: &[crate::NumericAutomationLane],
    mappings: &[crate::NumericControlMappingSpec],
) -> Result<(), String> {
    let mut control_ids = std::collections::BTreeSet::new();
    for lane in lanes {
        lane.validate()?;
        if !control_ids.insert(lane.control_id.as_str()) {
            return Err(format!(
                "Duplicate numeric automation lane for control '{}'.",
                lane.control_id
            ));
        }
        if !mappings
            .iter()
            .any(|mapping| mapping.control_id == lane.control_id)
        {
            return Err(format!(
                "Numeric automation lane '{}' has no numeric control mapping.",
                lane.control_id
            ));
        }
    }
    Ok(())
}

/// Load a package and all supported optional runtime sidecars after digest and IR validation.
pub fn load_application_package_with_runtime_sidecars(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        ApplicationRuntimeSidecars,
    ),
    String,
> {
    let (manifest, app_ir, numeric_control_mappings) =
        load_application_package_with_numeric_mappings(dir)?;
    let data_flow_buffer_policies = if manifest
        .file_digests
        .contains_key(DATA_FLOW_BUFFER_POLICIES_PATH)
    {
        let path = dir.join(DATA_FLOW_BUFFER_POLICIES_PATH);
        let raw = fs::read_to_string(&path)
            .map_err(|error| format!("Failed reading data-flow buffer policies: {error}"))?;
        let policies: Vec<crate::DataFlowBufferPolicy> = serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid data-flow buffer policies JSON: {error}"))?;
        crate::ApplicationDataFlowStreams::from_ir(&app_ir, &policies)?;
        policies
    } else {
        Vec::new()
    };
    let command_execution_policies = if manifest
        .file_digests
        .contains_key(COMMAND_EXECUTION_POLICIES_PATH)
    {
        let path = dir.join(COMMAND_EXECUTION_POLICIES_PATH);
        let raw = fs::read_to_string(&path)
            .map_err(|error| format!("Failed reading command execution policies: {error}"))?;
        let policies: Vec<crate::CommandExecutionPolicySpec> = serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid command execution policies JSON: {error}"))?;
        app_ir.validate_command_execution_policies(&policies)?;
        policies
    } else {
        Vec::new()
    };
    let data_flow_port_contracts = if manifest
        .file_digests
        .contains_key(DATA_FLOW_PORT_CONTRACTS_PATH)
    {
        let path = dir.join(DATA_FLOW_PORT_CONTRACTS_PATH);
        let raw = fs::read_to_string(&path)
            .map_err(|error| format!("Failed reading data-flow port contracts: {error}"))?;
        let envelope: crate::data_flow_contracts::DataFlowPortContractsFile =
            serde_json::from_str(&raw)
                .map_err(|error| format!("Invalid data-flow port contracts JSON: {error}"))?;
        if envelope.schema_version != crate::DATA_FLOW_PORT_CONTRACTS_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported data-flow port contracts schema_version {}; expected {}.",
                envelope.schema_version,
                crate::DATA_FLOW_PORT_CONTRACTS_SCHEMA_VERSION
            ));
        }
        crate::validate_data_flow_port_contracts(&app_ir, &envelope.contracts)?;
        envelope.contracts
    } else {
        Vec::new()
    };
    let signal_contracts =
        load_data_flow_port_signal_contracts(dir, &manifest, &app_ir, &data_flow_port_contracts)?;
    let _clock_contracts = load_data_flow_port_clock_contracts(
        dir,
        &manifest,
        &app_ir,
        &data_flow_port_contracts,
        &signal_contracts,
    )?;
    let numeric_adapters =
        load_data_flow_numeric_adapters(dir, &manifest, &app_ir, &data_flow_port_contracts)?;
    let unit_conversions =
        load_data_flow_unit_conversions(dir, &manifest, &app_ir, &data_flow_port_contracts)?;
    let series_adapters =
        load_data_flow_float_series_adapters(dir, &manifest, &app_ir, &data_flow_port_contracts)?;
    let int_adapters =
        load_data_flow_int_adapters(dir, &manifest, &app_ir, &data_flow_port_contracts)?;
    validate_data_flow_adapter_kind_collisions(
        &numeric_adapters,
        &unit_conversions,
        &series_adapters,
        &int_adapters,
    )?;
    let _command_presentations = load_command_presentations_from_manifest(dir, &manifest, &app_ir)?;
    Ok((
        manifest,
        app_ir,
        ApplicationRuntimeSidecars {
            numeric_control_mappings,
            data_flow_buffer_policies,
            data_flow_port_contracts,
            command_execution_policies,
        },
    ))
}

/// Load a package and return its validated optional runtime and signal-family sidecars.
pub fn load_application_package_with_signal_contracts(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        ApplicationRuntimeSidecars,
        Vec<crate::DataFlowPortSignalContract>,
    ),
    String,
> {
    let (manifest, app_ir, sidecars) = load_application_package_with_runtime_sidecars(dir)?;
    let signal_contracts = load_data_flow_port_signal_contracts(
        dir,
        &manifest,
        &app_ir,
        &sidecars.data_flow_port_contracts,
    )?;
    Ok((manifest, app_ir, sidecars, signal_contracts))
}

/// Load a package and return validated optional stream clock contracts as well as signal families.
pub fn load_application_package_with_stream_clock_contracts(
    dir: &Path,
) -> Result<ApplicationStreamClockContracts, String> {
    let (manifest, app_ir, sidecars, signal_contracts) =
        load_application_package_with_signal_contracts(dir)?;
    let clock_contracts = load_data_flow_port_clock_contracts(
        dir,
        &manifest,
        &app_ir,
        &sidecars.data_flow_port_contracts,
        &signal_contracts,
    )?;
    Ok(ApplicationStreamClockContracts {
        manifest,
        app_ir,
        runtime_sidecars: sidecars,
        signal_contracts,
        clock_contracts,
    })
}

fn load_data_flow_port_signal_contracts(
    dir: &Path,
    manifest: &ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    port_contracts: &[crate::DataFlowPortContract],
) -> Result<Vec<crate::DataFlowPortSignalContract>, String> {
    if !manifest
        .file_digests
        .contains_key(DATA_FLOW_PORT_SIGNAL_CONTRACTS_PATH)
    {
        return Ok(Vec::new());
    }
    let path = dir.join(DATA_FLOW_PORT_SIGNAL_CONTRACTS_PATH);
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("Failed reading data-flow signal contracts: {error}"))?;
    let envelope: crate::data_flow_contracts::DataFlowPortSignalContractsFile =
        serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid data-flow signal contracts JSON: {error}"))?;
    if envelope.schema_version != crate::DATA_FLOW_PORT_SIGNAL_CONTRACTS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported data-flow signal contracts schema_version {}; expected {}.",
            envelope.schema_version,
            crate::DATA_FLOW_PORT_SIGNAL_CONTRACTS_SCHEMA_VERSION
        ));
    }
    crate::validate_data_flow_port_signal_contracts(app_ir, port_contracts, &envelope.contracts)?;
    Ok(envelope.contracts)
}

fn load_data_flow_port_clock_contracts(
    dir: &Path,
    manifest: &ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    port_contracts: &[crate::DataFlowPortContract],
    signal_contracts: &[crate::DataFlowPortSignalContract],
) -> Result<Vec<crate::DataFlowPortClockContract>, String> {
    if !manifest
        .file_digests
        .contains_key(DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH)
    {
        return Ok(Vec::new());
    }
    let path = dir.join(DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH);
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("Failed reading data-flow port clock contracts: {error}"))?;
    let envelope: crate::data_flow_contracts::DataFlowPortClockContractsFile =
        serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid data-flow port clock contracts JSON: {error}"))?;
    if envelope.schema_version != crate::DATA_FLOW_PORT_CLOCK_CONTRACTS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported data-flow port clock contracts schema_version {}; expected {}.",
            envelope.schema_version,
            crate::DATA_FLOW_PORT_CLOCK_CONTRACTS_SCHEMA_VERSION
        ));
    }
    crate::validate_data_flow_port_clock_contracts(
        app_ir,
        port_contracts,
        signal_contracts,
        &envelope.contracts,
    )?;
    Ok(envelope.contracts)
}

/// Load a package and return validated signal and numeric-adapter contracts.
pub fn load_application_package_with_data_flow_adapters(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        ApplicationDataFlowAdapterContracts,
    ),
    String,
> {
    let (manifest, app_ir, sidecars, signal_contracts) =
        load_application_package_with_signal_contracts(dir)?;
    let adapters = load_data_flow_numeric_adapters(
        dir,
        &manifest,
        &app_ir,
        &sidecars.data_flow_port_contracts,
    )?;
    Ok((
        manifest,
        app_ir,
        ApplicationDataFlowAdapterContracts {
            runtime_sidecars: sidecars,
            signal_contracts,
            numeric_adapters: adapters,
        },
    ))
}

/// Load and validate an optional physical unit conversion sidecar.
pub fn load_application_package_with_data_flow_unit_conversions(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        ApplicationRuntimeSidecars,
        Vec<crate::DataFlowUnitConversionSpec>,
    ),
    String,
> {
    let (manifest, app_ir, sidecars) = load_application_package_with_runtime_sidecars(dir)?;
    let conversions = load_data_flow_unit_conversions(
        dir,
        &manifest,
        &app_ir,
        &sidecars.data_flow_port_contracts,
    )?;
    Ok((manifest, app_ir, sidecars, conversions))
}

/// Load and validate the optional FloatSeries adapter sidecar alongside existing contracts.
pub fn load_application_package_with_data_flow_series_adapters(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        ApplicationDataFlowAdapterContracts,
        Vec<crate::DataFlowFloatSeriesAdapterSpec>,
    ),
    String,
> {
    let (manifest, app_ir, contracts) = load_application_package_with_data_flow_adapters(dir)?;
    let series_adapters = load_data_flow_float_series_adapters(
        dir,
        &manifest,
        &app_ir,
        &contracts.runtime_sidecars.data_flow_port_contracts,
    )?;
    Ok((manifest, app_ir, contracts, series_adapters))
}

/// Load existing data-flow adapters and return exact integer adapter contracts.
pub fn load_application_package_with_data_flow_int_adapters(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        ApplicationDataFlowAdapterContracts,
        Vec<crate::DataFlowIntAdapterSpec>,
    ),
    String,
> {
    let (manifest, app_ir, contracts) = load_application_package_with_data_flow_adapters(dir)?;
    let int_adapters = load_data_flow_int_adapters(
        dir,
        &manifest,
        &app_ir,
        &contracts.runtime_sidecars.data_flow_port_contracts,
    )?;
    Ok((manifest, app_ir, contracts, int_adapters))
}

fn load_data_flow_unit_conversions(
    dir: &Path,
    manifest: &ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    port_contracts: &[crate::DataFlowPortContract],
) -> Result<Vec<crate::DataFlowUnitConversionSpec>, String> {
    if !manifest
        .file_digests
        .contains_key(DATA_FLOW_UNIT_CONVERSIONS_PATH)
    {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(dir.join(DATA_FLOW_UNIT_CONVERSIONS_PATH))
        .map_err(|error| format!("Failed reading data-flow unit conversions: {error}"))?;
    let envelope: crate::data_flow_contracts::DataFlowUnitConversionsFile =
        serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid data-flow unit conversions JSON: {error}"))?;
    if envelope.schema_version != crate::DATA_FLOW_UNIT_CONVERSIONS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported data-flow unit conversions schema_version {}; expected {}.",
            envelope.schema_version,
            crate::DATA_FLOW_UNIT_CONVERSIONS_SCHEMA_VERSION
        ));
    }
    crate::validate_data_flow_unit_conversions(app_ir, port_contracts, &envelope.conversions)?;
    Ok(envelope.conversions)
}

fn validate_data_flow_adapter_kind_collisions(
    numeric_adapters: &[crate::DataFlowNumericAdapterSpec],
    unit_conversions: &[crate::DataFlowUnitConversionSpec],
    series_adapters: &[crate::DataFlowFloatSeriesAdapterSpec],
    int_adapters: &[crate::DataFlowIntAdapterSpec],
) -> Result<(), String> {
    let mut edge_ids = BTreeSet::new();
    for edge_id in numeric_adapters
        .iter()
        .map(|adapter| adapter.edge_id.as_str())
        .chain(
            unit_conversions
                .iter()
                .map(|adapter| adapter.edge_id.as_str()),
        )
        .chain(
            series_adapters
                .iter()
                .map(|adapter| adapter.edge_id.as_str()),
        )
        .chain(int_adapters.iter().map(|adapter| adapter.edge_id.as_str()))
    {
        if !edge_ids.insert(edge_id) {
            return Err(format!(
                "Data-flow edge '{edge_id}' cannot have multiple adapter kinds."
            ));
        }
    }
    Ok(())
}

fn load_data_flow_int_adapters(
    dir: &Path,
    manifest: &ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    port_contracts: &[crate::DataFlowPortContract],
) -> Result<Vec<crate::DataFlowIntAdapterSpec>, String> {
    if !manifest
        .file_digests
        .contains_key(DATA_FLOW_INT_ADAPTERS_PATH)
    {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(dir.join(DATA_FLOW_INT_ADAPTERS_PATH))
        .map_err(|error| format!("Failed reading integer adapters: {error}"))?;
    let envelope: crate::data_flow_contracts::DataFlowIntAdaptersFile = serde_json::from_str(&raw)
        .map_err(|error| format!("Invalid integer adapters JSON: {error}"))?;
    if envelope.schema_version != crate::DATA_FLOW_INT_ADAPTERS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported integer adapters schema_version {}; expected {}.",
            envelope.schema_version,
            crate::DATA_FLOW_INT_ADAPTERS_SCHEMA_VERSION
        ));
    }
    crate::validate_data_flow_int_adapters(app_ir, port_contracts, &envelope.adapters)?;
    Ok(envelope.adapters)
}

fn load_data_flow_float_series_adapters(
    dir: &Path,
    manifest: &ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    port_contracts: &[crate::DataFlowPortContract],
) -> Result<Vec<crate::DataFlowFloatSeriesAdapterSpec>, String> {
    if !manifest
        .file_digests
        .contains_key(DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH)
    {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(dir.join(DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH))
        .map_err(|error| format!("Failed reading FloatSeries adapters: {error}"))?;
    let envelope: crate::data_flow_contracts::DataFlowFloatSeriesAdaptersFile =
        serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid FloatSeries adapters JSON: {error}"))?;
    if envelope.schema_version != crate::DATA_FLOW_FLOAT_SERIES_ADAPTERS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported FloatSeries adapters schema_version {}; expected {}.",
            envelope.schema_version,
            crate::DATA_FLOW_FLOAT_SERIES_ADAPTERS_SCHEMA_VERSION
        ));
    }
    crate::validate_data_flow_float_series_adapters(app_ir, port_contracts, &envelope.adapters)?;
    Ok(envelope.adapters)
}

fn load_data_flow_numeric_adapters(
    dir: &Path,
    manifest: &ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    port_contracts: &[crate::DataFlowPortContract],
) -> Result<Vec<crate::DataFlowNumericAdapterSpec>, String> {
    if !manifest
        .file_digests
        .contains_key(DATA_FLOW_NUMERIC_ADAPTERS_PATH)
    {
        return Ok(Vec::new());
    }
    let path = dir.join(DATA_FLOW_NUMERIC_ADAPTERS_PATH);
    let raw = fs::read_to_string(&path)
        .map_err(|error| format!("Failed reading data-flow numeric adapters: {error}"))?;
    let envelope: crate::data_flow_contracts::DataFlowNumericAdaptersFile =
        serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid data-flow numeric adapters JSON: {error}"))?;
    if envelope.schema_version != crate::DATA_FLOW_NUMERIC_ADAPTERS_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported data-flow numeric adapters schema_version {}; expected {}.",
            envelope.schema_version,
            crate::DATA_FLOW_NUMERIC_ADAPTERS_SCHEMA_VERSION
        ));
    }
    crate::validate_data_flow_numeric_adapters(app_ir, port_contracts, &envelope.adapters)?;
    Ok(envelope.adapters)
}

/// Load, digest-verify, and structurally validate an application package directory (`P15-01`, `P17-16`).
pub fn load_and_validate_application_package_dir(
    dir: &Path,
) -> Result<(ApplicationPackageManifest, ApplicationIr), String> {
    let (manifest, app_ir, _) = load_application_package_with_numeric_mappings(dir)?;
    Ok((manifest, app_ir))
}

/// Load a sealed package and return its validated optional numeric mapping sidecar.
pub fn load_application_package_with_numeric_mappings(
    dir: &Path,
) -> Result<
    (
        ApplicationPackageManifest,
        ApplicationIr,
        Vec<crate::NumericControlMappingSpec>,
    ),
    String,
> {
    let manifest_path = dir.join("app-manifest.json");
    let manifest_raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Failed reading {}: {e}", manifest_path.display()))?;
    let manifest: ApplicationPackageManifest = serde_json::from_str(&manifest_raw)
        .map_err(|e| format!("Invalid app-manifest.json: {e}"))?;
    manifest.validate()?;

    if manifest.file_digests.is_empty() {
        return Err("ApplicationPackageManifest file_digests must not be empty.".into());
    }
    for (rel, expected_sha) in &manifest.file_digests {
        let path = dir.join(rel);
        let bytes = fs::read(&path)
            .map_err(|e| format!("Missing packaged artifact '{}': {e}", path.display()))?;
        let actual = sha256_hex(&bytes);
        if &actual != expected_sha {
            return Err(format!(
                "SHA-256 digest mismatch on '{rel}': expected {expected_sha}, got {actual}."
            ));
        }
    }

    let ir_raw = fs::read_to_string(dir.join(&manifest.application_ir_path))
        .map_err(|e| format!("Failed reading ApplicationIr: {e}"))?;
    let app_ir: ApplicationIr =
        serde_json::from_str(&ir_raw).map_err(|e| format!("Invalid ApplicationIr JSON: {e}"))?;
    app_ir.validate()?;

    if app_ir.app_id != manifest.app_id {
        return Err(format!(
            "Manifest app_id '{}' != ApplicationIr app_id '{}'.",
            manifest.app_id, app_ir.app_id
        ));
    }
    let mappings = if manifest
        .file_digests
        .contains_key(NUMERIC_CONTROL_MAPPINGS_PATH)
    {
        let path = dir.join(NUMERIC_CONTROL_MAPPINGS_PATH);
        let raw = fs::read_to_string(&path)
            .map_err(|error| format!("Failed reading numeric control mappings: {error}"))?;
        let mappings: Vec<crate::NumericControlMappingSpec> = serde_json::from_str(&raw)
            .map_err(|error| format!("Invalid numeric control mappings JSON: {error}"))?;
        app_ir.validate_numeric_control_mappings(&mappings)?;
        mappings
    } else {
        Vec::new()
    };
    let _ = project_application_ir_to_urne(&app_ir).map_err(|e| e.to_string())?;
    Ok((manifest, app_ir, mappings))
}

fn atomic_write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Atomic package output has no parent: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|error| {
        format!(
            "Failed creating package output directory {}: {error}",
            parent.display()
        )
    })?;
    let filename = path
        .file_name()
        .ok_or_else(|| format!("Atomic package output has no filename: {}", path.display()))?
        .to_string_lossy();
    let sequence = PACKAGE_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(
        ".{filename}.{}.{}.tmp",
        std::process::id(),
        sequence
    ));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| {
                format!(
                    "Failed creating atomic temp {}: {error}",
                    temporary.display()
                )
            })?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| {
                format!(
                    "Failed writing atomic temp {}: {error}",
                    temporary.display()
                )
            })?;
        crate::persistence::atomic_replace(&temporary, path).map_err(|error| {
            format!(
                "Failed publishing {} from {}: {error}",
                path.display(),
                temporary.display()
            )
        })
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Register a compiled `ApplicationIr` inside `ExtensionRegistry` as a first-class modality (`P15-05`).
pub fn register_application_extension(
    registry: &mut ExtensionRegistry,
    app_ir: &ApplicationIr,
) -> Result<String, DockError> {
    app_ir
        .validate()
        .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, app_ir.app_id.as_str()))?;
    let api = ApiVersion { major: 1, minor: 0 };
    let clean = sanitize_ext_token(&app_ir.app_id);
    let id = format!("app:{clean}");
    let caps: Vec<String> = app_ir
        .capability_plan
        .ordered_steps
        .iter()
        .map(|s| sanitize_ext_token(&s.capability_id))
        .collect();
    registry.register_modality(ModalityExtension {
        descriptor: ExtensionDescriptor {
            namespaced_id: id.clone(),
            version: api,
            api: CompatibilityRange {
                minimum: api,
                maximum: api,
            },
            on_activate: None,
            on_shutdown: None,
        },
        validate_config: Arc::new(|_| Ok(())),
        operations: vec!["compile".into(), "execute".into(), "snapshot".into()],
        capabilities: if caps.is_empty() {
            vec![format!("app_{clean}")]
        } else {
            caps
        },
        fallback: ExtensionFallbackPolicy::PreserveOpaquePayload,
        configuration_schema: serde_json::json!({ "type": "object" }),
        required_capabilities: Vec::new(),
        incompatible_capabilities: Vec::new(),
    })?;
    Ok(id)
}

fn ensure_safe_rel_path(rel: &str) -> Result<(), String> {
    if rel.trim().is_empty() || rel.contains('\\') || rel.starts_with('/') {
        return Err(format!("Unsafe or empty relative path '{rel}'."));
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(format!("Absolute path not permitted: '{rel}'."));
    }
    for comp in p.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(format!("Disallowed path component in '{rel}'."));
        }
    }
    Ok(())
}

fn sanitize_ext_token(raw: &str) -> String {
    let out: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        "compiled_app".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ApplicationDataFlowStreams, ApplicationRuntimeCore, ApplicationRuntimeSidecars,
        ApplicationStateFieldUpdate, ApplicationStateHistory, CommandExecutionDomain,
        CommandExecutionPolicySpec, CommandPresentationPlacement, CommandPresentationSpec,
        CommandShortcutModifier, CommandShortcutScope, CommandShortcutSpec, CommandSpec,
        ControlBindingSpec, DataFlowBufferPolicy, DataFlowEdgeSpec, DataFlowFloatSeriesAdapterSpec,
        DataFlowIntAdapterSpec, DataFlowNodeKind, DataFlowNodeSpec, DataFlowNumericAdapterSpec,
        DataFlowOverflowPolicy, DataFlowPortClockContract, DataFlowPortContract,
        DataFlowPortDirection, DataFlowPortSignalContract, DataFlowPushError, DataFlowPushOutcome,
        DataFlowSignalKind, DataFlowUnitConversion, DataFlowUnitConversionSpec,
        ErrorRecoveryPolicy, EventSpec, LayoutIr, LayoutNodeSpec, LayoutSlotKind,
        NumericAutomationKeyframe, NumericControlGestureSession, NumericControlMappingSpec,
        NumericMappingCurve, NumericValueMappingSpec, PermissionManifestEntry, PermissionPolicy,
        ResponsivePolicy, RuntimeError, StateFieldSpec, StateMachineSpec, StateTransitionSpec,
        StateValue, StateValueType, StreamClock, TimestampedStreamValue,
        validate_data_flow_port_contracts, validate_data_flow_port_signal_contracts,
    };
    use doofus_ucm::{
        ApplicationDomain, CapabilityResolutionPlan, SemanticApplicationSpec, SemanticUnit,
        SensitivityClass,
    };

    fn sample_runtime_ir() -> ApplicationIr {
        ApplicationIr {
            schema_version: crate::APPLICATION_IR_SCHEMA_VERSION,
            app_id: "sample-audio".into(),
            name: "Sample Audio".into(),
            version: "1.0.0".into(),
            theme_id: "doofusdock-copper-deck".into(),
            layout_ir: LayoutIr {
                schema_version: 1,
                layout_id: "sample-layout".into(),
                workspace_title: "Sample".into(),
                reference_dimensions: [800, 600],
                source_sha256: String::new(),
                evidence: vec![],
                root: LayoutNodeSpec {
                    id: "main".into(),
                    kind: LayoutSlotKind::Panel,
                    orientation: None,
                    weights: vec![],
                    title: Some("Main".into()),
                    panel_id: Some("main".into()),
                    semantic_region_id: None,
                    responsive: ResponsivePolicy::default(),
                    children: vec![],
                },
            },
            semantic_spec: SemanticApplicationSpec {
                schema_version: 1,
                app_id: "sample-audio".into(),
                inferred_domain: ApplicationDomain::Audio,
                declared_domain: None,
                subdomain: None,
                secondary_domains: vec![],
                domain_confidence: 0.92,
                purpose: "Sample runtime verification".into(),
                regions: vec![],
                components: vec![],
                actions: vec![],
                workflows: vec![],
                ambiguities: vec![],
                evidence_ledger: doofus_ucm::EvidenceLedger::default(),
            },
            capability_plan: CapabilityResolutionPlan {
                app_id: "sample-audio".into(),
                target_toolkit: "egui".into(),
                resolutions: vec![],
                ordered_steps: vec![],
                unresolved_gaps: vec![],
                restricted_requirements: vec![],
            },
            state_fields: vec![StateFieldSpec {
                id: "state.gain_db".into(),
                value_type: StateValueType::Float,
                unit: SemanticUnit::Decibel,
                default_value: StateValue::Float(0.0),
                min_value: Some(-60.0),
                max_value: Some(12.0),
                persistent: true,
                read_only: false,
            }],
            state_machines: vec![StateMachineSpec {
                id: "transport".into(),
                initial_state: "stopped".into(),
                states: vec!["stopped".into(), "playing".into(), "paused".into()],
                transitions: vec![
                    StateTransitionSpec {
                        from_state: "stopped".into(),
                        on_command: "cmd.play".into(),
                        to_state: "playing".into(),
                        guard: None,
                        emits_event: Some("ev.transport".into()),
                    },
                    StateTransitionSpec {
                        from_state: "playing".into(),
                        on_command: "cmd.pause".into(),
                        to_state: "paused".into(),
                        guard: None,
                        emits_event: Some("ev.transport".into()),
                    },
                    StateTransitionSpec {
                        from_state: "playing".into(),
                        on_command: "cmd.stop".into(),
                        to_state: "stopped".into(),
                        guard: None,
                        emits_event: Some("ev.transport".into()),
                    },
                    StateTransitionSpec {
                        from_state: "paused".into(),
                        on_command: "cmd.stop".into(),
                        to_state: "stopped".into(),
                        guard: None,
                        emits_event: Some("ev.transport".into()),
                    },
                ],
            }],
            commands: vec![
                CommandSpec {
                    id: "cmd.play".into(),
                    target_capability_id: Some("audio.playback.engine".into()),
                    parameter_type: None,
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
                CommandSpec {
                    id: "cmd.pause".into(),
                    target_capability_id: Some("audio.playback.engine".into()),
                    parameter_type: None,
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
                CommandSpec {
                    id: "cmd.stop".into(),
                    target_capability_id: Some("audio.playback.engine".into()),
                    parameter_type: None,
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
                CommandSpec {
                    id: "cmd.gain".into(),
                    target_capability_id: Some("audio.dsp.biquad_eq".into()),
                    parameter_type: Some(StateValueType::Float),
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::RollbackState,
                },
                CommandSpec {
                    id: "cmd.record".into(),
                    target_capability_id: Some("audio.input.capture".into()),
                    parameter_type: None,
                    required_permission: Some("perm.capture".into()),
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
            ],
            events: vec![EventSpec {
                id: "ev.transport".into(),
                payload_type: StateValueType::String,
                mutated_state_fields: vec![],
            }],
            data_flow_nodes: vec![
                DataFlowNodeSpec {
                    id: "src".into(),
                    kind: DataFlowNodeKind::Source,
                    capability_id: Some("audio.playback.engine".into()),
                    streaming: true,
                    max_buffer_frames: Some(1024),
                },
                DataFlowNodeSpec {
                    id: "eq".into(),
                    kind: DataFlowNodeKind::Transform,
                    capability_id: Some("audio.dsp.biquad_eq".into()),
                    streaming: true,
                    max_buffer_frames: Some(1024),
                },
            ],
            data_flow_edges: vec![DataFlowEdgeSpec {
                id: "src_to_eq".into(),
                from_node: "src".into(),
                from_port: "pcm".into(),
                to_node: "eq".into(),
                to_port: "in".into(),
                value_type: StateValueType::FloatSeries,
                unit: SemanticUnit::None,
                target_unit: None,
            }],
            bindings: vec![ControlBindingSpec {
                control_id: "gain_knob".into(),
                panel_id: "main".into(),
                component_kind: "rotary_dial".into(),
                label: "Gain".into(),
                state_field_id: Some("state.gain_db".into()),
                on_trigger_command: None,
                on_change_command: Some("cmd.gain".into()),
                two_way: true,
                loop_guard_max_depth: 4,
            }],
            permissions: vec![PermissionManifestEntry {
                permission_id: "perm.capture".into(),
                sensitivity: SensitivityClass::HardwareCapture,
                policy: PermissionPolicy::Denied,
                justification: "Microphone hardware capture requires explicit user consent.".into(),
            }],
            provenance: vec![],
            screenshot_ir: None,
        }
    }

    #[test]
    fn runtime_enforces_fsm_transitions_dataflow_permissions_and_persistence() {
        let ir = sample_runtime_ir();
        let mut rt = ApplicationRuntimeCore::from_ir(ir.clone()).unwrap();

        // Invalid FSM transition while stopped (`P16-02`).
        let invalid = rt.dispatch_command("cmd.pause", None).unwrap_err();
        assert!(matches!(invalid, RuntimeError::InvalidTransition { .. }));

        // Valid FSM sequence + data-flow propagation (`P16-02`, `P16-03`).
        let play_res = rt.dispatch_command("cmd.play", None).unwrap();
        assert_eq!(rt.fsm_state("transport"), Some("playing"));
        assert_eq!(play_res.propagated_nodes, vec!["src", "eq"]);

        // Sensitive command remains blocked until explicitly granted (`P16-08`).
        let denied = rt.dispatch_command("cmd.record", None).unwrap_err();
        assert!(matches!(denied, RuntimeError::PermissionDenied { .. }));

        // Valid ranged value updates state; out-of-range rejects and leaves value unchanged.
        rt.dispatch_command("cmd.gain", Some(StateValue::Float(6.0)))
            .unwrap();
        assert_eq!(rt.get_state("state.gain_db"), Some(&StateValue::Float(6.0)));
        assert!(matches!(
            rt.dispatch_command("cmd.gain", Some(StateValue::Float(99.0)))
                .unwrap_err(),
            RuntimeError::RangeViolation { .. }
        ));
        assert_eq!(rt.get_state("state.gain_db"), Some(&StateValue::Float(6.0)));

        // Persistence round-trip (`P16-09`).
        let snap = rt.snapshot();
        let mut rt2 = ApplicationRuntimeCore::from_ir(ir).unwrap();
        rt2.restore_snapshot(&snap).unwrap();
        assert_eq!(
            rt2.get_state("state.gain_db"),
            Some(&StateValue::Float(6.0))
        );
        assert_eq!(rt2.fsm_state("transport"), Some("playing"));

        // Safe reload rejects invalid IR while keeping state untouched (`P15-09`).
        let mut bad_ir = rt2.ir.clone();
        bad_ir.app_id.clear();
        assert!(rt2.reload_ir(bad_ir).is_err());
        assert_eq!(
            rt2.get_state("state.gain_db"),
            Some(&StateValue::Float(6.0))
        );
    }

    #[test]
    fn normalized_control_values_dispatch_through_the_existing_runtime() {
        let mut runtime = ApplicationRuntimeCore::from_ir(sample_runtime_ir()).unwrap();
        let mapping = NumericControlMappingSpec {
            control_id: "gain_knob".into(),
            mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -24.0,
                output_max: 12.0,
                curve: NumericMappingCurve::Linear,
            },
        };
        let outcome = runtime
            .apply_normalized_control_value(&mapping, 0.5, false)
            .unwrap()
            .expect("on-change command dispatched");
        assert_eq!(outcome.command_id, "cmd.gain");
        assert_eq!(outcome.updated_fields, vec!["state.gain_db"]);
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(-6.0))
        );

        runtime
            .adjust_normalized_control_value(&mapping, 0.1, Some(0.1), false)
            .unwrap();
        let adjusted = runtime
            .get_state("state.gain_db")
            .and_then(StateValue::as_numeric)
            .expect("mapped state is numeric");
        assert!((adjusted - (-5.64)).abs() < 1e-10);
    }

    #[test]
    fn normalized_control_values_use_existing_command_runtime_and_fine_adjustment() {
        let ir = sample_runtime_ir();
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        let mapping = NumericControlMappingSpec {
            control_id: "gain_knob".into(),
            mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -24.0,
                output_max: 12.0,
                curve: NumericMappingCurve::Linear,
            },
        };

        let outcome = runtime
            .apply_normalized_control_value(&mapping, 0.5, false)
            .unwrap()
            .expect("gain binding dispatches its existing change command");
        assert_eq!(outcome.command_id, "cmd.gain");
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(-6.0))
        );

        runtime
            .adjust_normalized_control_value(&mapping, 0.1, Some(0.1), false)
            .unwrap();
        let adjusted = runtime
            .get_state("state.gain_db")
            .and_then(StateValue::as_numeric)
            .expect("mapped state is numeric");
        assert!((adjusted - (-5.64)).abs() < 1e-10);
    }

    #[test]
    fn command_execution_domains_are_validated_before_dispatch() {
        let mut ir = sample_runtime_ir();
        let record = ir
            .commands
            .iter_mut()
            .find(|command| command.id == "cmd.record")
            .unwrap();
        record.async_execution = true;
        let stop = ir
            .commands
            .iter_mut()
            .find(|command| command.id == "cmd.stop")
            .unwrap();
        stop.async_execution = true;
        let policies = vec![
            CommandExecutionPolicySpec {
                command_id: "cmd.play".into(),
                domain: CommandExecutionDomain::UiThread,
            },
            CommandExecutionPolicySpec {
                command_id: "cmd.gain".into(),
                domain: CommandExecutionDomain::RealtimeCallback,
            },
            CommandExecutionPolicySpec {
                command_id: "cmd.stop".into(),
                domain: CommandExecutionDomain::AsyncWorker,
            },
            CommandExecutionPolicySpec {
                command_id: "cmd.record".into(),
                domain: CommandExecutionDomain::AgentWorkflow,
            },
        ];
        ir.validate_command_execution_policies(&policies).unwrap();
        let mut runtime = ApplicationRuntimeCore::from_ir(ir.clone()).unwrap();

        assert!(
            runtime
                .dispatch_command_in_domain(
                    "cmd.play",
                    None,
                    &policies,
                    CommandExecutionDomain::RealtimeCallback,
                )
                .unwrap_err()
                .to_string()
                .contains("assigned to UiThread")
        );
        runtime
            .dispatch_command_in_domain(
                "cmd.play",
                None,
                &policies,
                CommandExecutionDomain::UiThread,
            )
            .unwrap();
        runtime
            .dispatch_command_in_domain(
                "cmd.gain",
                Some(StateValue::Float(2.0)),
                &policies,
                CommandExecutionDomain::RealtimeCallback,
            )
            .unwrap();
        assert!(
            runtime
                .dispatch_command_in_domain(
                    "cmd.stop",
                    None,
                    &policies,
                    CommandExecutionDomain::UiThread,
                )
                .is_err()
        );
        runtime
            .dispatch_command_in_domain(
                "cmd.stop",
                None,
                &policies,
                CommandExecutionDomain::AsyncWorker,
            )
            .unwrap();
        assert!(
            runtime
                .dispatch_command_in_domain(
                    "cmd.record",
                    None,
                    &policies,
                    CommandExecutionDomain::AsyncWorker,
                )
                .unwrap_err()
                .to_string()
                .contains("assigned to AgentWorkflow")
        );
        runtime.grant_permission("perm.capture").unwrap();
        runtime
            .dispatch_command_in_domain(
                "cmd.record",
                None,
                &policies,
                CommandExecutionDomain::AgentWorkflow,
            )
            .unwrap();
        assert!(
            runtime
                .dispatch_command_in_domain(
                    "cmd.pause",
                    None,
                    &policies,
                    CommandExecutionDomain::UiThread,
                )
                .unwrap_err()
                .to_string()
                .contains("no explicit execution-domain policy")
        );

        let invalid_ui = [CommandExecutionPolicySpec {
            command_id: "cmd.stop".into(),
            domain: CommandExecutionDomain::UiThread,
        }];
        assert!(
            ir.validate_command_execution_policies(&invalid_ui)
                .unwrap_err()
                .contains("must be synchronous")
        );
        let invalid_realtime = [CommandExecutionPolicySpec {
            command_id: "cmd.record".into(),
            domain: CommandExecutionDomain::RealtimeCallback,
        }];
        assert!(
            ir.validate_command_execution_policies(&invalid_realtime)
                .unwrap_err()
                .contains("must be synchronous and non-cancellable")
        );
        assert!(ApplicationRuntimeCore::from_ir(ir)
            .unwrap()
            .dispatch_command_in_domain(
                "cmd.play",
                None,
                &[],
                CommandExecutionDomain::UiThread,
            )
            .unwrap_err()
            .to_string()
            .contains("no explicit execution-domain policy"));
    }

    #[test]
    fn application_stream_queues_enforce_types_and_explicit_backpressure() {
        let mut ir = sample_runtime_ir();
        for (id, from_port, to_port) in [
            ("drop_oldest", "pcm_alt", "input_alt"),
            ("keep_latest", "pcm_latest", "input_latest"),
        ] {
            let mut edge = ir.data_flow_edges[0].clone();
            edge.id = id.into();
            edge.from_port = from_port.into();
            edge.to_port = to_port.into();
            ir.data_flow_edges.push(edge);
        }
        let policies = vec![
            DataFlowBufferPolicy {
                edge_id: "src_to_eq".into(),
                capacity: 2,
                overflow: DataFlowOverflowPolicy::RejectNewest,
            },
            DataFlowBufferPolicy {
                edge_id: "drop_oldest".into(),
                capacity: 2,
                overflow: DataFlowOverflowPolicy::DropOldest,
            },
            DataFlowBufferPolicy {
                edge_id: "keep_latest".into(),
                capacity: 2,
                overflow: DataFlowOverflowPolicy::KeepLatest,
            },
        ];
        let mut streams = ApplicationDataFlowStreams::from_ir(&ir, &policies).unwrap();
        let item = |index| TimestampedStreamValue {
            clock: StreamClock::Frames {
                index,
                rate_hz: 60.0,
            },
            value: StateValue::FloatSeries(vec![index as f32]),
        };

        for index in 0..2 {
            assert_eq!(
                streams.push("src_to_eq", item(index)).unwrap(),
                DataFlowPushOutcome::Enqueued
            );
        }
        assert!(matches!(
            streams.push("src_to_eq", item(2)),
            Err(DataFlowPushError::Full { edge_id, item: returned })
                if edge_id == "src_to_eq" && returned.clock == item(2).clock
        ));
        assert!(matches!(
            streams.push("src_to_eq", TimestampedStreamValue {
                clock: StreamClock::Frames { index: 3, rate_hz: 60.0 },
                value: StateValue::Float(1.0),
            }),
            Err(DataFlowPushError::TypeMismatch { edge_id, .. }) if edge_id == "src_to_eq"
        ));
        assert!(matches!(
            streams.push("src_to_eq", TimestampedStreamValue {
                clock: StreamClock::Frames { index: 3, rate_hz: 0.0 },
                value: StateValue::FloatSeries(vec![3.0]),
            }),
            Err(DataFlowPushError::InvalidClock { edge_id, .. }) if edge_id == "src_to_eq"
        ));

        for index in 0..3 {
            streams.push("drop_oldest", item(index)).unwrap();
            let result = streams.push("keep_latest", item(index)).unwrap();
            if index == 2 {
                assert_eq!(
                    result,
                    DataFlowPushOutcome::ReplacedPending { discarded: 2 }
                );
            }
        }
        assert_eq!(
            streams.pop("drop_oldest").unwrap().unwrap().clock,
            item(1).clock
        );
        assert_eq!(
            streams.pop("keep_latest").unwrap().unwrap().clock,
            item(2).clock
        );
        assert!(matches!(
            streams.pop("unknown"),
            Err(DataFlowPushError::UnknownEdge(edge_id)) if edge_id == "unknown"
        ));
        assert_eq!(streams.snapshot().len(), 3);

        let mut duplicate_edge_ir = ir.clone();
        duplicate_edge_ir
            .data_flow_edges
            .push(ir.data_flow_edges[0].clone());
        assert!(
            ApplicationDataFlowStreams::from_ir(&duplicate_edge_ir, &policies)
                .unwrap_err()
                .contains("unique, non-empty IDs")
        );

        assert!(
            ApplicationDataFlowStreams::from_ir(
                &ir,
                &[DataFlowBufferPolicy {
                    edge_id: "src_to_eq".into(),
                    capacity: 0,
                    overflow: DataFlowOverflowPolicy::RejectNewest,
                }]
            )
            .unwrap_err()
            .contains("capacity")
        );
        assert!(
            ApplicationDataFlowStreams::from_ir(&ir, &[policies[0].clone(), policies[0].clone(),])
                .unwrap_err()
                .contains("duplicate")
        );
        assert!(
            ApplicationDataFlowStreams::from_ir(
                &ir,
                &[DataFlowBufferPolicy {
                    edge_id: "missing".into(),
                    capacity: 1,
                    overflow: DataFlowOverflowPolicy::RejectNewest,
                }]
            )
            .unwrap_err()
            .contains("unknown edge")
        );
    }

    #[test]
    fn command_presentation_sidecar_is_optional_digest_sealed_and_command_bound() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "doofusdock_command_presentations_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "command-presentation-test",
        );
        write_application_package_dir(&dir, &mut manifest, &ir, &urne, None).unwrap();
        let (_, _, legacy_presentations) =
            load_application_package_with_command_presentations(&dir).unwrap();
        assert!(legacy_presentations.is_empty());

        let presentations = vec![CommandPresentationSpec {
            command_id: "cmd.play".into(),
            label: "Play".into(),
            group: Some("Transport".into()),
            order: 10,
            placements: std::collections::BTreeSet::from([
                CommandPresentationPlacement::Menu,
                CommandPresentationPlacement::Toolbar,
                CommandPresentationPlacement::Palette,
            ]),
            shortcuts: vec![CommandShortcutSpec {
                key: "P".into(),
                modifiers: vec![CommandShortcutModifier::Ctrl],
                scope: CommandShortcutScope::Application,
            }],
        }];
        write_application_command_presentations_sidecar(&dir, &mut manifest, &ir, &presentations)
            .unwrap();
        let (_, loaded_ir, loaded_presentations) =
            load_application_package_with_command_presentations(&dir).unwrap();
        assert_eq!(loaded_ir, ir);
        assert_eq!(loaded_presentations, presentations);
        assert!(
            manifest
                .file_digests
                .contains_key(COMMAND_PRESENTATIONS_PATH)
        );

        let mut invalid = presentations.clone();
        invalid[0].command_id = "cmd.unknown".into();
        let previous_manifest = manifest.clone();
        assert!(
            write_application_command_presentations_sidecar(&dir, &mut manifest, &ir, &invalid,)
                .is_err()
        );
        assert_eq!(manifest, previous_manifest);

        fs::write(
            dir.join(COMMAND_PRESENTATIONS_PATH),
            br#"{"schema_version":1,"commands":[]}"#,
        )
        .unwrap();
        assert!(
            load_application_package_with_command_presentations(&dir)
                .unwrap_err()
                .contains("SHA-256 digest mismatch")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_compat_presentation_loader_does_not_widen_existing_runtime_sidecar_validation() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "doofusdock_command_presentations_host_compat_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "command-presentation-host-compat-test",
        );
        write_application_package_dir(&dir, &mut manifest, &ir, &urne, None).unwrap();

        let invalid_runtime_policy = [CommandExecutionPolicySpec {
            command_id: "cmd.unknown".into(),
            domain: CommandExecutionDomain::UiThread,
        }];
        let runtime_policy_bytes = serde_json::to_vec_pretty(&invalid_runtime_policy).unwrap();
        atomic_write_file(
            &dir.join(COMMAND_EXECUTION_POLICIES_PATH),
            &runtime_policy_bytes,
        )
        .unwrap();
        manifest.file_digests.insert(
            COMMAND_EXECUTION_POLICIES_PATH.into(),
            sha256_hex(&runtime_policy_bytes),
        );
        atomic_write_file(
            &dir.join("app-manifest.json"),
            &serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();

        assert!(
            load_application_package_with_command_presentations(&dir)
                .unwrap_err()
                .contains("unknown command")
        );
        assert!(
            load_application_package_with_command_presentations_for_host_compat(&dir)
                .unwrap()
                .2
                .is_empty()
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn runtime_sidecars_are_sealed_optional_and_roundtrip_together() {
        let mut ir = sample_runtime_ir();
        ir.commands
            .iter_mut()
            .find(|command| command.id == "cmd.record")
            .unwrap()
            .async_execution = true;
        ir.data_flow_edges.push(DataFlowEdgeSpec {
            id: "gain-remap".into(),
            from_node: "src".into(),
            from_port: "gain".into(),
            to_node: "eq".into(),
            to_port: "gain".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Decibel,
            target_unit: None,
        });
        ir.data_flow_edges.push(DataFlowEdgeSpec {
            id: "duration-convert".into(),
            from_node: "src".into(),
            from_port: "duration".into(),
            to_node: "eq".into(),
            to_port: "duration".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Seconds,
            target_unit: Some(SemanticUnit::Milliseconds),
        });
        ir.data_flow_edges.push(DataFlowEdgeSpec {
            id: "series-duration-convert".into(),
            from_node: "src".into(),
            from_port: "durations".into(),
            to_node: "eq".into(),
            to_port: "durations".into(),
            value_type: StateValueType::FloatSeries,
            unit: SemanticUnit::Seconds,
            target_unit: Some(SemanticUnit::Milliseconds),
        });
        ir.data_flow_edges.push(DataFlowEdgeSpec {
            id: "count-adapt".into(),
            from_node: "src".into(),
            from_port: "count".into(),
            to_node: "eq".into(),
            to_port: "count".into(),
            value_type: StateValueType::Int,
            unit: SemanticUnit::None,
            target_unit: None,
        });
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "doofusdock_runtime_sidecar_pkg_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "runtime-sidecar-test",
        );
        let sidecars = ApplicationRuntimeSidecars {
            numeric_control_mappings: vec![NumericControlMappingSpec {
                control_id: "gain_knob".into(),
                mapping: NumericValueMappingSpec {
                    unit: SemanticUnit::Decibel,
                    output_min: -24.0,
                    output_max: 12.0,
                    curve: NumericMappingCurve::Linear,
                },
            }],
            data_flow_buffer_policies: vec![DataFlowBufferPolicy {
                edge_id: "src_to_eq".into(),
                capacity: 64,
                overflow: DataFlowOverflowPolicy::KeepLatest,
            }],
            data_flow_port_contracts: vec![
                DataFlowPortContract {
                    node_id: "src".into(),
                    port_id: "pcm".into(),
                    direction: DataFlowPortDirection::Output,
                    value_type: StateValueType::FloatSeries,
                    unit: SemanticUnit::None,
                },
                DataFlowPortContract {
                    node_id: "eq".into(),
                    port_id: "in".into(),
                    direction: DataFlowPortDirection::Input,
                    value_type: StateValueType::FloatSeries,
                    unit: SemanticUnit::None,
                },
                DataFlowPortContract {
                    node_id: "src".into(),
                    port_id: "gain".into(),
                    direction: DataFlowPortDirection::Output,
                    value_type: StateValueType::Float,
                    unit: SemanticUnit::Decibel,
                },
                DataFlowPortContract {
                    node_id: "eq".into(),
                    port_id: "gain".into(),
                    direction: DataFlowPortDirection::Input,
                    value_type: StateValueType::Float,
                    unit: SemanticUnit::Decibel,
                },
                DataFlowPortContract {
                    node_id: "src".into(),
                    port_id: "duration".into(),
                    direction: DataFlowPortDirection::Output,
                    value_type: StateValueType::Float,
                    unit: SemanticUnit::Seconds,
                },
                DataFlowPortContract {
                    node_id: "eq".into(),
                    port_id: "duration".into(),
                    direction: DataFlowPortDirection::Input,
                    value_type: StateValueType::Float,
                    unit: SemanticUnit::Milliseconds,
                },
                DataFlowPortContract {
                    node_id: "src".into(),
                    port_id: "durations".into(),
                    direction: DataFlowPortDirection::Output,
                    value_type: StateValueType::FloatSeries,
                    unit: SemanticUnit::Seconds,
                },
                DataFlowPortContract {
                    node_id: "eq".into(),
                    port_id: "durations".into(),
                    direction: DataFlowPortDirection::Input,
                    value_type: StateValueType::FloatSeries,
                    unit: SemanticUnit::Milliseconds,
                },
                DataFlowPortContract {
                    node_id: "src".into(),
                    port_id: "count".into(),
                    direction: DataFlowPortDirection::Output,
                    value_type: StateValueType::Int,
                    unit: SemanticUnit::None,
                },
                DataFlowPortContract {
                    node_id: "eq".into(),
                    port_id: "count".into(),
                    direction: DataFlowPortDirection::Input,
                    value_type: StateValueType::Int,
                    unit: SemanticUnit::None,
                },
            ],
            command_execution_policies: vec![
                CommandExecutionPolicySpec {
                    command_id: "cmd.play".into(),
                    domain: CommandExecutionDomain::UiThread,
                },
                CommandExecutionPolicySpec {
                    command_id: "cmd.record".into(),
                    domain: CommandExecutionDomain::AgentWorkflow,
                },
            ],
        };
        let signal_contracts = vec![
            DataFlowPortSignalContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                signal_kind: DataFlowSignalKind::Sampled,
            },
            DataFlowPortSignalContract {
                node_id: "eq".into(),
                port_id: "in".into(),
                direction: DataFlowPortDirection::Input,
                signal_kind: DataFlowSignalKind::Sampled,
            },
        ];
        let clock_contracts = vec![
            DataFlowPortClockContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                clock_domain: crate::StreamClockDomain::Frames { rate_hz: 60.0 },
            },
            DataFlowPortClockContract {
                node_id: "eq".into(),
                port_id: "in".into(),
                direction: DataFlowPortDirection::Input,
                clock_domain: crate::StreamClockDomain::Frames { rate_hz: 60.0 },
            },
        ];
        let numeric_adapters = vec![DataFlowNumericAdapterSpec {
            edge_id: "gain-remap".into(),
            source_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -60.0,
                output_max: 0.0,
                curve: NumericMappingCurve::Linear,
            },
            target_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: 0.0,
                output_max: 1.0,
                curve: NumericMappingCurve::Linear,
            },
        }];
        let unit_conversions = vec![
            DataFlowUnitConversionSpec {
                edge_id: "duration-convert".into(),
                conversion: DataFlowUnitConversion::SecondsToMilliseconds,
            },
            DataFlowUnitConversionSpec {
                edge_id: "series-duration-convert".into(),
                conversion: DataFlowUnitConversion::SecondsToMilliseconds,
            },
        ];
        let series_adapters = vec![DataFlowFloatSeriesAdapterSpec {
            edge_id: "src_to_eq".into(),
            source_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::None,
                output_min: 0.0,
                output_max: 1.0,
                curve: NumericMappingCurve::Linear,
            },
            target_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::None,
                output_min: -1.0,
                output_max: 1.0,
                curve: NumericMappingCurve::Linear,
            },
        }];
        let int_adapters = vec![DataFlowIntAdapterSpec {
            edge_id: "count-adapt".into(),
            scale: -2,
            offset: 7,
        }];
        let all_adapter_options = DataFlowAllAdaptersPackageOptions {
            runtime_sidecars: &sidecars,
            signal_contracts: &signal_contracts,
            numeric_adapters: &numeric_adapters,
            unit_conversions: &unit_conversions,
            series_adapters: &series_adapters,
            int_adapters: &int_adapters,
        };
        write_application_package_dir_with_data_flow_all_adapters(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &all_adapter_options,
        )
        .unwrap();
        let legacy_loaded = load_application_package_with_stream_clock_contracts(&dir).unwrap();
        assert_eq!(legacy_loaded.signal_contracts, signal_contracts);
        assert!(legacy_loaded.clock_contracts.is_empty());
        write_application_package_dir_with_data_flow_adapters_and_clocks(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &all_adapter_options,
            &clock_contracts,
        )
        .unwrap();
        assert!(
            manifest
                .file_digests
                .contains_key(NUMERIC_CONTROL_MAPPINGS_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(DATA_FLOW_BUFFER_POLICIES_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(DATA_FLOW_PORT_CONTRACTS_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(DATA_FLOW_PORT_SIGNAL_CONTRACTS_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(DATA_FLOW_NUMERIC_ADAPTERS_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(DATA_FLOW_UNIT_CONVERSIONS_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(DATA_FLOW_INT_ADAPTERS_PATH)
        );
        assert!(
            manifest
                .file_digests
                .contains_key(COMMAND_EXECUTION_POLICIES_PATH)
        );

        let (loaded_manifest, loaded_ir, loaded_contracts) =
            load_application_package_with_data_flow_adapters(&dir).unwrap();
        assert_eq!(loaded_manifest.app_id, ir.app_id);
        assert_eq!(loaded_ir.app_id, ir.app_id);
        assert_eq!(loaded_contracts.runtime_sidecars, sidecars);
        assert_eq!(loaded_contracts.signal_contracts, signal_contracts);
        assert_eq!(loaded_contracts.numeric_adapters, numeric_adapters);
        let loaded_stream_contracts =
            load_application_package_with_stream_clock_contracts(&dir).unwrap();
        assert_eq!(loaded_stream_contracts.signal_contracts, signal_contracts);
        assert_eq!(loaded_stream_contracts.clock_contracts, clock_contracts);
        let (_, _, _, loaded_unit_conversions) =
            load_application_package_with_data_flow_unit_conversions(&dir).unwrap();
        assert_eq!(loaded_unit_conversions, unit_conversions);
        let (_, _, _, loaded_series_adapters) =
            load_application_package_with_data_flow_series_adapters(&dir).unwrap();
        assert_eq!(loaded_series_adapters, series_adapters);
        let (_, _, _, loaded_int_adapters) =
            load_application_package_with_data_flow_int_adapters(&dir).unwrap();
        assert_eq!(loaded_int_adapters, int_adapters);

        let clock_path = dir.join(DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH);
        let valid_clock_bytes = fs::read(&clock_path).unwrap();
        let mut tampered_clock_bytes = valid_clock_bytes.clone();
        tampered_clock_bytes.push(b' ');
        fs::write(&clock_path, &tampered_clock_bytes).unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("digest")
        );
        fs::write(&clock_path, &valid_clock_bytes).unwrap();

        let mut mismatched_clock_json: serde_json::Value =
            serde_json::from_slice(&fs::read(&clock_path).unwrap()).unwrap();
        mismatched_clock_json["contracts"][1]["clock_domain"]["rate_hz"] = serde_json::json!(30.0);
        let mismatched_clock_bytes = serde_json::to_vec_pretty(&mismatched_clock_json).unwrap();
        fs::write(&clock_path, &mismatched_clock_bytes).unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH.into(),
            sha256_hex(&mismatched_clock_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("requires both endpoint clocks")
        );

        let mut future_clock_json: serde_json::Value =
            serde_json::from_slice(&fs::read(&clock_path).unwrap()).unwrap();
        future_clock_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_PORT_CLOCK_CONTRACTS_SCHEMA_VERSION + 1);
        let future_clock_bytes = serde_json::to_vec_pretty(&future_clock_json).unwrap();
        fs::write(&clock_path, &future_clock_bytes).unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH.into(),
            sha256_hex(&future_clock_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("Unsupported data-flow port clock contracts schema_version")
        );
        fs::write(&clock_path, &valid_clock_bytes).unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_PORT_CLOCK_CONTRACTS_PATH.into(),
            sha256_hex(&valid_clock_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();

        let unit_conversion_path = dir.join(DATA_FLOW_UNIT_CONVERSIONS_PATH);
        let mut future_unit_json: serde_json::Value =
            serde_json::from_slice(&fs::read(&unit_conversion_path).unwrap()).unwrap();
        future_unit_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_UNIT_CONVERSIONS_SCHEMA_VERSION + 1);
        let future_unit_bytes = serde_json::to_vec_pretty(&future_unit_json).unwrap();
        fs::write(&unit_conversion_path, &future_unit_bytes).unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_UNIT_CONVERSIONS_PATH.into(),
            sha256_hex(&future_unit_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("Unsupported data-flow unit conversions schema_version")
        );
        future_unit_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_UNIT_CONVERSIONS_SCHEMA_VERSION);
        let valid_unit_bytes = serde_json::to_vec_pretty(&future_unit_json).unwrap();
        fs::write(&unit_conversion_path, &valid_unit_bytes).unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_UNIT_CONVERSIONS_PATH.into(),
            sha256_hex(&valid_unit_bytes),
        );
        let mut future_series_json: serde_json::Value = serde_json::from_slice(
            &fs::read(dir.join(DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH)).unwrap(),
        )
        .unwrap();
        future_series_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_FLOAT_SERIES_ADAPTERS_SCHEMA_VERSION + 1);
        let future_series_bytes = serde_json::to_vec_pretty(&future_series_json).unwrap();
        fs::write(
            dir.join(DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH),
            &future_series_bytes,
        )
        .unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH.into(),
            sha256_hex(&future_series_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("Unsupported FloatSeries adapters schema_version")
        );
        future_series_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_FLOAT_SERIES_ADAPTERS_SCHEMA_VERSION);
        let valid_series_bytes = serde_json::to_vec_pretty(&future_series_json).unwrap();
        fs::write(
            dir.join(DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH),
            &valid_series_bytes,
        )
        .unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_FLOAT_SERIES_ADAPTERS_PATH.into(),
            sha256_hex(&valid_series_bytes),
        );
        let mut future_int_json: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join(DATA_FLOW_INT_ADAPTERS_PATH)).unwrap())
                .unwrap();
        future_int_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_INT_ADAPTERS_SCHEMA_VERSION + 1);
        let future_int_bytes = serde_json::to_vec_pretty(&future_int_json).unwrap();
        fs::write(dir.join(DATA_FLOW_INT_ADAPTERS_PATH), &future_int_bytes).unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_INT_ADAPTERS_PATH.into(),
            sha256_hex(&future_int_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("Unsupported integer adapters schema_version")
        );

        fs::write(dir.join(DATA_FLOW_BUFFER_POLICIES_PATH), b"[]").unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("SHA-256 digest mismatch")
        );
        let _ = fs::remove_dir_all(&dir);

        let legacy_dir = std::env::temp_dir().join(format!(
            "doofusdock_legacy_sidecar_pkg_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&legacy_dir);
        let mut legacy_manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "legacy-sidecar-test",
        );
        write_application_package_dir(&legacy_dir, &mut legacy_manifest, &ir, &urne, None).unwrap();
        let (_, _, empty_sidecars) =
            load_application_package_with_runtime_sidecars(&legacy_dir).unwrap();
        assert_eq!(empty_sidecars, ApplicationRuntimeSidecars::default());
        let _ = fs::remove_dir_all(&legacy_dir);
    }

    #[test]
    fn numeric_automation_package_sidecar_roundtrips_and_fails_closed() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "doofusdock_numeric_automation_pkg_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "automation-sidecar-test",
        );
        let sidecars = ApplicationRuntimeSidecars {
            numeric_control_mappings: vec![NumericControlMappingSpec {
                control_id: "gain_knob".into(),
                mapping: NumericValueMappingSpec {
                    unit: SemanticUnit::Decibel,
                    output_min: -24.0,
                    output_max: 12.0,
                    curve: NumericMappingCurve::Linear,
                },
            }],
            ..ApplicationRuntimeSidecars::default()
        };
        let lanes = vec![
            crate::NumericAutomationLane::new(
                "gain_knob",
                vec![
                    NumericAutomationKeyframe {
                        clock: StreamClock::Beats {
                            beat: 0.0,
                            beats_per_minute: 120.0,
                        },
                        normalized_value: 0.25,
                        interpolation_to_next: crate::AutomationInterpolation::cubic_bezier(
                            0.25, 0.1, 0.25, 1.0,
                        )
                        .unwrap(),
                    },
                    NumericAutomationKeyframe {
                        clock: StreamClock::Beats {
                            beat: 4.0,
                            beats_per_minute: 120.0,
                        },
                        normalized_value: 0.75,
                        interpolation_to_next: crate::AutomationInterpolation::cubic_hermite(
                            0.0, 0.0,
                        )
                        .unwrap(),
                    },
                    NumericAutomationKeyframe {
                        clock: StreamClock::Beats {
                            beat: 8.0,
                            beats_per_minute: 120.0,
                        },
                        normalized_value: 0.5,
                        interpolation_to_next: crate::AutomationInterpolation::SmoothStep,
                    },
                ],
            )
            .unwrap(),
        ];

        write_application_package_dir_with_automation_lanes(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &sidecars,
            &lanes,
        )
        .unwrap();
        assert!(
            manifest
                .file_digests
                .contains_key(NUMERIC_AUTOMATION_LANES_PATH)
        );
        let (loaded_manifest, loaded_ir, loaded_sidecars, loaded_lanes) =
            load_application_package_with_automation_lanes(&dir).unwrap();
        assert_eq!(loaded_manifest.app_id, ir.app_id);
        assert_eq!(loaded_ir.app_id, ir.app_id);
        assert_eq!(loaded_sidecars, sidecars);
        assert_eq!(loaded_lanes, lanes);

        let edited_lanes = vec![
            crate::NumericAutomationLane::new(
                "gain_knob",
                vec![NumericAutomationKeyframe {
                    clock: StreamClock::Beats {
                        beat: 2.0,
                        beats_per_minute: 120.0,
                    },
                    normalized_value: 0.4,
                    interpolation_to_next: crate::AutomationInterpolation::cubic_hermite(
                        0.25, -0.25,
                    )
                    .unwrap(),
                }],
            )
            .unwrap(),
        ];
        let edited_manifest =
            save_application_package_automation_lanes(&dir, &edited_lanes).unwrap();
        assert!(
            !edited_manifest
                .file_digests
                .contains_key(NUMERIC_AUTOMATION_LANES_PATH)
        );
        assert_eq!(numeric_automation_lane_paths(&edited_manifest).len(), 1);
        let (saved_manifest, _, saved_sidecars, saved_lanes) =
            load_application_package_with_automation_lanes(&dir).unwrap();
        assert_eq!(saved_manifest, edited_manifest);
        assert_eq!(saved_sidecars, sidecars);
        assert_eq!(saved_lanes, edited_lanes);
        let cleared_manifest = save_application_package_automation_lanes(&dir, &[]).unwrap();
        assert!(numeric_automation_lane_paths(&cleared_manifest).is_empty());
        assert!(
            load_application_package_with_automation_lanes(&dir)
                .unwrap()
                .3
                .is_empty()
        );

        let sidecar_path = dir.join(NUMERIC_AUTOMATION_LANES_PATH);
        let mut envelope: serde_json::Value =
            serde_json::from_slice(&fs::read(&sidecar_path).unwrap()).unwrap();
        envelope["schema_version"] = serde_json::json!(NUMERIC_AUTOMATION_LANES_SCHEMA_VERSION + 1);
        let future_bytes = serde_json::to_vec_pretty(&envelope).unwrap();
        fs::write(&sidecar_path, &future_bytes).unwrap();
        manifest.file_digests.insert(
            NUMERIC_AUTOMATION_LANES_PATH.into(),
            sha256_hex(&future_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        assert!(
            load_application_package_with_automation_lanes(&dir)
                .unwrap_err()
                .contains("Unsupported numeric automation lanes schema_version")
        );

        let _ = fs::remove_dir_all(&dir);

        let legacy_dir = std::env::temp_dir().join(format!(
            "doofusdock_legacy_numeric_automation_pkg_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&legacy_dir);
        let mut legacy_manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "legacy-automation-test",
        );
        write_application_package_dir(&legacy_dir, &mut legacy_manifest, &ir, &urne, None).unwrap();
        let (_, _, _, legacy_lanes) =
            load_application_package_with_automation_lanes(&legacy_dir).unwrap();
        assert!(legacy_lanes.is_empty());
        let _ = fs::remove_dir_all(&legacy_dir);
    }

    #[test]
    fn numeric_automation_sidecar_requires_matching_mapping_and_digest() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "doofusdock_numeric_automation_invalid_pkg_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "automation-sidecar-invalid-test",
        );
        let lane = crate::NumericAutomationLane::new(
            "unknown_control",
            vec![NumericAutomationKeyframe {
                clock: StreamClock::Frames {
                    index: 0,
                    rate_hz: 60.0,
                },
                normalized_value: 0.5,
                interpolation_to_next: crate::AutomationInterpolation::Linear,
            }],
        )
        .unwrap();
        assert!(
            write_application_package_dir_with_automation_lanes(
                &dir,
                &mut manifest,
                &ir,
                &urne,
                None,
                &ApplicationRuntimeSidecars::default(),
                &[lane],
            )
            .unwrap_err()
            .contains("has no numeric control mapping")
        );
        assert!(!dir.exists());

        let sidecars = ApplicationRuntimeSidecars {
            numeric_control_mappings: vec![NumericControlMappingSpec {
                control_id: "gain_knob".into(),
                mapping: NumericValueMappingSpec {
                    unit: SemanticUnit::Decibel,
                    output_min: -24.0,
                    output_max: 12.0,
                    curve: NumericMappingCurve::Linear,
                },
            }],
            ..ApplicationRuntimeSidecars::default()
        };
        let valid_lane = crate::NumericAutomationLane::new(
            "gain_knob",
            vec![NumericAutomationKeyframe {
                clock: StreamClock::Frames {
                    index: 0,
                    rate_hz: 60.0,
                },
                normalized_value: 0.5,
                interpolation_to_next: crate::AutomationInterpolation::Linear,
            }],
        )
        .unwrap();
        write_application_package_dir_with_automation_lanes(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &sidecars,
            &[valid_lane],
        )
        .unwrap();
        fs::write(dir.join(NUMERIC_AUTOMATION_LANES_PATH), b"{}").unwrap();
        assert!(
            load_application_package_with_automation_lanes(&dir)
                .unwrap_err()
                .contains("SHA-256 digest mismatch")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn numeric_control_authorizations_roundtrip_validate_and_clear() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "doofusdock_numeric_authorization_pkg_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "numeric-authorization-test",
        );
        write_application_package_dir_with_runtime_sidecars(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &ApplicationRuntimeSidecars::default(),
        )
        .unwrap();

        let authorizations = vec![crate::NumericControlAuthorizationSpec {
            control_id: "gain_knob".into(),
            required_permission: "perm.capture".into(),
        }];
        let saved_manifest =
            save_application_package_numeric_control_authorizations(&dir, &authorizations).unwrap();
        assert_eq!(
            numeric_control_authorization_paths(&saved_manifest).len(),
            1
        );
        assert_eq!(
            load_application_package_numeric_control_authorizations(&dir).unwrap(),
            authorizations
        );

        let before_invalid_save = fs::read(dir.join("app-manifest.json")).unwrap();
        let invalid = [crate::NumericControlAuthorizationSpec {
            control_id: "missing_control".into(),
            required_permission: "perm.capture".into(),
        }];
        assert!(
            save_application_package_numeric_control_authorizations(&dir, &invalid)
                .unwrap_err()
                .contains("unknown control")
        );
        assert_eq!(
            fs::read(dir.join("app-manifest.json")).unwrap(),
            before_invalid_save
        );

        let cleared = save_application_package_numeric_control_authorizations(&dir, &[]).unwrap();
        assert!(numeric_control_authorization_paths(&cleared).is_empty());
        assert!(
            load_application_package_numeric_control_authorizations(&dir)
                .unwrap()
                .is_empty()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn numeric_modulation_overlays_persist_and_apply_under_permission() {
        let mut ir = sample_runtime_ir();
        ir.bindings
            .iter_mut()
            .find(|binding| binding.control_id == "gain_knob")
            .unwrap()
            .on_change_command = None;
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let mapping = NumericControlMappingSpec {
            control_id: "gain_knob".into(),
            mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -24.0,
                output_max: 12.0,
                curve: NumericMappingCurve::Linear,
            },
        };
        let lanes = vec![
            crate::NumericAutomationLane::new(
                "gain_knob",
                vec![NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: 0,
                        rate_hz: 60.0,
                    },
                    normalized_value: 0.5,
                    interpolation_to_next: crate::AutomationInterpolation::Linear,
                }],
            )
            .unwrap(),
        ];
        let overlays = vec![crate::NumericModulationOverlay {
            source_id: "lfo.primary".into(),
            control_id: "gain_knob".into(),
            source: crate::NumericModulationSource::Oscillator {
                waveform: crate::NumericModulationWaveform::Sine,
                frequency_hz: 1.0,
                phase_cycles: 0.25,
            },
            depth: 0.25,
        }];
        let dir = std::env::temp_dir().join(format!(
            "doofusdock_numeric_modulation_pkg_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "numeric-modulation-test",
        );
        let sidecars = ApplicationRuntimeSidecars {
            numeric_control_mappings: vec![mapping.clone()],
            ..ApplicationRuntimeSidecars::default()
        };
        write_application_package_dir_with_automation_lanes(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &sidecars,
            &lanes,
        )
        .unwrap();
        save_application_package_numeric_modulation_overlays(&dir, &overlays).unwrap();
        assert_eq!(
            load_application_package_numeric_modulation_overlays(&dir).unwrap(),
            overlays
        );
        let mut multiple_overlays = overlays.clone();
        multiple_overlays.push(crate::NumericModulationOverlay {
            source_id: "lfo.secondary".into(),
            control_id: "gain_knob".into(),
            source: crate::NumericModulationSource::Oscillator {
                waveform: crate::NumericModulationWaveform::Triangle,
                frequency_hz: 2.0,
                phase_cycles: 0.75,
            },
            depth: 0.1,
        });
        let clock = StreamClock::Frames {
            index: 0,
            rate_hz: 60.0,
        };
        let forward = crate::evaluate_automation_with_modulation_state_updates(
            &ir,
            &sidecars.numeric_control_mappings,
            &lanes,
            &multiple_overlays,
            clock,
        )
        .unwrap();
        multiple_overlays.reverse();
        let reversed = crate::evaluate_automation_with_modulation_state_updates(
            &ir,
            &sidecars.numeric_control_mappings,
            &lanes,
            &multiple_overlays,
            clock,
        )
        .unwrap();
        assert_eq!(forward, reversed);

        let sampled_overlay = crate::NumericModulationOverlay {
            source_id: "external.analysis".into(),
            control_id: "gain_knob".into(),
            source: crate::NumericModulationSource::Sampled {
                points: vec![
                    crate::NumericModulationPoint {
                        clock: StreamClock::Frames {
                            index: 0,
                            rate_hz: 60.0,
                        },
                        value: -1.0,
                    },
                    crate::NumericModulationPoint {
                        clock: StreamClock::Frames {
                            index: 60,
                            rate_hz: 60.0,
                        },
                        value: 1.0,
                    },
                ],
            },
            depth: 0.5,
        };
        let middle_clock = StreamClock::Frames {
            index: 30,
            rate_hz: 60.0,
        };
        assert_eq!(sampled_overlay.evaluate_offset(middle_clock).unwrap(), 0.0);
        assert!(
            sampled_overlay
                .evaluate_offset(StreamClock::Frames {
                    index: 30,
                    rate_hz: 30.0,
                })
                .unwrap_err()
                .contains("does not match")
        );
        save_application_package_numeric_modulation_overlays(
            &dir,
            std::slice::from_ref(&sampled_overlay),
        )
        .unwrap();
        let loaded_sampled_overlays =
            load_application_package_numeric_modulation_overlays(&dir).unwrap();
        assert_eq!(
            loaded_sampled_overlays.as_slice(),
            std::slice::from_ref(&sampled_overlay)
        );

        let authorization = crate::NumericControlAuthorizationSpec {
            control_id: "gain_knob".into(),
            required_permission: "perm.capture".into(),
        };
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        runtime.grant_permission("perm.capture").unwrap();
        let changed = runtime
            .apply_authorized_numeric_modulation(
                &[mapping],
                std::slice::from_ref(&authorization),
                &lanes,
                &overlays,
                clock,
                false,
            )
            .unwrap();
        assert_eq!(changed, ["state.gain_db"]);
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(3.0))
        );

        runtime
            .apply_authorized_numeric_modulation(
                std::slice::from_ref(&sidecars.numeric_control_mappings[0]),
                std::slice::from_ref(&authorization),
                &lanes,
                std::slice::from_ref(&sampled_overlay),
                middle_clock,
                false,
            )
            .unwrap();
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(-6.0))
        );

        save_application_package_numeric_modulation_overlays(&dir, &[]).unwrap();
        assert!(
            load_application_package_numeric_modulation_overlays(&dir)
                .unwrap()
                .is_empty()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_flow_port_contracts_reject_partial_or_incompatible_edges() {
        let ir = sample_runtime_ir();
        let valid = vec![
            DataFlowPortContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                value_type: StateValueType::FloatSeries,
                unit: SemanticUnit::None,
            },
            DataFlowPortContract {
                node_id: "eq".into(),
                port_id: "in".into(),
                direction: DataFlowPortDirection::Input,
                value_type: StateValueType::FloatSeries,
                unit: SemanticUnit::None,
            },
        ];
        assert!(validate_data_flow_port_contracts(&ir, &valid).is_ok());

        let sampled = vec![
            DataFlowPortSignalContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                signal_kind: DataFlowSignalKind::Sampled,
            },
            DataFlowPortSignalContract {
                node_id: "eq".into(),
                port_id: "in".into(),
                direction: DataFlowPortDirection::Input,
                signal_kind: DataFlowSignalKind::Sampled,
            },
        ];
        assert!(validate_data_flow_port_signal_contracts(&ir, &valid, &sampled).is_ok());

        let mut incompatible_signal = sampled.clone();
        incompatible_signal[1].signal_kind = DataFlowSignalKind::Event;
        assert!(
            validate_data_flow_port_signal_contracts(&ir, &valid, &incompatible_signal)
                .unwrap_err()
                .contains("signal kinds")
        );

        let mut partial_signal = sampled.clone();
        partial_signal.pop();
        assert!(
            validate_data_flow_port_signal_contracts(&ir, &valid, &partial_signal)
                .unwrap_err()
                .contains("signal kinds")
        );

        let undeclared_port = vec![DataFlowPortSignalContract {
            node_id: "src".into(),
            port_id: "missing".into(),
            direction: DataFlowPortDirection::Output,
            signal_kind: DataFlowSignalKind::Sampled,
        }];
        assert!(
            validate_data_flow_port_signal_contracts(&ir, &valid, &undeclared_port)
                .unwrap_err()
                .contains("undeclared port")
        );

        let mut duplicate_signal = sampled.clone();
        duplicate_signal.push(sampled[0].clone());
        assert!(
            validate_data_flow_port_signal_contracts(&ir, &valid, &duplicate_signal)
                .unwrap_err()
                .contains("Duplicate data-flow signal contract")
        );
        assert_eq!(
            serde_json::from_value::<DataFlowPortSignalContract>(
                serde_json::to_value(&sampled[0]).unwrap()
            )
            .unwrap(),
            sampled[0]
        );

        let legacy_json = serde_json::to_value(&valid[0]).unwrap();
        assert_eq!(
            serde_json::from_value::<DataFlowPortContract>(legacy_json).unwrap(),
            valid[0]
        );

        assert!(
            validate_data_flow_port_contracts(&ir, &valid[..1])
                .unwrap_err()
                .contains("both endpoint")
        );

        let mut wrong_type = valid.clone();
        wrong_type[1].value_type = StateValueType::Float;
        assert!(
            validate_data_flow_port_contracts(&ir, &wrong_type)
                .unwrap_err()
                .contains("type")
        );

        let mut unit_ir = ir.clone();
        unit_ir.data_flow_edges[0].unit = SemanticUnit::Seconds;
        unit_ir.data_flow_edges[0].target_unit = Some(SemanticUnit::Seconds);
        let mut wrong_unit = valid.clone();
        wrong_unit[0].unit = SemanticUnit::Hertz;
        assert!(
            validate_data_flow_port_contracts(&unit_ir, &wrong_unit)
                .unwrap_err()
                .contains("units")
        );

        let mut duplicate = valid.clone();
        duplicate.push(valid[0].clone());
        assert!(
            validate_data_flow_port_contracts(&ir, &duplicate)
                .unwrap_err()
                .contains("Duplicate")
        );

        let mut unknown_node = valid;
        unknown_node[0].node_id = "missing".into();
        assert!(
            validate_data_flow_port_contracts(&ir, &unknown_node)
                .unwrap_err()
                .contains("unknown node")
        );
    }

    #[test]
    fn application_state_history_applies_atomic_batches_and_supports_undo_redo() {
        let mut ir = sample_runtime_ir();
        ir.state_fields.push(StateFieldSpec {
            id: "state.pan".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Ratio,
            default_value: StateValue::Float(0.0),
            min_value: Some(-1.0),
            max_value: Some(1.0),
            persistent: false,
            read_only: false,
        });
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        let mut history = ApplicationStateHistory::new(4).unwrap();
        let changed = history
            .execute(
                &mut runtime,
                [
                    ApplicationStateFieldUpdate {
                        field_id: "state.gain_db".into(),
                        value: StateValue::Float(6.0),
                    },
                    ApplicationStateFieldUpdate {
                        field_id: "state.pan".into(),
                        value: StateValue::Float(0.5),
                    },
                ],
                false,
            )
            .unwrap();
        assert_eq!(changed, vec!["state.gain_db", "state.pan"]);
        assert_eq!(history.undo_depth(), 1);
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(6.0))
        );
        assert_eq!(
            runtime.get_state("state.pan"),
            Some(&StateValue::Float(0.5))
        );

        let invalid = history.execute(
            &mut runtime,
            [
                ApplicationStateFieldUpdate {
                    field_id: "state.gain_db".into(),
                    value: StateValue::Float(-6.0),
                },
                ApplicationStateFieldUpdate {
                    field_id: "state.pan".into(),
                    value: StateValue::Float(2.0),
                },
            ],
            false,
        );
        assert!(invalid.is_err());
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(6.0))
        );
        assert_eq!(
            runtime.get_state("state.pan"),
            Some(&StateValue::Float(0.5))
        );
        assert_eq!(history.undo_depth(), 1);

        history.undo(&mut runtime).unwrap();
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(0.0))
        );
        assert_eq!(
            runtime.get_state("state.pan"),
            Some(&StateValue::Float(0.0))
        );
        assert_eq!(history.redo_depth(), 1);
        history.redo(&mut runtime).unwrap();
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(6.0))
        );
        assert_eq!(
            runtime.get_state("state.pan"),
            Some(&StateValue::Float(0.5))
        );
    }

    #[test]
    fn application_state_history_rejects_conflicting_external_state_changes() {
        let mut runtime = ApplicationRuntimeCore::from_ir(sample_runtime_ir()).unwrap();
        let mut history = ApplicationStateHistory::new(2).unwrap();
        history
            .execute(
                &mut runtime,
                [ApplicationStateFieldUpdate {
                    field_id: "state.gain_db".into(),
                    value: StateValue::Float(6.0),
                }],
                false,
            )
            .unwrap();
        runtime
            .set_field_value("state.gain_db", StateValue::Float(3.0), false)
            .unwrap();
        let before = runtime.state.clone();
        assert!(
            history
                .execute(
                    &mut runtime,
                    [ApplicationStateFieldUpdate {
                        field_id: "missing".into(),
                        value: StateValue::Float(4.0),
                    }],
                    false,
                )
                .is_err()
        );
        assert_eq!(history.undo_depth(), 1);
        assert!(history.undo(&mut runtime).is_err());
        assert_eq!(runtime.state, before);
        assert_eq!(history.undo_depth(), 1);
    }

    #[test]
    fn application_state_history_bounds_history_capacity_and_transaction_bytes() {
        assert!(ApplicationStateHistory::new(crate::MAX_APPLICATION_STATE_HISTORY + 1).is_err());
        let mut ir = sample_runtime_ir();
        ir.state_fields.push(StateFieldSpec {
            id: "state.samples".into(),
            value_type: StateValueType::FloatSeries,
            unit: SemanticUnit::None,
            default_value: StateValue::FloatSeries(Vec::new()),
            min_value: None,
            max_value: None,
            persistent: false,
            read_only: false,
        });
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        let mut history = ApplicationStateHistory::new(2).unwrap();
        let before = runtime.state.clone();
        let too_large = StateValue::FloatSeries(vec![0.25; 100_000]);
        assert!(
            history
                .execute(
                    &mut runtime,
                    [ApplicationStateFieldUpdate {
                        field_id: "state.samples".into(),
                        value: too_large,
                    }],
                    false,
                )
                .is_err()
        );
        assert_eq!(runtime.state, before);
        assert_eq!(history.undo_depth(), 0);
    }

    #[test]
    fn numeric_control_gesture_previews_then_commits_once_through_state_history() {
        let mut ir = sample_runtime_ir();
        let binding = ir
            .bindings
            .iter_mut()
            .find(|binding| binding.control_id == "gain_knob")
            .unwrap();
        binding.on_change_command = None;
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        let mapping = NumericControlMappingSpec {
            control_id: "gain_knob".into(),
            mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -24.0,
                output_max: 12.0,
                curve: NumericMappingCurve::Linear,
            },
        };

        let mut canceled = NumericControlGestureSession::begin(&runtime, &mapping).unwrap();
        assert!((canceled.initial_normalized() - (2.0 / 3.0)).abs() < 1e-12);
        canceled.set_normalized(0.75).unwrap();
        assert!((canceled.adjust_normalized(0.1, Some(0.5)).unwrap() - 0.8).abs() < 1e-12);
        assert!(
            matches!(canceled.preview_value().unwrap(), StateValue::Float(value) if (value - 4.8).abs() < 1e-12)
        );
        canceled.cancel();
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(0.0))
        );

        let mut committed = NumericControlGestureSession::begin(&runtime, &mapping).unwrap();
        committed.set_normalized(0.75).unwrap();
        let mut history = ApplicationStateHistory::new(4).unwrap();
        assert_eq!(
            committed.commit(&mut runtime, &mut history, false).unwrap(),
            vec!["state.gain_db"]
        );
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(3.0))
        );
        history.undo(&mut runtime).unwrap();
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(0.0))
        );
    }

    #[test]
    fn numeric_control_gesture_rejects_command_bound_and_stale_sessions() {
        let mut command_runtime = ApplicationRuntimeCore::from_ir(sample_runtime_ir()).unwrap();
        let mapping = NumericControlMappingSpec {
            control_id: "gain_knob".into(),
            mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -24.0,
                output_max: 12.0,
                curve: NumericMappingCurve::Linear,
            },
        };
        assert!(NumericControlGestureSession::begin(&command_runtime, &mapping).is_err());

        let binding = command_runtime
            .ir
            .bindings
            .iter_mut()
            .find(|binding| binding.control_id == "gain_knob")
            .unwrap();
        binding.on_change_command = None;
        command_runtime = ApplicationRuntimeCore::from_ir(command_runtime.ir).unwrap();
        let session = NumericControlGestureSession::begin(&command_runtime, &mapping).unwrap();
        command_runtime
            .set_field_value("state.gain_db", StateValue::Float(2.0), false)
            .unwrap();
        let mut history = ApplicationStateHistory::new(4).unwrap();
        let before = command_runtime.state.clone();
        assert!(
            session
                .commit(&mut command_runtime, &mut history, false)
                .is_err()
        );
        assert_eq!(command_runtime.state, before);
        assert_eq!(history.undo_depth(), 0);
    }

    #[test]
    fn numeric_automation_applies_state_only_batches_and_rejects_command_controls() {
        let mapping = NumericControlMappingSpec {
            control_id: "gain_knob".into(),
            mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -24.0,
                output_max: 12.0,
                curve: NumericMappingCurve::Linear,
            },
        };
        let lane = crate::NumericAutomationLane::new(
            "gain_knob",
            vec![
                NumericAutomationKeyframe {
                    clock: StreamClock::Beats {
                        beat: 0.0,
                        beats_per_minute: 120.0,
                    },
                    normalized_value: 0.25,
                    interpolation_to_next: crate::AutomationInterpolation::Linear,
                },
                NumericAutomationKeyframe {
                    clock: StreamClock::Beats {
                        beat: 4.0,
                        beats_per_minute: 120.0,
                    },
                    normalized_value: 0.75,
                    interpolation_to_next: crate::AutomationInterpolation::Linear,
                },
            ],
        )
        .unwrap();

        let mut command_runtime = ApplicationRuntimeCore::from_ir(sample_runtime_ir()).unwrap();
        let before = command_runtime.state.clone();
        assert!(
            command_runtime
                .apply_numeric_automation(
                    std::slice::from_ref(&mapping),
                    std::slice::from_ref(&lane),
                    StreamClock::Beats {
                        beat: 2.0,
                        beats_per_minute: 120.0,
                    },
                    false,
                )
                .is_err()
        );
        assert_eq!(command_runtime.state, before);

        let mut ir = sample_runtime_ir();
        ir.bindings
            .iter_mut()
            .find(|binding| binding.control_id == "gain_knob")
            .unwrap()
            .on_change_command = None;
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        assert_eq!(
            runtime
                .apply_numeric_automation(
                    std::slice::from_ref(&mapping),
                    std::slice::from_ref(&lane),
                    StreamClock::Beats {
                        beat: 2.0,
                        beats_per_minute: 120.0,
                    },
                    false,
                )
                .unwrap(),
            vec!["state.gain_db"]
        );
        assert_eq!(
            runtime.get_state("state.gain_db"),
            Some(&StateValue::Float(-6.0))
        );

        let mut authorized_ir = sample_runtime_ir();
        authorized_ir
            .bindings
            .iter_mut()
            .find(|binding| binding.control_id == "gain_knob")
            .unwrap()
            .on_change_command = None;
        let mut authorized_runtime = ApplicationRuntimeCore::from_ir(authorized_ir).unwrap();
        let authorization = crate::NumericControlAuthorizationSpec {
            control_id: "gain_knob".into(),
            required_permission: "perm.capture".into(),
        };
        let before_denied_automation = authorized_runtime.state.clone();
        assert!(matches!(
            authorized_runtime.apply_authorized_numeric_automation(
                std::slice::from_ref(&mapping),
                &[],
                std::slice::from_ref(&lane),
                StreamClock::Beats {
                    beat: 2.0,
                    beats_per_minute: 120.0,
                },
                false,
            ),
            Err(RuntimeError::InvalidParameterType { .. })
        ));
        assert_eq!(authorized_runtime.state, before_denied_automation);
        assert!(matches!(
            authorized_runtime.apply_authorized_numeric_automation(
                std::slice::from_ref(&mapping),
                std::slice::from_ref(&authorization),
                std::slice::from_ref(&lane),
                StreamClock::Beats {
                    beat: 2.0,
                    beats_per_minute: 120.0,
                },
                false,
            ),
            Err(RuntimeError::PermissionDenied { .. })
        ));
        assert_eq!(authorized_runtime.state, before_denied_automation);
        authorized_runtime.grant_permission("perm.capture").unwrap();
        assert_eq!(
            authorized_runtime
                .apply_authorized_numeric_automation(
                    std::slice::from_ref(&mapping),
                    std::slice::from_ref(&authorization),
                    std::slice::from_ref(&lane),
                    StreamClock::Beats {
                        beat: 2.0,
                        beats_per_minute: 120.0,
                    },
                    false,
                )
                .unwrap(),
            vec!["state.gain_db"]
        );
        authorized_runtime
            .revoke_permission("perm.capture")
            .unwrap();
        let after_revoke = authorized_runtime.state.clone();
        assert!(matches!(
            authorized_runtime.apply_authorized_numeric_automation(
                std::slice::from_ref(&mapping),
                std::slice::from_ref(&authorization),
                std::slice::from_ref(&lane),
                StreamClock::Beats {
                    beat: 3.0,
                    beats_per_minute: 120.0,
                },
                false,
            ),
            Err(RuntimeError::PermissionDenied { .. })
        ));
        assert_eq!(authorized_runtime.state, after_revoke);

        let mut ir = sample_runtime_ir();
        ir.bindings[0].on_change_command = None;
        ir.state_fields.push(StateFieldSpec {
            id: "state.locked_gain_db".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Decibel,
            default_value: StateValue::Float(0.0),
            min_value: Some(-60.0),
            max_value: Some(12.0),
            persistent: true,
            read_only: true,
        });
        ir.bindings.push(ControlBindingSpec {
            control_id: "locked_gain".into(),
            panel_id: "main".into(),
            component_kind: "rotary_dial".into(),
            label: "Locked Gain".into(),
            state_field_id: Some("state.locked_gain_db".into()),
            on_trigger_command: None,
            on_change_command: None,
            two_way: true,
            loop_guard_max_depth: 4,
        });
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        let before = runtime.state.clone();
        let locked_mapping = NumericControlMappingSpec {
            control_id: "locked_gain".into(),
            mapping: mapping.mapping,
        };
        let locked_lane = crate::NumericAutomationLane::new(
            "locked_gain",
            vec![NumericAutomationKeyframe {
                clock: StreamClock::Beats {
                    beat: 2.0,
                    beats_per_minute: 120.0,
                },
                normalized_value: 0.8,
                interpolation_to_next: crate::AutomationInterpolation::Linear,
            }],
        )
        .unwrap();
        assert!(
            runtime
                .apply_numeric_automation(
                    &[mapping, locked_mapping],
                    &[lane, locked_lane],
                    StreamClock::Beats {
                        beat: 2.0,
                        beats_per_minute: 120.0,
                    },
                    false,
                )
                .is_err()
        );
        assert_eq!(runtime.state, before);
    }

    #[test]
    fn future_data_flow_port_contract_schema_fails_closed() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join(format!(
            "doofusdock_future_port_contract_pkg_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "future-port-contract-test",
        );
        let sidecars = ApplicationRuntimeSidecars {
            data_flow_port_contracts: vec![
                DataFlowPortContract {
                    node_id: "src".into(),
                    port_id: "pcm".into(),
                    direction: DataFlowPortDirection::Output,
                    value_type: StateValueType::FloatSeries,
                    unit: SemanticUnit::None,
                },
                DataFlowPortContract {
                    node_id: "eq".into(),
                    port_id: "in".into(),
                    direction: DataFlowPortDirection::Input,
                    value_type: StateValueType::FloatSeries,
                    unit: SemanticUnit::None,
                },
            ],
            ..ApplicationRuntimeSidecars::default()
        };
        write_application_package_dir_with_runtime_sidecars(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &sidecars,
        )
        .unwrap();

        let sidecar_path = dir.join(DATA_FLOW_PORT_CONTRACTS_PATH);
        let mut future_json: serde_json::Value =
            serde_json::from_slice(&fs::read(&sidecar_path).unwrap()).unwrap();
        future_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_PORT_CONTRACTS_SCHEMA_VERSION + 1);
        let future_bytes = serde_json::to_vec_pretty(&future_json).unwrap();
        fs::write(&sidecar_path, &future_bytes).unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_PORT_CONTRACTS_PATH.into(),
            sha256_hex(&future_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();

        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("Unsupported data-flow port contracts schema_version")
        );

        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "future-signal-contract-test",
        );
        let signal_contracts = vec![
            DataFlowPortSignalContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                signal_kind: DataFlowSignalKind::Sampled,
            },
            DataFlowPortSignalContract {
                node_id: "eq".into(),
                port_id: "in".into(),
                direction: DataFlowPortDirection::Input,
                signal_kind: DataFlowSignalKind::Sampled,
            },
        ];
        write_application_package_dir_with_signal_contracts(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &sidecars,
            &signal_contracts,
        )
        .unwrap();
        let signal_path = dir.join(DATA_FLOW_PORT_SIGNAL_CONTRACTS_PATH);
        let mut future_json: serde_json::Value =
            serde_json::from_slice(&fs::read(&signal_path).unwrap()).unwrap();
        future_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_PORT_SIGNAL_CONTRACTS_SCHEMA_VERSION + 1);
        let future_bytes = serde_json::to_vec_pretty(&future_json).unwrap();
        fs::write(&signal_path, &future_bytes).unwrap();
        manifest.file_digests.insert(
            DATA_FLOW_PORT_SIGNAL_CONTRACTS_PATH.into(),
            sha256_hex(&future_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("Unsupported data-flow signal contracts schema_version")
        );

        let _ = fs::remove_dir_all(&dir);
        let mut adapter_ir = ir.clone();
        adapter_ir.data_flow_edges.push(DataFlowEdgeSpec {
            id: "gain-remap".into(),
            from_node: "src".into(),
            from_port: "gain".into(),
            to_node: "eq".into(),
            to_port: "gain".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Decibel,
            target_unit: None,
        });
        let adapter_sidecars = ApplicationRuntimeSidecars {
            data_flow_port_contracts: vec![
                DataFlowPortContract {
                    node_id: "src".into(),
                    port_id: "gain".into(),
                    direction: DataFlowPortDirection::Output,
                    value_type: StateValueType::Float,
                    unit: SemanticUnit::Decibel,
                },
                DataFlowPortContract {
                    node_id: "eq".into(),
                    port_id: "gain".into(),
                    direction: DataFlowPortDirection::Input,
                    value_type: StateValueType::Float,
                    unit: SemanticUnit::Decibel,
                },
            ],
            ..ApplicationRuntimeSidecars::default()
        };
        let adapter = DataFlowNumericAdapterSpec {
            edge_id: "gain-remap".into(),
            source_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -60.0,
                output_max: 0.0,
                curve: NumericMappingCurve::Linear,
            },
            target_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: 0.0,
                output_max: 1.0,
                curve: NumericMappingCurve::Linear,
            },
        };
        let mut adapter_manifest = ApplicationPackageManifest::default_paths(
            &adapter_ir.app_id,
            &adapter_ir.name,
            &adapter_ir.version,
            "themes/doofusdock-copper-deck",
            "future-numeric-adapter-test",
        );
        let adapter_options = DataFlowAdapterPackageOptions {
            runtime_sidecars: &adapter_sidecars,
            signal_contracts: &[],
            numeric_adapters: std::slice::from_ref(&adapter),
        };
        write_application_package_dir_with_data_flow_adapters(
            &dir,
            &mut adapter_manifest,
            &adapter_ir,
            &project_application_ir_to_urne(&adapter_ir).unwrap(),
            None,
            &adapter_options,
        )
        .unwrap();
        let adapter_path = dir.join(DATA_FLOW_NUMERIC_ADAPTERS_PATH);
        let mut future_json: serde_json::Value =
            serde_json::from_slice(&fs::read(&adapter_path).unwrap()).unwrap();
        future_json["schema_version"] =
            serde_json::json!(crate::DATA_FLOW_NUMERIC_ADAPTERS_SCHEMA_VERSION + 1);
        let future_bytes = serde_json::to_vec_pretty(&future_json).unwrap();
        fs::write(&adapter_path, &future_bytes).unwrap();
        adapter_manifest.file_digests.insert(
            DATA_FLOW_NUMERIC_ADAPTERS_PATH.into(),
            sha256_hex(&future_bytes),
        );
        fs::write(
            dir.join("app-manifest.json"),
            serde_json::to_vec_pretty(&adapter_manifest).unwrap(),
        )
        .unwrap();
        assert!(
            load_application_package_with_runtime_sidecars(&dir)
                .unwrap_err()
                .contains("Unsupported data-flow numeric adapters schema_version")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn application_package_dir_seals_digests_and_registers_extension() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join("doofusdock_app_pkg_test");
        let _ = fs::remove_dir_all(&dir);

        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "abc123",
        );
        write_application_package_dir(&dir, &mut manifest, &ir, &urne, None).unwrap();

        let (loaded_manifest, loaded_ir) = load_and_validate_application_package_dir(&dir).unwrap();
        assert_eq!(loaded_ir.app_id, ir.app_id);
        assert!(loaded_manifest.file_digests.len() >= 6);

        // Tamper detection on digest mismatch (`P17-16`).
        let ir_file = dir.join(&loaded_manifest.application_ir_path);
        fs::write(&ir_file, b"{}").unwrap();
        assert!(load_and_validate_application_package_dir(&dir).is_err());

        // ExtensionRegistry registration (`P15-05`).
        let mut reg = ExtensionRegistry::new(ApiVersion { major: 1, minor: 0 });
        let ext_id = register_application_extension(&mut reg, &ir).unwrap();
        assert_eq!(ext_id, "app:sample_audio");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn numeric_mapping_sidecar_is_optional_sealed_and_roundtrips() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join("doofusdock_numeric_mapping_pkg_test");
        let _ = fs::remove_dir_all(&dir);
        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "mapping-test",
        );
        let mappings = vec![NumericControlMappingSpec {
            control_id: "gain_knob".into(),
            mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -24.0,
                output_max: 12.0,
                curve: NumericMappingCurve::Power { exponent: 2.0 },
            },
        }];

        write_application_package_dir_with_numeric_mappings(
            &dir,
            &mut manifest,
            &ir,
            &urne,
            None,
            &mappings,
        )
        .unwrap();
        assert!(
            manifest
                .file_digests
                .contains_key(NUMERIC_CONTROL_MAPPINGS_PATH)
        );
        let (loaded_manifest, loaded_ir, loaded_mappings) =
            load_application_package_with_numeric_mappings(&dir).unwrap();
        assert_eq!(loaded_manifest.app_id, ir.app_id);
        assert_eq!(loaded_ir.app_id, ir.app_id);
        assert_eq!(loaded_mappings, mappings);
        assert!(load_and_validate_application_package_dir(&dir).is_ok());

        fs::write(dir.join(NUMERIC_CONTROL_MAPPINGS_PATH), b"[]").unwrap();
        assert!(
            load_application_package_with_numeric_mappings(&dir)
                .unwrap_err()
                .contains("SHA-256 digest mismatch")
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
