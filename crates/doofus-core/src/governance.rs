//! Pure contract checks. Results are observations and never execution grants.
use crate::planning::dependency_schedule;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TaskContract {
    pub task_id: String,
    pub revision: u64,
    pub requirements: Vec<RequirementContract>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RequirementContract {
    pub id: String,
    pub text: String,
    pub verification: String,
    pub mandatory: bool,
}

/// A projection of an authoritative audit. The caller must authenticate its source.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AuditProjection {
    pub status: String,
    pub stale: bool,
    pub verified: bool,
}

/// Check whether a supplied audit is internally consistent with a final claim.
/// This cannot verify the audit's origin or replace the authoritative audit.
pub fn inspect_final_claim(audit: &AuditProjection) -> Value {
    let mut issues = Vec::new();
    if audit.stale {
        issues.push("audit is stale");
    }
    if !audit.verified {
        issues.push("audit does not verify completion");
    }
    if !matches!(
        audit.status.as_str(),
        "verified" | "fully_verified" | "complete"
    ) {
        issues.push("audit status does not indicate verification");
    }
    json!({"eligible":issues.is_empty(), "issues":issues, "authority_verified":false})
}

/// Check plan structure and attribution against the supplied canonical contract.
/// The caller remains responsible for authenticating the contract and recording evidence.
pub fn inspect_plan(contract: &TaskContract, plan: &Value) -> Value {
    let mut issues = Vec::new();
    let mut ids = BTreeSet::new();
    if contract.task_id.trim().is_empty() || contract.revision == 0 {
        issues.push("task identity and revision are required".to_owned());
    }
    for req in &contract.requirements {
        if req.id.trim().is_empty()
            || req.text.trim().is_empty()
            || req.verification.trim().is_empty()
            || !ids.insert(req.id.as_str())
        {
            issues.push(format!("invalid or duplicate requirement: {}", req.id));
        }
    }
    if !contract.requirements.iter().any(|r| r.mandatory) {
        issues.push("at least one mandatory requirement is required".into());
    }
    let schedule = dependency_schedule(plan, &json!([]));
    if schedule["ok"] != true {
        issues.push(
            schedule["reason"]
                .as_str()
                .unwrap_or("invalid dependency graph")
                .into(),
        );
    }
    let required = contract
        .requirements
        .iter()
        .filter(|r| r.mandatory)
        .map(|r| r.id.clone())
        .collect::<Vec<_>>();
    let known = ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    issues.extend(inspect_plan_coverage(&required, &known, plan));
    json!({"valid": issues.is_empty(), "issues": issues, "schedule": schedule,
        "task_id": contract.task_id, "contract_revision": contract.revision})
}

/// Check coverage against the caller's canonical current requirement IDs.
/// The caller supplies the classification and authenticates the ledger source.
pub fn inspect_plan_coverage(required: &[String], known: &[String], plan: &Value) -> Vec<String> {
    let mut issues = Vec::new();
    let ids: BTreeSet<&str> = known.iter().map(String::as_str).collect();
    if required.is_empty()
        || ids.len() != known.len()
        || known.iter().any(|id| id.trim().is_empty())
        || required.iter().any(|id| !ids.contains(id.as_str()))
    {
        issues.push("current requirement identities are incomplete or duplicated".into());
    }
    let mut covered = BTreeSet::new();
    if let Some(steps) = plan["steps"].as_array() {
        if steps.is_empty() {
            issues.push("plan has no steps".into());
        }
        for step in steps {
            if let Some(refs) = step["requirements"].as_array() {
                for reference in refs {
                    match reference.as_str() {
                        Some(id) if ids.contains(id) => {
                            covered.insert(id);
                        }
                        Some(id) => issues.push(format!("unknown requirement: {id}")),
                        None => issues.push("requirement reference must be a string".into()),
                    }
                }
            } else {
                issues.push("step requirements must be an array".into());
            }
        }
    } else {
        issues.push("plan steps must be an array".into());
    }
    for id in required {
        if !covered.contains(id.as_str()) {
            issues.push(format!("uncovered mandatory requirement: {id}"));
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract() -> TaskContract {
        TaskContract {
            task_id: "task".into(),
            revision: 1,
            requirements: vec![RequirementContract {
                id: "R1".into(),
                text: "Build".into(),
                verification: "cargo test".into(),
                mandatory: true,
            }],
        }
    }

    #[test]
    fn requires_coverage_and_rejects_unknown_dependencies() {
        let good = json!({"steps":[{"id":"s","requirements":["R1"],"depends_on":[]}]});
        assert_eq!(inspect_plan(&contract(), &good)["valid"], true);
        let bad = json!({"steps":[{"id":"s","requirements":["R2"],"depends_on":["missing"]}]});
        let result = inspect_plan(&contract(), &bad);
        assert_eq!(result["valid"], false);
        assert_eq!(result["issues"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn coverage_rejects_missing_unknown_and_duplicate_identities() {
        let ids = vec!["R1".to_owned(), "R2".to_owned()];
        let good = json!({"steps":[{"requirements":["R1","R2"]}]});
        assert!(inspect_plan_coverage(&ids, &ids, &good).is_empty());
        let bad = json!({"steps":[{"requirements":["R1","other"]},{}]});
        let issues = inspect_plan_coverage(&ids, &ids, &bad);
        assert!(issues.iter().any(|s| s.contains("unknown requirement")));
        assert!(
            issues
                .iter()
                .any(|s| s.contains("uncovered mandatory requirement: R2"))
        );
        assert!(issues.iter().any(|s| s.contains("must be an array")));
        assert!(!inspect_plan_coverage(&[], &[], &good).is_empty());
        assert!(!inspect_plan_coverage(&ids, &[ids[0].clone(), ids[0].clone()], &good).is_empty());
    }

    #[test]
    fn final_claim_requires_consistent_current_audit() {
        for audit in [
            AuditProjection {
                status: "verified".into(),
                stale: true,
                verified: true,
            },
            AuditProjection {
                status: "partial".into(),
                stale: false,
                verified: true,
            },
            AuditProjection {
                status: "verified".into(),
                stale: false,
                verified: false,
            },
        ] {
            assert_eq!(inspect_final_claim(&audit)["eligible"], false);
        }
        let good = AuditProjection {
            status: "verified".into(),
            stale: false,
            verified: true,
        };
        assert_eq!(inspect_final_claim(&good)["eligible"], true);
        assert_eq!(inspect_final_claim(&good)["authority_verified"], false);
    }
}
