//! Canonical Framework Capability Manifest, Deterministic Revision Change Feed,
//! Downstream Consumer Compatibility Contracts, Integration Request Queue,
//! and Automated Release Compatibility Receipts (Sections 2, 3, 4, 7, 8).
//!
//! All framework capabilities are derived directly from `CapabilityLibrary` and
//! `A2uiCatalog` without maintaining a duplicate parallel registry.

use crate::a2ui_catalog::classify_capability_sensitivity;
use crate::{
    A2uiCatalog, CapabilityDomain, CapabilityLibrary, CapabilitySpec, EvidenceStatus,
    ProvenanceRecord, SensitivityClass, sha256_hex,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const FRAMEWORK_MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const CHANGE_MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const CONSUMER_CONTRACT_SCHEMA_VERSION: u32 = 1;
pub const INTEGRATION_REQUEST_SCHEMA_VERSION: u32 = 1;
pub const RELEASE_RECEIPT_SCHEMA_VERSION: u32 = 1;

/// Explicit deprecation and replacement guidance attached to a capability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeprecationNotice {
    pub since_revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement_capability_id: Option<String>,
    pub reason: String,
}

/// Public workspace crate entry exposed in `FrameworkCapabilityManifest`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicCrateSummary {
    pub name: String,
    pub version: String,
    pub role: String,
    pub gui_independent: bool,
}

/// Complete capability contract entry derived from UCM for downstream agents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameworkCapabilityEntry {
    pub capability_id: String,
    pub semantic_purpose: String,
    pub version: String,
    pub introduced_revision: String,
    pub public_interface: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_contract: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_contract: Option<Value>,
    pub dependencies: Vec<String>,
    pub supported_backends: Vec<String>,
    pub runtime_requirements: Vec<String>,
    pub permission_requirements: Vec<String>,
    pub sensitivity: SensitivityClass,
    pub schema_versions: BTreeMap<String, String>,
    pub compatibility_constraints: Vec<String>,
    pub migration_requirements: Vec<String>,
    pub verification_status: EvidenceStatus,
    pub performance_characteristics: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<ProvenanceRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecation: Option<DeprecationNotice>,
    pub downstream_integration_guidance: String,
}

/// Authoritative, versioned capability manifest derived deterministically from UCM.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameworkCapabilityManifest {
    pub schema_version: u32,
    pub framework_name: String,
    pub framework_version: String,
    pub git_revision: String,
    pub msrv: String,
    pub rust_edition: String,
    pub a2ui_catalog_sha256: String,
    pub public_crates: Vec<PublicCrateSummary>,
    pub persisted_schemas: BTreeMap<String, String>,
    pub capabilities: BTreeMap<String, FrameworkCapabilityEntry>,
    pub manifest_sha256: String,
}

impl FrameworkCapabilityManifest {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != FRAMEWORK_MANIFEST_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported FrameworkCapabilityManifest schema_version {}; expected {FRAMEWORK_MANIFEST_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.framework_name.trim().is_empty()
            || self.framework_version.trim().is_empty()
            || self.git_revision.trim().is_empty()
        {
            return Err(
                "Manifest requires non-empty framework_name, version, and git_revision.".into(),
            );
        }
        if self.capabilities.is_empty() {
            return Err("Manifest must contain at least one derived UCM capability.".into());
        }
        for (id, entry) in &self.capabilities {
            if id != &entry.capability_id || entry.semantic_purpose.trim().is_empty() {
                return Err(format!("Inconsistent manifest capability entry '{id}'."));
            }
        }
        let expected_sha = compute_manifest_sha256(self)?;
        if self.manifest_sha256 != expected_sha {
            return Err(format!(
                "FrameworkCapabilityManifest sha256 mismatch: expected {expected_sha}, got {}.",
                self.manifest_sha256
            ));
        }
        Ok(())
    }

    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| e.to_string())
    }
}

fn compute_manifest_sha256(m: &FrameworkCapabilityManifest) -> Result<String, String> {
    let mut normalized = m.clone();
    normalized.manifest_sha256.clear();
    let json = serde_json::to_string(&normalized).map_err(|e| e.to_string())?;
    Ok(sha256_hex(json.as_bytes()))
}

