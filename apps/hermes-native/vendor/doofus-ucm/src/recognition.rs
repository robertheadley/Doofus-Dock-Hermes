//! Optional screenshot / external detector recognition adapter (P9).
//!
//! External detectors (OmniParser, OCR, VLMs) are treated as untrusted inputs.
//! Every recognized candidate enters `EvidenceLedger` as `Recognized` or
//! `Inferred`, never as `Verified`.

use crate::{
    CapabilityDomain, CapabilityKind, CapabilityLibrary, EvidenceClaim, EvidenceLedger,
    EvidenceRecord, EvidenceSourceKind, EvidenceStatus,
};
use serde::{Deserialize, Serialize};

/// Untrusted detection candidate from a screenshot parser or OCR engine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognitionCandidate {
    pub region_id: String,
    pub screenshot_sha256: String,
    pub bounds: [f64; 4],
    pub detected_role: String,
    #[serde(default)]
    pub label: String,
    pub confidence: f64,
    pub detector: String,
    pub detector_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

/// Result of matching a `RecognitionCandidate` against `CapabilityLibrary`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecognizedComponentMatch {
    pub region_id: String,
    pub candidate_capability_ids: Vec<String>,
    pub claim: EvidenceClaim,
}

/// Map a screenshot detection candidate to matching UCM UI components and
/// record a quarantined `Recognized` claim in `ledger`.
pub fn ingest_recognition_candidate(
    library: &CapabilityLibrary,
    ledger: &mut EvidenceLedger,
    candidate: &RecognitionCandidate,
) -> Result<RecognizedComponentMatch, String> {
    if candidate.region_id.trim().is_empty()
        || candidate.screenshot_sha256.len() != 64
        || !candidate.confidence.is_finite()
        || !(0.0..=1.0).contains(&candidate.confidence)
    {
        return Err("Invalid RecognitionCandidate fields or confidence.".into());
    }

    let matches: Vec<String> = library
        .query(
            Some(CapabilityDomain::Ui),
            Some(CapabilityKind::Component),
            None,
        )
        .into_iter()
        .filter(|spec| spec.role.as_deref() == Some(candidate.detected_role.as_str()))
        .map(|spec| spec.id.clone())
        .collect();

    let claim = EvidenceClaim {
        claim: format!("recognized.{}", candidate.region_id),
        status: EvidenceStatus::Recognized,
        confidence: Some(candidate.confidence),
        evidence: vec![EvidenceRecord {
            kind: EvidenceSourceKind::ScreenshotRegion,
            asset_digest: Some(candidate.screenshot_sha256.clone()),
            bounds: Some(candidate.bounds),
            detector: Some(candidate.detector.clone()),
            detector_version: Some(candidate.detector_version.clone()),
            license: candidate.license.clone(),
            detail: format!("role={} label={}", candidate.detected_role, candidate.label),
        }],
    };
    ledger.record(claim.clone())?;

    Ok(RecognizedComponentMatch {
        region_id: candidate.region_id.clone(),
        candidate_capability_ids: matches,
        claim,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CapabilityContracts, CapabilitySpec, UCM_SCHEMA_VERSION, sha256_hex};

    #[test]
    fn recognition_quarantines_claims_as_recognized() {
        let mut lib = CapabilityLibrary::new();
        lib.register(CapabilitySpec {
            schema_version: UCM_SCHEMA_VERSION,
            id: "ui.docking.tab".into(),
            version: "1.0.0".into(),
            domain: CapabilityDomain::Ui,
            kind: CapabilityKind::Component,
            name: "Docking Tab".into(),
            role: Some("tab".into()),
            provides: vec![],
            requires: vec![],
            implementations: vec![],
            contracts: CapabilityContracts::default(),
            evidence: vec![],
            provenance: None,
        })
        .unwrap();
        let mut ledger = EvidenceLedger::default();
        let matched = ingest_recognition_candidate(
            &lib,
            &mut ledger,
            &RecognitionCandidate {
                region_id: "tab_0".into(),
                screenshot_sha256: sha256_hex(b"dummy-png"),
                bounds: [10.0, 10.0, 100.0, 28.0],
                detected_role: "tab".into(),
                label: "Project A".into(),
                confidence: 0.88,
                detector: "omniparser-v2".into(),
                detector_version: "2026.07".into(),
                license: Some("MIT".into()),
            },
        )
        .unwrap();
        assert_eq!(matched.candidate_capability_ids, vec!["ui.docking.tab"]);
        assert_eq!(
            ledger.status_of("recognized.tab_0"),
            EvidenceStatus::Recognized
        );
    }
}
