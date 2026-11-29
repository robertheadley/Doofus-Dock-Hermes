//! Deterministic Semantic UI Compiler (P9).
//!
//! Resolves declarative UI requirements against an authoritative
//! `CapabilityLibrary` before any AI reasoning is consulted. Reports explicit
//! `CapabilityGap`s when no valid implementation exists rather than fabricating support.

use crate::{
    CapabilityDomain, CapabilityImplementation, CapabilityKind, CapabilityLibrary, CapabilitySpec,
    EvidenceClaim, EvidenceRecord, EvidenceSourceKind, EvidenceStatus,
};
use serde::{Deserialize, Serialize};

/// Declarative requirement submitted to the Semantic UI Compiler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiRequirement {
    pub target_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    pub target_toolkit: String,
}

/// Explicit gap reported when no registered capability satisfies a requirement.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityGap {
    pub target_name: String,
    pub missing_capabilities: Vec<String>,
    pub reason: String,
}

/// Deterministic compilation output for a satisfied `UiRequirement`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompiledUiPlan {
    pub target_name: String,
    pub matched_capability: String,
    pub resolved_dependencies: Vec<String>,
    pub implementation: CapabilityImplementation,
    pub evidence: EvidenceClaim,
}

/// Attempt deterministic resolution of a `UiRequirement` against `library`.
pub fn compile_ui_requirement(
    library: &CapabilityLibrary,
    req: &UiRequirement,
) -> Result<CompiledUiPlan, CapabilityGap> {
    if req.target_name.trim().is_empty() || req.target_toolkit.trim().is_empty() {
        return Err(CapabilityGap {
            target_name: req.target_name.clone(),
            missing_capabilities: req.required_capabilities.clone(),
            reason: "UiRequirement requires non-empty target_name and target_toolkit.".into(),
        });
    }

    let candidates: Vec<&CapabilitySpec> = library
        .query(
            Some(CapabilityDomain::Ui),
            Some(CapabilityKind::Component),
            None,
        )
        .into_iter()
        .filter(|spec| {
            req.role
                .as_ref()
                .is_none_or(|r| spec.role.as_deref() == Some(r.as_str()))
        })
        .filter(|spec| {
            req.required_capabilities
                .iter()
                .all(|cap| spec.provides.iter().any(|p| p == cap))
        })
        .collect();

    for spec in &candidates {
        if let Some(impl_match) = spec
            .implementations
            .iter()
            .find(|i| i.toolkit == req.target_toolkit)
        {
            let deps = library
                .resolve_dependencies(&spec.id)
                .map_err(|err| CapabilityGap {
                    target_name: req.target_name.clone(),
                    missing_capabilities: vec![],
                    reason: format!("Dependency resolution failed for '{}': {err}", spec.id),
                })?;

            return Ok(CompiledUiPlan {
                target_name: req.target_name.clone(),
                matched_capability: spec.id.clone(),
                resolved_dependencies: deps,
                implementation: impl_match.clone(),
                evidence: EvidenceClaim {
                    claim: format!("compile.{}", req.target_name),
                    status: EvidenceStatus::Derived,
                    confidence: Some(1.0),
                    evidence: vec![EvidenceRecord {
                        kind: EvidenceSourceKind::SourceDefinition,
                        asset_digest: spec.content_sha256().ok(),
                        bounds: None,
                        detector: Some("doofus-ucm::compiler".into()),
                        detector_version: Some(env!("CARGO_PKG_VERSION").into()),
                        license: Some("MIT".into()),
                        detail: format!(
                            "Matched '{}' for toolkit '{}'",
                            spec.id, req.target_toolkit
                        ),
                    }],
                },
            });
        }
    }

    let reason = if candidates.is_empty() {
        "No registered UI component satisfies the requested role and capabilities.".to_owned()
    } else {
        format!(
            "Matching component(s) found, but none provide an implementation for toolkit '{}'.",
            req.target_toolkit
        )
    };

    Err(CapabilityGap {
        target_name: req.target_name.clone(),
        missing_capabilities: req.required_capabilities.clone(),
        reason,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CapabilityContracts, CapabilityImplementation, UCM_SCHEMA_VERSION};

    #[test]
    fn compiler_resolves_registered_component_and_reports_toolkit_gap() {
        let mut lib = CapabilityLibrary::new();
        lib.register(CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.tab".into(),
            version: "1.0.0".into(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Docking Tab".into(),
            role: Some("tab".into()),
            provides: vec!["ui.tab.activate".into(), "ui.tab.close".into()],
            requires: vec![],
            implementations: vec![CapabilityImplementation {
                toolkit: "egui".into(),
                provider: "doofusdock-render-egui".into(),
                symbol: Some("tabs::tab_strip".into()),
                deterministic: true,
            }],
            contracts: CapabilityContracts::default(),
            evidence: vec![],
            provenance: None,
        })
        .unwrap();

        let plan = compile_ui_requirement(
            &lib,
            &UiRequirement {
                target_name: "project_tab".into(),
                role: Some("tab".into()),
                required_capabilities: vec!["ui.tab.activate".into()],
                target_toolkit: "egui".into(),
            },
        )
        .unwrap();
        assert_eq!(plan.matched_capability, "ui.docking.tab");
        assert_eq!(plan.evidence.status, EvidenceStatus::Derived);

        let gap = compile_ui_requirement(
            &lib,
            &UiRequirement {
                target_name: "project_tab".into(),
                role: Some("tab".into()),
                required_capabilities: vec!["ui.tab.activate".into()],
                target_toolkit: "qt".into(),
            },
        )
        .unwrap_err();
        assert!(gap.reason.contains("qt"));
    }
}