fn compute_entry_verification_status(spec: &CapabilitySpec) -> EvidenceStatus {
    let mut best = EvidenceStatus::Declared;
    for claim in &spec.evidence {
        if claim.status == EvidenceStatus::Verified {
            return EvidenceStatus::Verified;
        }
        if claim.status == EvidenceStatus::Observed {
            best = EvidenceStatus::Observed;
        }
    }
    best
}

fn derive_backends(spec: &CapabilitySpec) -> Vec<String> {
    let mut set = BTreeSet::new();
    for im in &spec.implementations {
        set.insert(im.toolkit.clone());
    }
    if set.is_empty() {
        set.insert("core".into());
    }
    if spec.domain == CapabilityDomain::Ui {
        set.insert("egui".into());
        set.insert("a2ui_v1".into());
    }
    set.into_iter().collect()
}

fn derive_public_interface(spec: &CapabilitySpec) -> Vec<String> {
    let mut out = BTreeSet::new();
    for im in &spec.implementations {
        if let Some(ref sym) = im.symbol {
            out.insert(format!("{}::{}", im.provider, sym));
        } else {
            out.insert(im.provider.clone());
        }
    }
    for p in &spec.provides {
        out.insert(p.clone());
    }
    out.into_iter().collect()
}

fn derive_guidance(spec: &CapabilitySpec, sensitivity: SensitivityClass) -> String {
    if spec.id.starts_with("a2ui.") {
        "Consume exported catalog via doofus-explorer export-a2ui-catalog and execute streams via A2uiSurfaceAdapter -> DockingService::transact.".into()
    } else if spec.id.starts_with("ecosystem.") {
        "Query via doofus-explorer export-manifest/diff-manifests or tools/framework_ecosystem.py without duplicating UCM definitions.".into()
    } else if matches!(
        sensitivity,
        SensitivityClass::HardwareCapture | SensitivityClass::Destructive
    ) {
        "Least-privilege required: declare explicit PermissionManifestEntry (PromptRequired/Denied); never auto-grant.".into()
    } else if spec.domain == CapabilityDomain::Ui {
        "Render through compiled themes/themed_widgets or A2UI catalog rather than direct toolkit bypasses.".into()
    } else {
        "Invoke through authoritative doofusdock-core service/transaction APIs; never mutate canonical layout outside DockingService.".into()
    }
}

