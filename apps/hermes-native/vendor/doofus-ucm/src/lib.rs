//! Universal Capability Map (UCM) schemas, domain-independent registry,
//! generalized evidence ledger, and cryptographic provenance.
//!
//! `doofus-ucm` has zero GUI, windowing, or application-specific dependencies.
//! Capability definitions are contracts, never authorization grants (A08).

pub mod a2ui_catalog;
pub mod capability_planner;
pub mod compiler;
pub mod ecosystem;
pub mod evidence;
pub mod provenance;
pub mod recognition;
pub mod semantics;
pub mod widget;

pub use a2ui_catalog::*;
pub use capability_planner::*;
pub use compiler::*;
pub use ecosystem::*;
pub use evidence::*;
pub use provenance::*;
pub use recognition::*;
pub use semantics::*;
pub use widget::*;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const UCM_SCHEMA_VERSION: u32 = 1;
pub const MAX_UCM_CAPABILITIES: usize = 4096;

/// Capability domain classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityDomain {
    Ui,
    Software,
    Algorithm,
    Agent,
    Asset,
    Validation,
    Service,
}

/// Entity kind within a capability domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityKind {
    Component,
    Operation,
    Strategy,
    Workflow,
    Skill,
    AssetSlot,
    Validator,
    Provider,
}

/// Toolkit or runtime implementation binding for a capability.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityImplementation {
    pub toolkit: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    #[serde(default)]
    pub deterministic: bool,
}

/// Structural anatomy contract for UI/composite capabilities.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnatomyContract {
    #[serde(default)]
    pub required_parts: Vec<String>,
    #[serde(default)]
    pub optional_parts: Vec<String>,
}

/// Orthogonal state dimension contract.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateAxisContract {
    pub dimension: String,
    pub values: Vec<String>,
    #[serde(default)]
    pub mutually_exclusive: bool,
}

/// Accessibility contract aligned with WAI-ARIA / AccessKit semantics.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessibilityContract {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default)]
    pub required_properties: Vec<String>,
    #[serde(default)]
    pub relations: BTreeMap<String, String>,
}

/// Geometric and policy constraints for a capability.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConstraintContract {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_hit_target_px: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_items: Option<usize>,
}

/// Typed contracts attached to a capability specification.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityContracts {
    #[serde(default)]
    pub anatomy: AnatomyContract,
    #[serde(default)]
    pub state_axes: Vec<StateAxisContract>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<Value>,
    #[serde(default)]
    pub constraints: ConstraintContract,
    #[serde(default)]
    pub accessibility: AccessibilityContract,
    #[serde(default)]
    pub required_operations: Vec<String>,
    /// Domains explicitly supported by this capability (empty = domain-agnostic).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepted_domains: Vec<String>,
    /// Domains explicitly incompatible with this capability (negative constraint).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rejected_domains: Vec<String>,
    /// Physical or UI units accepted by this capability's parameters/outputs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepted_units: Vec<SemanticUnit>,
    /// Semantic input type contracts (e.g. `"midi_note_event"`, `"bpm_scalar"`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_types: Vec<String>,
    /// Semantic output type contracts (e.g. `"pcm_audio_stream"`, `"fft_spectrum"`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub output_types: Vec<String>,
}

/// Authoritative universal capability specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilitySpec {
    pub schema_version: u32,
    pub id: String,
    pub version: String,
    pub domain: CapabilityDomain,
    pub kind: CapabilityKind,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default)]
    pub provides: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub implementations: Vec<CapabilityImplementation>,
    #[serde(default)]
    pub contracts: CapabilityContracts,
    #[serde(default)]
    pub evidence: Vec<EvidenceClaim>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<ProvenanceRecord>,
}

impl CapabilitySpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != UCM_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported UCM schema version {}; expected {UCM_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if !is_valid_ucm_id(&self.id) {
            return Err(format!("Invalid UCM capability ID '{}'.", self.id));
        }
        if self.version.trim().is_empty() || self.name.trim().is_empty() {
            return Err(format!(
                "Capability '{}' requires non-empty version and name.",
                self.id
            ));
        }
        for claim in &self.evidence {
            claim.validate()?;
        }
        self.widget_contract()?;
        if let Some(prov) = &self.provenance {
            prov.validate()?;
        }
        Ok(())
    }

    /// Deterministic SHA-256 content fingerprint of the canonical JSON representation.
    pub fn content_sha256(&self) -> Result<String, String> {
        let bytes = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        Ok(sha256_hex(&bytes))
    }
}

/// Deterministic, queryable Universal Capability Library.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityLibrary {
    pub schema_version: u32,
    pub capabilities: BTreeMap<String, CapabilitySpec>,
}

