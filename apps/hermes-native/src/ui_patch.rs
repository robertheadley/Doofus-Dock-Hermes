use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAX_UI_PATCH_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiPatchProposal {
    pub schema_version: u8,
    pub title: String,
    pub summary: String,
    pub parameters: UiPatchParameters,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiPatchParameters {
    pub compact_spacing_px: u8,
    pub widget_radius_px: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiPatchPreferences {
    pub revision: u64,
    pub current: Option<UiPatchParameters>,
    pub last_receipt: Option<UiPatchReceipt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiPatchReceipt {
    pub proposal_id: String,
    pub title: String,
    pub before: Option<UiPatchParameters>,
    pub after: UiPatchParameters,
    pub applied_revision: u64,
    pub rollback_revision: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiPatchPreview {
    pub proposal_id: String,
    pub source_key: String,
    pub proposal: UiPatchProposal,
    pub expected_revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiPatchCardAction {
    Preview,
    Apply,
    Cancel,
    Rollback,
}

impl UiPatchProposal {
    pub fn parse_json(raw: &str) -> Result<Self, String> {
        if raw.len() > MAX_UI_PATCH_BYTES {
            return Err(format!(
                "UI patch proposal exceeds the {MAX_UI_PATCH_BYTES} byte limit"
            ));
        }
        let proposal: Self = serde_json::from_str(raw)
            .map_err(|error| format!("Invalid UI patch proposal: {error}"))?;
        proposal.validate()?;
        Ok(proposal)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != 1 {
            return Err("Unsupported UI patch schema version".into());
        }
        if self.title.trim().is_empty()
            || self.title.chars().count() > 96
            || self.title.chars().any(char::is_control)
        {
            return Err("UI patch title must be 1–96 printable characters".into());
        }
        if self.summary.trim().is_empty()
            || self.summary.chars().count() > 320
            || self.summary.chars().any(char::is_control)
        {
            return Err("UI patch summary must be 1–320 printable characters".into());
        }
        if !(2..=24).contains(&self.parameters.compact_spacing_px) {
            return Err("Compact spacing must be between 2 and 24 px".into());
        }
        if self.parameters.widget_radius_px > 16 {
            return Err("Widget radius must be between 0 and 16 px".into());
        }
        Ok(())
    }
}

pub fn proposal_id(source_key: &str, proposal: &UiPatchProposal) -> String {
    let mut digest = Sha256::new();
    digest.update(source_key.as_bytes());
    digest.update([0]);
    if let Ok(encoded) = serde_json::to_vec(proposal) {
        digest.update(encoded);
    }
    format!("{:x}", digest.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID: &str = r#"{
        "schema_version": 1,
        "title": "Compact chat",
        "summary": "Reduce gaps and round progress controls.",
        "parameters": {
            "compact_spacing_px": 4,
            "widget_radius_px": 6
        }
    }"#;

    #[test]
    fn parses_bounded_typed_appearance_proposals() {
        let proposal = UiPatchProposal::parse_json(VALID).unwrap();
        assert_eq!(proposal.parameters.compact_spacing_px, 4);
        assert_eq!(proposal.parameters.widget_radius_px, 6);
    }

    #[test]
    fn rejects_unknown_fields_and_out_of_range_parameters() {
        let unknown = VALID.replace(
            "\"schema_version\": 1,",
            "\"schema_version\": 1, \"command\": \"shell\",",
        );
        assert!(UiPatchProposal::parse_json(&unknown).is_err());

        let wide_spacing = VALID.replace("\"compact_spacing_px\": 4", "\"compact_spacing_px\": 25");
        assert!(UiPatchProposal::parse_json(&wide_spacing).is_err());

        let large_radius = VALID.replace("\"widget_radius_px\": 6", "\"widget_radius_px\": 255");
        assert!(UiPatchProposal::parse_json(&large_radius).is_err());
    }

    #[test]
    fn proposal_identity_is_stable_and_owner_scoped() {
        let proposal = UiPatchProposal::parse_json(VALID).unwrap();
        assert_eq!(
            proposal_id("profile/session/message", &proposal),
            proposal_id("profile/session/message", &proposal)
        );
        assert_ne!(
            proposal_id("profile-a/session/message", &proposal),
            proposal_id("profile-b/session/message", &proposal)
        );
    }
}