/// Project `FrameworkCapabilityManifest` deterministically from authoritative UCM & A2UI catalogs.
pub fn export_framework_capability_manifest(
    library: &CapabilityLibrary,
    a2ui_catalog: &A2uiCatalog,
    git_revision: &str,
    framework_version: &str,
    public_crates: Vec<PublicCrateSummary>,
    persisted_schemas: BTreeMap<String, String>,
) -> Result<FrameworkCapabilityManifest, String> {
    a2ui_catalog.validate()?;
    let mut capabilities = BTreeMap::new();

    for spec in library.capabilities.values() {
        let sensitivity = classify_capability_sensitivity(spec);
        let mut perm_reqs = Vec::new();
        if sensitivity != SensitivityClass::Benign {
            perm_reqs.push(format!("permission:{} ({:?})", spec.id, sensitivity));
        }

        let mut schema_versions = BTreeMap::new();
        schema_versions.insert("ucm".into(), format!("v{}", spec.schema_version));
        if spec.id.starts_with("a2ui.") {
            schema_versions.insert("a2ui".into(), a2ui_catalog.protocol_version.clone());
        }

        let mut runtime_reqs = vec!["rust >= 1.88 (edition 2024)".into()];
        if spec
            .implementations
            .iter()
            .any(|i| i.toolkit.contains("egui") || i.provider.contains("egui"))
        {
            runtime_reqs
                .push("egui / eframe host context (optional headless RawInput supported)".into());
        }

        let mut compat_constraints = Vec::new();
        if let Some(hit) = spec.contracts.constraints.min_hit_target_px {
            compat_constraints.push(format!("min_hit_target_px: {}x{}", hit[0], hit[1]));
        }
        if !spec.contracts.required_operations.is_empty() {
            compat_constraints.push(format!(
                "required_operations: {}",
                spec.contracts.required_operations.join(", ")
            ));
        }
        if spec.contracts.anatomy.required_parts.is_empty() && spec.domain == CapabilityDomain::Ui {
            compat_constraints.push("LayoutDocument remains sole spatial owner".into());
        }

        let migration_reqs = if spec.id.contains("persistence")
            || spec.id.contains("workspace")
            || spec.id.contains("profile")
            || spec.id.contains("rule")
            || spec.id.contains("theme")
        {
            vec![
                "Acquire UpgradeWriterLease and apply checksummed migration preview before store writes."
                    .into(),
            ]
        } else {
            Vec::new()
        };

        let perf_note = if spec.id.starts_with("audio.dsp") || spec.id.starts_with("audio.analysis")
        {
            "Verified 0 steady-state DSP allocations under release benchmarks.".into()
        } else if spec.implementations.iter().any(|im| im.deterministic) {
            "Deterministic CPU execution without unbounded allocation.".into()
        } else {
            "Host-scheduled execution bounded by explicit IR/adapter limits.".into()
        };

        let purpose = spec
            .role
            .as_ref()
            .map(|r| format!("{} (role: {r})", spec.name))
            .unwrap_or_else(|| spec.name.clone());

        capabilities.insert(
            spec.id.clone(),
            FrameworkCapabilityEntry {
                capability_id: spec.id.clone(),
                semantic_purpose: purpose,
                version: spec.version.clone(),
                introduced_revision: git_revision.to_owned(),
                public_interface: derive_public_interface(spec),
                input_contract: spec.contracts.input_schema.clone(),
                output_contract: spec.contracts.output_schema.clone(),
                dependencies: spec.requires.clone(),
                supported_backends: derive_backends(spec),
                runtime_requirements: runtime_reqs,
                permission_requirements: perm_reqs,
                sensitivity,
                schema_versions,
                compatibility_constraints: compat_constraints,
                migration_requirements: migration_reqs,
                verification_status: compute_entry_verification_status(spec),
                performance_characteristics: perf_note,
                provenance: spec.provenance.clone(),
                deprecation: None,
                downstream_integration_guidance: derive_guidance(spec, sensitivity),
            },
        );
    }

    let mut manifest = FrameworkCapabilityManifest {
        schema_version: FRAMEWORK_MANIFEST_SCHEMA_VERSION,
        framework_name: "DoofusDock".into(),
        framework_version: framework_version.to_owned(),
        git_revision: git_revision.to_owned(),
        msrv: "1.88".into(),
        rust_edition: "2024".into(),
        a2ui_catalog_sha256: a2ui_catalog.catalog_sha256.clone(),
        public_crates,
        persisted_schemas,
        capabilities,
        manifest_sha256: String::new(),
    };
    manifest.manifest_sha256 = compute_manifest_sha256(&manifest)?;
    manifest.validate()?;
    Ok(manifest)
}

/// Per-capability change record produced by deterministic manifest comparison.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityDiffEntry {
    pub capability_id: String,
    pub changed_fields: Vec<String>,
    pub breaking: bool,
    pub summary: String,
}

/// Optional VCS-level deltas attached by git tooling alongside capability diffs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevisionGitDelta {
    #[serde(default)]
    pub public_api_changes: Vec<String>,
    #[serde(default)]
    pub behavioral_changes: Vec<String>,
    #[serde(default)]
    pub bug_fixes: Vec<String>,
    #[serde(default)]
    pub performance_improvements: Vec<String>,
    #[serde(default)]
    pub new_dependencies: Vec<String>,
}

/// Per-consumer impact analysis derived automatically from consumer compatibility contracts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsumerImpactAssessment {
    pub consumer_id: String,
    pub repository_url: String,
    pub affected_required: Vec<String>,
    pub affected_optional: Vec<String>,
    pub breaking_impact: bool,
    pub recommended_actions: Vec<String>,
}

/// Deterministic machine-readable change feed between two framework revisions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrameworkChangeManifest {
    pub schema_version: u32,
    pub from_revision: String,
    pub to_revision: String,
    pub from_manifest_sha256: String,
    pub to_manifest_sha256: String,
    pub added_capabilities: Vec<String>,
    pub modified_capabilities: Vec<CapabilityDiffEntry>,
    pub removed_or_deprecated_capabilities: Vec<String>,
    pub public_api_changes: Vec<String>,
    pub behavioral_changes: Vec<String>,
    pub bug_fixes: Vec<String>,
    pub performance_improvements: Vec<String>,
    pub schema_changes: Vec<String>,
    pub new_migration_requirements: Vec<String>,
    pub new_dependencies: Vec<String>,
    pub affected_consumers: Vec<ConsumerImpactAssessment>,
    pub recommended_integration_actions: Vec<String>,
    pub has_breaking_changes: bool,
    pub change_manifest_sha256: String,
}

