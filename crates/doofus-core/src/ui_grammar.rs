//! Compare resolved UI observations against explicitly declared, revision-pinned rules.
//! Source extraction and interaction testing remain the responsibility of the caller.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiRule {
    pub id: String,
    pub source: String,
    pub revision: String,
    pub slot: String,
    pub property: String,
    pub expected: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiObservation {
    pub slot: String,
    pub property: String,
    pub value: String,
}

/// Missing observations stay unknown. Rules must belong to the requested revision.
pub fn inspect(
    revision: &str,
    rules: &[UiRule],
    observations: &[UiObservation],
) -> Result<Value, &'static str> {
    if revision.trim().is_empty() || rules.len() > 4096 || observations.len() > 4096 {
        return Err("a revision and bounded rule and observation lists are required");
    }
    let mut ids = BTreeSet::new();
    let mut findings = Vec::new();
    for rule in rules {
        if [
            &rule.id,
            &rule.source,
            &rule.revision,
            &rule.slot,
            &rule.property,
            &rule.expected,
        ]
        .iter()
        .any(|s| s.trim().is_empty())
            || !ids.insert(&rule.id)
        {
            return Err("UI rules require unique IDs and complete source references");
        }
        let matching: Vec<_> = observations
            .iter()
            .filter(|o| o.slot == rule.slot && o.property == rule.property)
            .collect();
        let state = if rule.revision != revision || matching.len() != 1 {
            "unknown"
        } else if matching[0].value == rule.expected {
            "pass"
        } else {
            "drift"
        };
        findings.push(json!({"rule_id":rule.id,"source":rule.source,"state":state}));
    }
    Ok(json!({"findings":findings,"interaction_verified":false}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_drift_from_unknown_and_never_verifies_interaction() {
        let rule = UiRule {
            id: "title.role".into(),
            source: "theme/chrome".into(),
            revision: "rev1".into(),
            slot: "titlebar".into(),
            property: "color_role".into(),
            expected: "chrome.action".into(),
        };
        let observation = UiObservation {
            slot: "titlebar".into(),
            property: "color_role".into(),
            value: "raw".into(),
        };
        assert_eq!(
            inspect("rev1", &[rule.clone()], &[observation.clone()]).unwrap()["findings"][0]["state"],
            "drift"
        );
        assert_eq!(
            inspect("rev2", &[rule.clone()], &[observation]).unwrap()["findings"][0]["state"],
            "unknown"
        );
        let result = inspect("rev1", &[rule.clone()], &[]).unwrap();
        assert_eq!(result["findings"][0]["state"], "unknown");
        assert_eq!(result["interaction_verified"], false);
        assert!(inspect("rev1", &[rule.clone(), rule], &[]).is_err());
    }
}
