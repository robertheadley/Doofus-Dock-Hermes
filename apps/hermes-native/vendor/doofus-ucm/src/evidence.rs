//! Generalized epistemic evidence ledger for capability and UI claims.
//!
//! Separates *what* is claimed from *how* it was obtained (`Observed`, `Derived`,
//! `Recognized`, `Inferred`, `Declared`, `Verified`, `Unknown`). A probabilistic
//! recognition or inference can never silently promote itself to `Verified`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Epistemic classification of a claim or observation.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceStatus {
    /// Directly measurable from supplied pixels, bytes, or runtime tree.
    Observed,
    /// Deterministic calculation from observed inputs.
    Derived,
    /// Model or heuristic classifier interpretation with bounded confidence.
    Recognized,
    /// Plausible behavior hypothesized from partial signals, not directly observed.
    Inferred,
    /// Supplied by an authoritative component or API definition.
    Declared,
    /// Confirmed against an explicit validation procedure, test, or runtime trace.
    Verified,
    /// Insufficient supporting information.
    #[default]
    Unknown,
}

impl EvidenceStatus {
    /// Returns `true` when the status represents probabilistic or unconfirmed
    /// evidence that must not be treated as a verified contract.
    pub fn is_probabilistic_or_unconfirmed(self) -> bool {
        matches!(self, Self::Recognized | Self::Inferred | Self::Unknown)
    }

    /// Returns `true` only for `Verified`.
    pub fn is_verified(self) -> bool {
        matches!(self, Self::Verified)
    }
}

/// Origin category for an individual evidence artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceSourceKind {
    RuntimeTree,
    SourceDefinition,
    ImplementationTest,
    ScreenshotRegion,
    AccessibilityTree,
    StaticAnalyzer,
    OcrDetector,
    VisionModel,
    ExternalDeclaration,
}

/// Single traceable piece of evidence supporting a claim.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRecord {
    pub kind: EvidenceSourceKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[f64; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detector: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detector_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// A single capability or property claim with explicit epistemic status.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceClaim {
    pub claim: String,
    pub status: EvidenceStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    #[serde(default)]
    pub evidence: Vec<EvidenceRecord>,
}

impl EvidenceClaim {
    pub fn validate(&self) -> Result<(), String> {
        if self.claim.trim().is_empty() || self.claim.len() > 256 {
            return Err("Evidence claim identifier must be 1..=256 characters.".into());
        }
        if let Some(conf) = self.confidence
            && (!conf.is_finite() || !(0.0..=1.0).contains(&conf))
        {
            return Err(format!(
                "Evidence confidence for '{}' must be finite in 0.0..=1.0.",
                self.claim
            ));
        }
        if self.status == EvidenceStatus::Verified
            && !self.evidence.iter().any(|r| {
                matches!(
                    r.kind,
                    EvidenceSourceKind::ImplementationTest
                        | EvidenceSourceKind::RuntimeTree
                        | EvidenceSourceKind::SourceDefinition
                        | EvidenceSourceKind::AccessibilityTree
                        | EvidenceSourceKind::StaticAnalyzer
                )
            })
        {
            return Err(format!(
                "Verified claim '{}' requires at least one deterministic or runtime verification record (cannot be Verified from recognition/inference alone).",
                self.claim
            ));
        }
        Ok(())
    }
}

/// Bounded collection of evidence claims keyed by claim identifier.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceLedger {
    pub claims: BTreeMap<String, EvidenceClaim>,
}

impl EvidenceLedger {
    pub fn record(&mut self, claim: EvidenceClaim) -> Result<(), String> {
        claim.validate()?;
        if let Some(existing) = self.claims.get(&claim.claim) {
            // Never allow a probabilistic/unconfirmed claim to overwrite a Verified claim.
            if existing.status == EvidenceStatus::Verified
                && claim.status.is_probabilistic_or_unconfirmed()
            {
                return Err(format!(
                    "Cannot downgrade verified claim '{}' with {:?} evidence.",
                    claim.claim, claim.status
                ));
            }
        }
        self.claims.insert(claim.claim.clone(), claim);
        Ok(())
    }

    pub fn status_of(&self, claim_id: &str) -> EvidenceStatus {
        self.claims
            .get(claim_id)
            .map_or(EvidenceStatus::Unknown, |c| c.status)
    }

    pub fn validate(&self) -> Result<(), String> {
        for (key, claim) in &self.claims {
            if key != &claim.claim {
                return Err(format!(
                    "Ledger key '{key}' does not match claim '{}'.",
                    claim.claim
                ));
            }
            claim.validate()?;
        }
        Ok(())
    }
}