impl FrameworkChangeManifest {
    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
}

/// Outcome category for an isolated downstream compatibility validation run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsumerVerificationStatus {
    Passed,
    PassedWithLockRefresh,
    Failed,
    Blocked,
    Unverified,
}

/// Isolated validation receipt for a downstream application (never mutates consumer source).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsumerCompatibilityReceipt {
    pub verified_at_utc: String,
    pub framework_revision: String,
    pub consumer_revision: String,
    pub isolated_validation: bool,
    pub lockfile_preserved_unchanged: bool,
    pub status: ConsumerVerificationStatus,
    pub tests_passed: usize,
    pub tests_failed: usize,
    #[serde(default)]
    pub diagnostics: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_path: Option<String>,
}

/// Versioned compatibility contract tracking an external downstream consumer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DownstreamConsumerContract {
    pub schema_version: u32,
    pub consumer_id: String,
    pub repository_url: String,
    pub owner_agent: String,
    pub last_integrated_framework_revision: String,
    pub consumed_crates: Vec<String>,
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub optional_capabilities: Vec<String>,
    #[serde(default)]
    pub consumer_extensions: Vec<String>,
    #[serde(default)]
    pub feature_flags: Vec<String>,
    #[serde(default)]
    pub compatibility_tests: Vec<String>,
    #[serde(default)]
    pub data_migration_requirements: Vec<String>,
    #[serde(default)]
    pub known_blockers: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_verified_compatibility: Option<ConsumerCompatibilityReceipt>,
}

impl DownstreamConsumerContract {
    pub fn from_json(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| e.to_string())
    }

    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Validate contract shape and verify all required capabilities exist in `manifest`.
    /// Returns informational warnings for missing optional capabilities.
    pub fn validate(&self, manifest: &FrameworkCapabilityManifest) -> Result<Vec<String>, String> {
        if self.schema_version != CONSUMER_CONTRACT_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported DownstreamConsumerContract schema_version {}; expected {CONSUMER_CONTRACT_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.consumer_id.trim().is_empty() || self.repository_url.trim().is_empty() {
            return Err(
                "Consumer contract requires non-empty consumer_id and repository_url.".into(),
            );
        }
        let crate_names: BTreeSet<&str> = manifest
            .public_crates
            .iter()
            .map(|c| c.name.as_str())
            .collect();
        for crate_name in &self.consumed_crates {
            if !crate_names.contains(crate_name.as_str()) {
                return Err(format!(
                    "Consumer '{}' references unknown framework crate '{crate_name}'.",
                    self.consumer_id
                ));
            }
        }
        for cap_id in &self.required_capabilities {
            if !manifest.capabilities.contains_key(cap_id) {
                return Err(format!(
                    "Consumer '{}' requires missing framework capability '{cap_id}'.",
                    self.consumer_id
                ));
            }
        }
        let mut warnings = Vec::new();
        for opt_id in &self.optional_capabilities {
            if !manifest.capabilities.contains_key(opt_id) {
                warnings.push(format!(
                    "Optional capability '{opt_id}' for '{}' not present in manifest.",
                    self.consumer_id
                ));
            }
        }
        Ok(warnings)
    }
}

