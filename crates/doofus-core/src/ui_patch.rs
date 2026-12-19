//! Portable declarations and structural validation for reviewable UI changes.
//! Hosts validate renderer capabilities, ownership and permissions before applying.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_panel_width_px: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<UiPatchAccent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_rail_visible: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_panel_visible: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiPatchAccent {
    Theme,
    Mono,
    Green,
    Cyan,
    Nous,
    Violet,
    Red,
    Orange,
}

impl UiPatchAccent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Mono => "mono",
            Self::Green => "green",
            Self::Cyan => "cyan",
            Self::Nous => "nous",
            Self::Violet => "violet",
            Self::Red => "red",
            Self::Orange => "orange",
        }
    }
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
        self.parameters.validate()
    }
}

impl UiPatchParameters {
    pub fn validate(&self) -> Result<(), String> {
        if !(2..=24).contains(&self.compact_spacing_px) {
            return Err("Compact spacing must be between 2 and 24 px".into());
        }
        if self.widget_radius_px > 16 {
            return Err("Widget radius must be between 0 and 16 px".into());
        }
        if self
            .task_panel_width_px
            .is_some_and(|width| !(220..=480).contains(&width))
        {
            return Err("Task panel width must be between 220 and 480 px".into());
        }
        Ok(())
    }
}

/// Describe a proposal against a supplied revision without changing host state.
/// Omitted optional parameters retain the current value. Unknown defaults stay null.
pub fn inspect(
    proposal: &UiPatchProposal,
    current: Option<UiPatchParameters>,
    current_revision: u64,
    expected_revision: u64,
) -> Result<Value, String> {
    proposal.validate()?;
    if let Some(current) = current {
        current.validate()?;
    }
    if current_revision != expected_revision {
        return Err("UI patch revision changed; review the current state again".into());
    }
    let before = serde_json::to_value(current).map_err(|e| e.to_string())?;
    let proposed = serde_json::to_value(proposal.parameters).map_err(|e| e.to_string())?;
    let mut changes = Vec::new();
    if let Some(fields) = proposed.as_object() {
        for (field, value) in fields {
            let old = before.get(field).cloned().unwrap_or(Value::Null);
            if old != *value {
                changes.push(json!({"parameter": field, "before": old, "after": value}));
            }
        }
    }
    Ok(
        json!({"revision": current_revision, "changes": changes, "applied": false,
        "host_validation_required": true, "authorization_required": true}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proposal() -> UiPatchProposal {
        UiPatchProposal::parse_json(r#"{"schema_version":1,"title":"Compact chat","summary":"Reduce spacing.","parameters":{"compact_spacing_px":4,"widget_radius_px":6,"task_panel_visible":false}}"#).unwrap()
    }

    #[test]
    fn inspection_preserves_omitted_fields_and_rejects_stale_revisions() {
        let mut current = proposal().parameters;
        current.compact_spacing_px = 8;
        current.task_panel_visible = Some(true);
        current.task_panel_width_px = Some(340);
        let mut proposed = proposal();
        proposed.parameters.task_panel_visible = None;
        let result = inspect(&proposed, Some(current), 7, 7).unwrap();
        assert_eq!(
            result["changes"],
            json!([{"parameter":"compact_spacing_px","before":8,"after":4}])
        );
        assert_eq!(result["applied"], false);
        assert!(inspect(&proposed, Some(current), 8, 7).is_err());
        current.compact_spacing_px = 1;
        assert!(inspect(&proposed, Some(current), 7, 7).is_err());
    }

    #[test]
    fn rejects_unknown_fields_bounds_and_oversized_proposals() {
        let mut proposed = proposal();
        proposed.parameters.compact_spacing_px = 1;
        assert!(proposed.validate().is_err());
        proposed.parameters.compact_spacing_px = 4;
        proposed.parameters.task_panel_width_px = Some(481);
        assert!(proposed.validate().is_err());
        let raw = r#"{"schema_version":1,"title":"Test","summary":"Test","parameters":{"compact_spacing_px":4,"widget_radius_px":6,"command":"run"}}"#;
        assert!(UiPatchProposal::parse_json(raw).is_err());
        assert!(UiPatchProposal::parse_json(&" ".repeat(MAX_UI_PATCH_BYTES + 1)).is_err());
    }
}