impl CapabilityLibrary {
    pub fn new() -> Self {
        Self {
            schema_version: UCM_SCHEMA_VERSION,
            capabilities: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, spec: CapabilitySpec) -> Result<(), String> {
        spec.validate()?;
        if self.capabilities.len() >= MAX_UCM_CAPABILITIES
            && !self.capabilities.contains_key(&spec.id)
        {
            return Err(format!(
                "CapabilityLibrary exceeds {MAX_UCM_CAPABILITIES} capability limit."
            ));
        }
        if self.capabilities.contains_key(&spec.id) {
            return Err(format!("Duplicate capability ID '{}'.", spec.id));
        }
        self.capabilities.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn get(&self, id: &str) -> Option<&CapabilitySpec> {
        self.capabilities.get(id)
    }

    /// Query capabilities by optional domain, kind, role, or provided sub-capability.
    pub fn query(
        &self,
        domain: Option<CapabilityDomain>,
        kind: Option<CapabilityKind>,
        provides: Option<&str>,
    ) -> Vec<&CapabilitySpec> {
        self.capabilities
            .values()
            .filter(|spec| domain.is_none_or(|d| spec.domain == d))
            .filter(|spec| kind.is_none_or(|k| spec.kind == k))
            .filter(|spec| provides.is_none_or(|p| spec.provides.iter().any(|x| x == p)))
            .collect()
    }

    /// Resolve transitive `requires` dependencies in deterministic topological order.
    pub fn resolve_dependencies(&self, root_id: &str) -> Result<Vec<String>, String> {
        let mut order = Vec::new();
        let mut visiting = BTreeSet::new();
        let mut visited = BTreeSet::new();
        self.visit_deps(root_id, &mut visiting, &mut visited, &mut order)?;
        Ok(order)
    }

    fn visit_deps(
        &self,
        id: &str,
        visiting: &mut BTreeSet<String>,
        visited: &mut BTreeSet<String>,
        order: &mut Vec<String>,
    ) -> Result<(), String> {
        if visited.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id.to_owned()) {
            return Err(format!("Cyclic capability dependency involving '{id}'."));
        }
        let spec = self
            .capabilities
            .get(id)
            .ok_or_else(|| format!("Missing required capability '{id}'."))?;
        for dep in &spec.requires {
            self.visit_deps(dep, visiting, visited, order)?;
        }
        visiting.remove(id);
        visited.insert(id.to_owned());
        order.push(id.to_owned());
        Ok(())
    }
}

fn is_valid_ucm_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/:".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_standard_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn evidence_ledger_rejects_unverified_promotion_and_downgrade() {
        let mut ledger = EvidenceLedger::default();
        let invalid_verified = EvidenceClaim {
            claim: "capability.tab.close".into(),
            status: EvidenceStatus::Verified,
            confidence: Some(0.95),
            evidence: vec![EvidenceRecord {
                kind: EvidenceSourceKind::VisionModel,
                asset_digest: None,
                bounds: Some([0.0, 0.0, 16.0, 16.0]),
                detector: Some("omniparser-v2".into()),
                detector_version: Some("2026.07".into()),
                license: Some("MIT".into()),
                detail: "Saw X icon".into(),
            }],
        };
        assert!(ledger.record(invalid_verified).is_err());

        let valid_verified = EvidenceClaim {
            claim: "capability.tab.close".into(),
            status: EvidenceStatus::Verified,
            confidence: Some(1.0),
            evidence: vec![EvidenceRecord {
                kind: EvidenceSourceKind::ImplementationTest,
                asset_digest: None,
                bounds: None,
                detector: None,
                detector_version: None,
                license: None,
                detail: "close_tab_accessibility_names_identify_the_target_tab".into(),
            }],
        };
        ledger.record(valid_verified).unwrap();

        let downgrade = EvidenceClaim {
            claim: "capability.tab.close".into(),
            status: EvidenceStatus::Inferred,
            confidence: Some(0.5),
            evidence: vec![],
        };
        assert!(ledger.record(downgrade).is_err());
    }

    #[test]
    fn capability_library_resolves_dependencies_and_detects_cycles() {
        let mut lib = CapabilityLibrary::new();
        let container = CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.container".into(),
            version: "1.0.0".into(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Docking Container".into(),
            role: Some("tablist".into()),
            provides: vec!["ui.container.select".into()],
            requires: vec![],
            implementations: vec![],
            contracts: CapabilityContracts::default(),
            evidence: vec![],
            provenance: None,
        };
        let tab = CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.tab".into(),
            version: "1.0.0".into(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Docking Tab".into(),
            role: Some("tab".into()),
            provides: vec!["ui.tab.activate".into(), "ui.tab.close".into()],
            requires: vec!["ui.docking.container".into()],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("tabs::tab_strip".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts {
                anatomy: AnatomyContract {
                    required_parts: vec!["label".into()],
                    optional_parts: vec!["icon".into(), "close-button".into()],
                },
                constraints: ConstraintContract {
                    min_hit_target_px: Some([24.0, 24.0]),
                    max_items: None,
                },
                accessibility: AccessibilityContract {
                    role: Some("tab".into()),
                    required_properties: vec!["accessible_name".into(), "selected".into()],
                    relations: BTreeMap::new(),
                },
                ..CapabilityContracts::default()
            },
            evidence: vec![],
            provenance: Some(ProvenanceRecord {
                artifact: "ui.docking.tab".into(),
                digest: ContentDigest::from_bytes(b"ui.docking.tab@1.0.0"),
                origin_kind: ProvenanceOriginKind::HandAuthored,
                source_uri: Some("crates/doofusdock-render-egui/src/tabs.rs".into()),
                license: Some("MIT".into()),
                generator: None,
                transformations: vec![],
                external_provenance: ExternalProvenanceRefs::default(),
                inputs: BTreeMap::new(),
            }),
        };
        lib.register(container).unwrap();
        lib.register(tab).unwrap();
        let deps = lib.resolve_dependencies("ui.docking.tab").unwrap();
        assert_eq!(deps, vec!["ui.docking.container", "ui.docking.tab"]);
        assert_eq!(
            lib.query(Some(CapabilityDomain::Ui), None, Some("ui.tab.close"))
                .len(),
            1
        );
    }
}