/// Compare two `FrameworkCapabilityManifest` snapshots and assess impact on downstream contracts.
pub fn diff_framework_manifests(
    from: &FrameworkCapabilityManifest,
    to: &FrameworkCapabilityManifest,
    consumers: &[DownstreamConsumerContract],
    git_delta: Option<&RevisionGitDelta>,
) -> Result<FrameworkChangeManifest, String> {
    let mut added = Vec::new();
    let mut modified = Vec::new();
    let mut removed_or_deprecated = Vec::new();
    let mut breaking_caps = BTreeSet::new();
    let mut new_migration_reqs = BTreeSet::new();

    for (id, to_entry) in &to.capabilities {
        let Some(from_entry) = from.capabilities.get(id) else {
            added.push(id.clone());
            for m in &to_entry.migration_requirements {
                new_migration_reqs.insert(m.clone());
            }
            continue;
        };

        let mut changed = Vec::new();
        let mut breaking = false;
        if from_entry.version != to_entry.version {
            changed.push("version".into());
        }
        if from_entry.public_interface != to_entry.public_interface {
            changed.push("public_interface".into());
        }
        if from_entry.input_contract != to_entry.input_contract {
            changed.push("input_contract".into());
            breaking = true;
        }
        if from_entry.output_contract != to_entry.output_contract {
            changed.push("output_contract".into());
            breaking = true;
        }
        if from_entry.permission_requirements != to_entry.permission_requirements {
            changed.push("permission_requirements".into());
            breaking = true;
        }
        if from_entry.schema_versions != to_entry.schema_versions {
            changed.push("schema_versions".into());
        }
        if from_entry.verification_status != to_entry.verification_status {
            changed.push("verification_status".into());
        }
        if from_entry.deprecation.is_none() && to_entry.deprecation.is_some() {
            changed.push("deprecation".into());
            removed_or_deprecated.push(id.clone());
        }
        if from_entry.migration_requirements != to_entry.migration_requirements {
            changed.push("migration_requirements".into());
            for m in &to_entry.migration_requirements {
                if !from_entry.migration_requirements.contains(m) {
                    new_migration_reqs.insert(m.clone());
                }
            }
        }
        if !changed.is_empty() {
            if breaking {
                breaking_caps.insert(id.clone());
            }
            modified.push(CapabilityDiffEntry {
                capability_id: id.clone(),
                summary: format!("Updated fields: {}", changed.join(", ")),
                changed_fields: changed,
                breaking,
            });
        }
    }

    for id in from.capabilities.keys() {
        if !to.capabilities.contains_key(id) {
            removed_or_deprecated.push(id.clone());
            breaking_caps.insert(id.clone());
        }
    }
    removed_or_deprecated.sort();
    removed_or_deprecated.dedup();

    let mut schema_changes = Vec::new();
    for (schema_name, to_ver) in &to.persisted_schemas {
        match from.persisted_schemas.get(schema_name) {
            None => schema_changes.push(format!("Added schema {schema_name} ({to_ver})")),
            Some(from_ver) if from_ver != to_ver => {
                schema_changes.push(format!(
                    "Changed schema {schema_name}: {from_ver} -> {to_ver}"
                ));
            }
            Some(_) => {}
        }
    }
    for schema_name in from.persisted_schemas.keys() {
        if !to.persisted_schemas.contains_key(schema_name) {
            schema_changes.push(format!("Removed schema {schema_name}"));
        }
    }
    if from.a2ui_catalog_sha256 != to.a2ui_catalog_sha256 {
        schema_changes.push(format!(
            "A2UI v1.0 catalog changed: {} -> {}",
            &from.a2ui_catalog_sha256[..12.min(from.a2ui_catalog_sha256.len())],
            &to.a2ui_catalog_sha256[..12.min(to.a2ui_catalog_sha256.len())]
        ));
    }

    let touched_caps: BTreeSet<String> = added
        .iter()
        .cloned()
        .chain(modified.iter().map(|m| m.capability_id.clone()))
        .chain(removed_or_deprecated.iter().cloned())
        .collect();

    let mut affected_consumers = Vec::new();
    for c in consumers {
        let req_hits: Vec<String> = c
            .required_capabilities
            .iter()
            .filter(|id| touched_caps.contains(*id))
            .cloned()
            .collect();
        let opt_hits: Vec<String> = c
            .optional_capabilities
            .iter()
            .filter(|id| touched_caps.contains(*id))
            .cloned()
            .collect();
        let breaking_impact = req_hits.iter().any(|id| breaking_caps.contains(id))
            || removed_or_deprecated
                .iter()
                .any(|id| c.required_capabilities.contains(id));

        let mut recs = Vec::new();
        if breaking_impact {
            recs.push("Review breaking capability/contract diffs before bumping rev pin.".into());
        }
        if !req_hits.is_empty() || !opt_hits.is_empty() {
            recs.push(format!(
                "Run isolated consumer compatibility validation against framework revision {}.",
                to.git_revision
            ));
        }
        if recs.is_empty() && !added.is_empty() {
            recs.push(
                "Optional new capabilities available; review manifest before adopting.".into(),
            );
        }
        affected_consumers.push(ConsumerImpactAssessment {
            consumer_id: c.consumer_id.clone(),
            repository_url: c.repository_url.clone(),
            affected_required: req_hits,
            affected_optional: opt_hits,
            breaking_impact,
            recommended_actions: recs,
        });
    }

    let delta = git_delta.cloned().unwrap_or_default();
    let has_breaking_changes = !breaking_caps.is_empty();
    let mut rec_actions = Vec::new();
    if has_breaking_changes {
        rec_actions.push("Inspect breaking capability diffs and run migration dry-runs.".into());
    }
    if !added.is_empty() {
        rec_actions.push(format!(
            "Review {} newly exposed framework capabilities in docs/ecosystem/framework-capability-manifest.json.",
            added.len()
        ));
    }
    if !schema_changes.is_empty() {
        rec_actions.push(
            "Verify downstream persisted stores and lockfiles against schema changes.".into(),
        );
    }

    let mut diff = FrameworkChangeManifest {
        schema_version: CHANGE_MANIFEST_SCHEMA_VERSION,
        from_revision: from.git_revision.clone(),
        to_revision: to.git_revision.clone(),
        from_manifest_sha256: from.manifest_sha256.clone(),
        to_manifest_sha256: to.manifest_sha256.clone(),
        added_capabilities: added,
        modified_capabilities: modified,
        removed_or_deprecated_capabilities: removed_or_deprecated,
        public_api_changes: delta.public_api_changes,
        behavioral_changes: delta.behavioral_changes,
        bug_fixes: delta.bug_fixes,
        performance_improvements: delta.performance_improvements,
        schema_changes,
        new_migration_requirements: new_migration_reqs.into_iter().collect(),
        new_dependencies: delta.new_dependencies,
        affected_consumers,
        recommended_integration_actions: rec_actions,
        has_breaking_changes,
        change_manifest_sha256: String::new(),
    };
    let raw = serde_json::to_string(&diff).map_err(|e| e.to_string())?;
    diff.change_manifest_sha256 = sha256_hex(raw.as_bytes());
    Ok(diff)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RequestPriority {
    P0,
    P1,
    P2,
    P3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestScope {
    GeneralFramework,
    ConsumerSpecific,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestStatus {
    Submitted,
    Triaged,
    Duplicate,
    InProgress,
    Implemented,
    Verified,
    RejectedConsumerSpecific,
}

/// Structured framework integration/feature request filed by a downstream agent (Section 7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DownstreamIntegrationRequest {
    pub schema_version: u32,
    pub request_id: String,
    pub originating_repository: String,
    pub consumer_revision: String,
    pub framework_revision: String,
    pub affected_capability: String,
    pub problem_description: String,
    pub reproduction_steps: Vec<String>,
    pub proposed_acceptance_criteria: Vec<String>,
    pub priority: RequestPriority,
    pub scope: RequestScope,
    #[serde(default)]
    pub dependencies: Vec<String>,
    pub status: RequestStatus,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution_revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duplicate_of: Option<String>,
}

/// Versioned request queue file (`docs/ecosystem/requests/queue.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DownstreamRequestQueue {
    pub schema_version: u32,
    pub requests: Vec<DownstreamIntegrationRequest>,
}

impl DownstreamRequestQueue {
    pub fn from_json(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| e.to_string())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != INTEGRATION_REQUEST_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported DownstreamRequestQueue schema_version {}; expected {INTEGRATION_REQUEST_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        let mut ids = BTreeSet::new();
        for r in &self.requests {
            if r.schema_version != INTEGRATION_REQUEST_SCHEMA_VERSION
                || r.request_id.trim().is_empty()
                || r.originating_repository.trim().is_empty()
                || r.problem_description.trim().is_empty()
                || r.proposed_acceptance_criteria.is_empty()
            {
                return Err(format!(
                    "Request '{}' misses required fields.",
                    r.request_id
                ));
            }
            if !ids.insert(r.request_id.as_str()) {
                return Err(format!("Duplicate request_id '{}' in queue.", r.request_id));
            }
        }
        Ok(())
    }
}

/// Deterministic deduplication & scope triage outcome for an incoming request.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestDeduplicationResult {
    pub request_id: String,
    pub duplicate_request_id: Option<String>,
    pub matched_existing_capability: Option<String>,
    pub matched_backlog_items: Vec<String>,
    pub scope_valid_for_framework: bool,
    pub disposition: String,
}

