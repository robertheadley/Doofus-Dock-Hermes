use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use doofus_core::ui_patch::{UiPatchAccent, UiPatchParameters, UiPatchProposal};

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub redo_revision: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiPatchPreview {
    pub proposal_id: String,
    pub source_key: String,
    pub proposal: UiPatchProposal,
    pub expected_revision: u64,
}

/// Exact live conversation owner required when an agent asks the host to stage
/// a UI patch. The host validates every field against its active Gateway view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiPatchOwner {
    pub connection_id: String,
    pub profile: Option<String>,
    pub stored_session_id: String,
    pub runtime_session_id: String,
}

impl UiPatchOwner {
    pub fn validate(&self) -> Result<(), String> {
        if self.connection_id.is_empty()
            || self.connection_id.len() > 512
            || self.connection_id.chars().any(char::is_control)
        {
            return Err("UI patch connection owner is invalid".into());
        }
        if self.profile.as_ref().is_some_and(|profile| {
            profile.is_empty() || profile.len() > 128 || profile.chars().any(char::is_control)
        }) {
            return Err("UI patch profile owner is invalid".into());
        }
        for (name, value) in [
            ("stored session", &self.stored_session_id),
            ("runtime session", &self.runtime_session_id),
        ] {
            if value.is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
                return Err(format!("UI patch {name} owner is invalid"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentUiPatchProposal {
    pub owner: UiPatchOwner,
    pub proposal: UiPatchProposal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiPatchCardAction {
    Preview,
    Apply,
    Cancel,
    Rollback,
    Redo,
}

/// Prepare the existing chat composer for a reviewable appearance change.
/// The response is still parsed and validated independently before any preview.
pub fn workspace_edit_prompt(
    request: &str,
    current: Option<UiPatchParameters>,
    revision: u64,
) -> Result<String, String> {
    let request = request.trim();
    if request.is_empty() || request.len() > 2048 {
        return Err("Workspace edit request must be between 1 and 2048 bytes".into());
    }
    if request
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\r' && c != '\t')
    {
        return Err("Workspace edit request contains unsupported control characters".into());
    }
    let current = serde_json::to_string(&current)
        .map_err(|error| format!("Encode current appearance: {error}"))?;
    Ok(format!(
        "Prepare a workspace appearance edit for this request:\n{request}\n\n\
         Current saved appearance at UI revision {revision}: {current}\n\
         Return one fenced doofus-ui-patch-json block with a JSON object containing \
         schema_version (1), title (1 to 96 printable characters), summary (1 to 320 printable characters), \
         and parameters. Parameters require compact_spacing_px (integer 2 to 24) and widget_radius_px \
         (integer 0 to 16). Optional parameters are task_panel_width_px (integer 220 to 480), \
         accent (theme, mono, green, cyan, nous, violet, red or orange), activity_rail_visible \
         (boolean) and task_panel_visible (boolean). Omit optional parameters that should stay unchanged. \
         Use the current saved values for required parameters that are unchanged, or 8 and 6 when \
         no saved appearance is present. The host will validate the proposal and show Preview, Apply \
         and Cancel for user review. Do not claim the edit has been applied."
    ))
}

/// Apply host theme constraints after portable structural validation.
pub fn validate_for_host(proposal: &UiPatchProposal) -> Result<(), String> {
    proposal.validate()?;
    if let Some(accent) = proposal.parameters.accent {
        crate::workbench_theme::resolve_accent_pick(accent.as_str())?;
    }
    Ok(())
}

pub fn parse_for_host(raw: &str) -> Result<UiPatchProposal, String> {
    let proposal = UiPatchProposal::parse_json(raw)?;
    validate_for_host(&proposal)?;
    Ok(proposal)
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
        let proposal = parse_for_host(VALID).unwrap();
        assert_eq!(proposal.parameters.compact_spacing_px, 4);
        assert_eq!(proposal.parameters.widget_radius_px, 6);
        assert_eq!(proposal.parameters.task_panel_width_px, None);
        assert_eq!(proposal.parameters.accent, None);
        assert_eq!(proposal.parameters.activity_rail_visible, None);
        assert_eq!(proposal.parameters.task_panel_visible, None);
    }

    #[test]
    fn rejects_unknown_fields_and_out_of_range_parameters() {
        let unknown = VALID.replace(
            "\"schema_version\": 1,",
            "\"schema_version\": 1, \"command\": \"shell\",",
        );
        assert!(parse_for_host(&unknown).is_err());

        let wide_spacing = VALID.replace("\"compact_spacing_px\": 4", "\"compact_spacing_px\": 25");
        assert!(parse_for_host(&wide_spacing).is_err());

        let large_radius = VALID.replace("\"widget_radius_px\": 6", "\"widget_radius_px\": 255");
        assert!(parse_for_host(&large_radius).is_err());

        let wide_panel = VALID.replace(
            "\"widget_radius_px\": 6",
            "\"widget_radius_px\": 6, \"task_panel_width_px\": 481",
        );
        assert!(parse_for_host(&wide_panel).is_err());

        let valid_panel = VALID.replace(
            "\"widget_radius_px\": 6",
            "\"widget_radius_px\": 6, \"task_panel_width_px\": 340",
        );
        assert_eq!(
            parse_for_host(&valid_panel)
                .unwrap()
                .parameters
                .task_panel_width_px,
            Some(340)
        );

        let invalid_accent = VALID.replace(
            "\"widget_radius_px\": 6",
            "\"widget_radius_px\": 6, \"accent\": \"pink\"",
        );
        assert!(parse_for_host(&invalid_accent).is_err());

        let valid_accent = VALID.replace(
            "\"widget_radius_px\": 6",
            "\"widget_radius_px\": 6, \"accent\": \"cyan\"",
        );
        assert_eq!(
            parse_for_host(&valid_accent).unwrap().parameters.accent,
            Some(UiPatchAccent::Cyan)
        );

        let hidden_rail = VALID.replace(
            "\"widget_radius_px\": 6",
            "\"widget_radius_px\": 6, \"activity_rail_visible\": false",
        );
        assert_eq!(
            parse_for_host(&hidden_rail)
                .unwrap()
                .parameters
                .activity_rail_visible,
            Some(false)
        );
        let hidden_task_panel = VALID.replace(
            "\"widget_radius_px\": 6",
            "\"widget_radius_px\": 6, \"task_panel_visible\": false",
        );
        assert_eq!(
            parse_for_host(&hidden_task_panel)
                .unwrap()
                .parameters
                .task_panel_visible,
            Some(false)
        );
    }

    #[test]
    fn proposal_identity_is_stable_and_owner_scoped() {
        let proposal = parse_for_host(VALID).unwrap();
        assert_eq!(
            proposal_id("profile/session/message", &proposal),
            proposal_id("profile/session/message", &proposal)
        );
        assert_ne!(
            proposal_id("profile-a/session/message", &proposal),
            proposal_id("profile-b/session/message", &proposal)
        );
    }

    #[test]
    fn old_ui_patch_preferences_load_without_task_panel_width_or_accent() {
        let preferences: UiPatchPreferences = serde_json::from_value(serde_json::json!({
            "revision": 2,
            "current": {"compact_spacing_px": 4, "widget_radius_px": 6},
            "last_receipt": null
        }))
        .unwrap();
        assert_eq!(
            preferences
                .current
                .and_then(|value| value.task_panel_width_px),
            None
        );
        assert_eq!(preferences.current.and_then(|value| value.accent), None);
        assert_eq!(
            preferences
                .current
                .and_then(|value| value.activity_rail_visible),
            None
        );
        assert_eq!(
            preferences
                .current
                .and_then(|value| value.task_panel_visible),
            None
        );
    }

    #[test]
    fn legacy_ui_patch_receipts_default_to_no_redo_revision() {
        let receipt: UiPatchReceipt = serde_json::from_value(serde_json::json!({
            "proposal_id": "ab".repeat(32),
            "title": "Compact chat",
            "before": null,
            "after": {"compact_spacing_px": 4, "widget_radius_px": 6},
            "applied_revision": 1,
            "rollback_revision": 2
        }))
        .unwrap();
        assert_eq!(receipt.rollback_revision, Some(2));
        assert_eq!(receipt.redo_revision, None);
    }

    #[test]
    fn ui_patch_owner_requires_bounded_exact_session_identity() {
        let owner = UiPatchOwner {
            connection_id: "gateway-a".into(),
            profile: Some("work".into()),
            stored_session_id: "stored-1".into(),
            runtime_session_id: "runtime-1".into(),
        };
        assert!(owner.validate().is_ok());

        let mut invalid = owner.clone();
        invalid.profile = Some("bad\nprofile".into());
        assert!(invalid.validate().is_err());

        let mut invalid = owner;
        invalid.runtime_session_id = "x".repeat(513);
        assert!(invalid.validate().is_err());
    }
}