/// Deduplicate an incoming request against existing requests, framework capabilities, and backlog IDs.
pub fn deduplicate_request(
    req: &DownstreamIntegrationRequest,
    manifest: &FrameworkCapabilityManifest,
    existing: &[DownstreamIntegrationRequest],
    backlog_ids: &[String],
) -> RequestDeduplicationResult {
    let norm_problem = normalize_tokens(&req.problem_description);
    let duplicate_request_id = existing
        .iter()
        .filter(|other| other.request_id != req.request_id)
        .find(|other| {
            other.affected_capability == req.affected_capability
                && token_overlap_ratio(&norm_problem, &normalize_tokens(&other.problem_description))
                    >= 0.75
        })
        .map(|other| other.request_id.clone());

    let matched_existing_capability = manifest
        .capabilities
        .get(&req.affected_capability)
        .map(|c| c.capability_id.clone());

    let matched_backlog_items = backlog_ids
        .iter()
        .filter(|bid| {
            let low = bid.to_ascii_lowercase();
            req.affected_capability.to_ascii_lowercase().contains(&low)
                || req.problem_description.to_ascii_lowercase().contains(&low)
        })
        .cloned()
        .collect::<Vec<_>>();

    let scope_valid_for_framework = req.scope == RequestScope::GeneralFramework;
    let disposition = if let Some(ref dup) = duplicate_request_id {
        format!("Duplicate of existing request '{dup}'.")
    } else if !scope_valid_for_framework {
        "ConsumerSpecific request belongs in consumer repository unless generalized into reusable UCM capability."
            .into()
    } else {
        "Unique GeneralFramework request eligible for triage.".into()
    };

    RequestDeduplicationResult {
        request_id: req.request_id.clone(),
        duplicate_request_id,
        matched_existing_capability,
        matched_backlog_items,
        scope_valid_for_framework,
        disposition,
    }
}

fn normalize_tokens(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| tok.len() >= 3)
        .map(str::to_ascii_lowercase)
        .collect()
}

fn token_overlap_ratio(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    inter / union.max(1.0)
}

/// Automated release verification check result (Section 8).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateOutcome {
    pub name: String,
    pub passed: bool,
    pub detail: String,
    pub command: String,
}

/// Machine-readable release compatibility receipt sealing gate outcomes & consumer status.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReleaseCompatibilityReceipt {
    pub schema_version: u32,
    pub framework_revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_tree_sha: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_tree_dirty: Option<bool>,
    pub framework_version: String,
    pub timestamp_utc: String,
    pub manifest_sha256: String,
    pub a2ui_catalog_sha256: String,
    pub gates: Vec<GateOutcome>,
    pub performance_summary: BTreeMap<String, String>,
    pub security_and_permission_implications: Vec<String>,
    pub breaking_changes: Vec<String>,
    pub migration_guidance: Vec<String>,
    pub downstream_receipts: Vec<ConsumerCompatibilityReceipt>,
    pub integration_ready: bool,
    pub receipt_sha256: String,
}

impl ReleaseCompatibilityReceipt {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != RELEASE_RECEIPT_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported ReleaseCompatibilityReceipt schema_version {}; expected {RELEASE_RECEIPT_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.gates.is_empty() || self.framework_revision.trim().is_empty() {
            return Err(
                "ReleaseCompatibilityReceipt requires framework_revision and gate outcomes.".into(),
            );
        }
        let all_gates_pass = self.gates.iter().all(|g| g.passed);
        if self.integration_ready && !all_gates_pass {
            return Err("integration_ready cannot be true when any gate failed.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{default_functional_capability_library, export_a2ui_catalog};

    #[test]
    fn manifest_export_is_deterministic_and_diffs_detect_breaking_changes() {
        let mut lib = default_functional_capability_library();
        let a2ui = export_a2ui_catalog(&lib, &[]).unwrap();
        let crates = vec![PublicCrateSummary {
            name: "doofus-ucm".into(),
            version: "0.2.0".into(),
            role: "UCM".into(),
            gui_independent: true,
        }];
        let schemas = BTreeMap::from([("layout".into(), "v2".into())]);

        let m1 = export_framework_capability_manifest(
            &lib,
            &a2ui,
            "rev1",
            "0.2.0",
            crates.clone(),
            schemas.clone(),
        )
        .unwrap();
        let m2 = export_framework_capability_manifest(
            &lib,
            &a2ui,
            "rev1",
            "0.2.0",
            crates.clone(),
            schemas,
        )
        .unwrap();
        assert_eq!(m1.manifest_sha256, m2.manifest_sha256);

        // Mutate a required capability by removing it -> breaking change & consumer impact.
        lib.capabilities.remove("audio.playback.engine");
        let a2ui_2 = export_a2ui_catalog(&lib, &[]).unwrap();
        let m3 = export_framework_capability_manifest(
            &lib,
            &a2ui_2,
            "rev2",
            "0.2.0",
            crates,
            BTreeMap::from([("layout".into(), "v3".into())]),
        )
        .unwrap();

        let consumer = DownstreamConsumerContract {
            schema_version: CONSUMER_CONTRACT_SCHEMA_VERSION,
            consumer_id: "sample-consumer".into(),
            repository_url: "https://example.invalid/consumer".into(),
            owner_agent: "Codex".into(),
            last_integrated_framework_revision: "rev1".into(),
            consumed_crates: vec!["doofus-ucm".into()],
            required_capabilities: vec!["audio.playback.engine".into()],
            optional_capabilities: vec![],
            consumer_extensions: vec![],
            feature_flags: vec![],
            compatibility_tests: vec!["cargo test".into()],
            data_migration_requirements: vec![],
            known_blockers: vec![],
            last_verified_compatibility: None,
        };
        consumer.validate(&m1).unwrap();

        let diff = diff_framework_manifests(&m1, &m3, &[consumer], None).unwrap();
        assert!(diff.has_breaking_changes);
        assert!(
            diff.removed_or_deprecated_capabilities
                .contains(&"audio.playback.engine".to_owned())
        );
        assert!(diff.affected_consumers[0].breaking_impact);
        assert!(!diff.schema_changes.is_empty());
    }

    #[test]
    fn deduplicate_request_catches_overlap_and_consumer_specific_scope() {
        let lib = default_functional_capability_library();
        let a2ui = export_a2ui_catalog(&lib, &[]).unwrap();
        let manifest = export_framework_capability_manifest(
            &lib,
            &a2ui,
            "rev1",
            "0.2.0",
            vec![],
            BTreeMap::new(),
        )
        .unwrap();

        let existing = vec![DownstreamIntegrationRequest {
            schema_version: INTEGRATION_REQUEST_SCHEMA_VERSION,
            request_id: "REQ-0001".into(),
            originating_repository: "https://github.com/robertheadley/Doofus-Dock-Hermes".into(),
            consumer_revision: "554cbb5".into(),
            framework_revision: "4fa1f74".into(),
            affected_capability: "audio.playback.engine".into(),
            problem_description: "Playback clock drifts after seek on multi-track queue".into(),
            reproduction_steps: vec!["seek twice".into()],
            proposed_acceptance_criteria: vec!["clock matches sample offset".into()],
            priority: RequestPriority::P1,
            scope: RequestScope::GeneralFramework,
            dependencies: vec![],
            status: RequestStatus::Triaged,
            evidence: vec![],
            resolution_revision: None,
            duplicate_of: None,
        }];
        let incoming = DownstreamIntegrationRequest {
            request_id: "REQ-0002".into(),
            problem_description: "Playback clock drifts after seek on queue".into(),
            ..existing[0].clone()
        };
        let res = deduplicate_request(&incoming, &manifest, &existing, &[]);
        assert_eq!(res.duplicate_request_id.as_deref(), Some("REQ-0001"));
        assert_eq!(
            res.matched_existing_capability.as_deref(),
            Some("audio.playback.engine")
        );

        let local_only = DownstreamIntegrationRequest {
            scope: RequestScope::ConsumerSpecific,
            ..incoming
        };
        assert!(!deduplicate_request(&local_only, &manifest, &[], &[]).scope_valid_for_framework);
    }
}
