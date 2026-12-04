//! Opt-in completion blocker projection for committed provenance reports.
//!
//! Pure: no Git reads, policy inference, ledger changes, or task state writes.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const AUTHORITY: &str = "Attribution ledger (Software Provenance)";
const PROHIBITED: &str = "PR-PROV-001";
const REVIEW: &str = "PR-PROV-002";
const UNCOVERED: &str = "PR-PROV-COVERAGE";
const INVALID: &str = "PR-PROV-INVALID";
const UNRESOLVED: &str = "PR-OBL-001";
const MAX_SCOPES: usize = 256;
const MAX_REPORTS: usize = 4096;
const MAX_PATH_BYTES: usize = 4096;
const ROOT_SUBJECT: &str = "project:root";
const COMPONENT_PREFIX: &str = "component:";
const VENDORED_DIRS: &[&str] = &[
    "vendor",
    "vendored",
    "third_party",
    "thirdparty",
    "external",
    "third-party",
    "deps",
];

fn reserved_name(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or(segment)
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}

pub(crate) fn is_canonical_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= MAX_PATH_BYTES
        && !path
            .chars()
            .any(|c| c.is_control() || matches!(c, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*'))
        && path.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && !segment.ends_with(['.', ' '])
                && !reserved_name(segment)
        })
}

// The legacy collector treats these path segments as vendored scopes,
// including nested vendor directories. A root or enclosing app report
// does not establish coverage of the vendored subtree it happens to contain.
fn vendor_boundary(path: &str) -> Option<usize> {
    let mut start = 0;
    let mut boundary = None;
    for segment in path.split('/') {
        let end = start + segment.len();
        if VENDORED_DIRS
            .iter()
            .any(|name| segment.eq_ignore_ascii_case(name))
        {
            boundary = Some(end);
        }
        start = end + 1;
    }
    boundary
}

#[derive(Default)]
struct Blockers<'a> {
    rows: BTreeMap<(&'static str, &'a str, &'static str), Value>,
}

impl<'a> Blockers<'a> {
    fn add(
        &mut self,
        rule_id: &'static str,
        subject: &'a str,
        reason: &'static str,
        detail: Value,
    ) {
        self.rows.insert(
            (rule_id, subject, reason),
            json!({
                "rule_id": rule_id,
                "severity": "must",
                "subject": subject,
                "reason": reason,
                "authority": AUTHORITY,
                "detail": detail,
            }),
        );
    }

    fn finish(self) -> Value {
        let state = if self.rows.is_empty() {
            "passed"
        } else {
            "blocked"
        };
        json!({"gate_state": state, "blockers": self.rows.into_values().collect::<Vec<_>>()})
    }
}

fn mandatory_kind(value: &str) -> Option<&'static str> {
    Some(match value {
        "retain_license" => "retain_license",
        "retain_notice" => "retain_notice",
        "provide_attribution" => "provide_attribution",
        "provide_source" => "provide_source",
        "state_modifications" => "state_modifications",
        "review_required" => "review_required",
        _ => return None,
    })
}

struct Policy<'a> {
    outcome: &'a str,
    obligations: BTreeSet<&'static str>,
}

fn policy(value: &Value) -> Option<Policy<'_>> {
    let recommendation = value.get("policy_recommendation")?.as_object()?;
    let outcome = recommendation.get("outcome")?.as_str()?;
    let entries = recommendation.get("obligations")?.as_array()?;
    if !matches!(
        outcome,
        "allow" | "allow_with_obligations" | "review" | "block"
    ) || entries.len() > 6
    {
        return None;
    }
    let obligations: BTreeSet<_> = entries
        .iter()
        .map(|entry| mandatory_kind(entry.get("kind")?.as_str()?))
        .collect::<Option<_>>()?;
    if entries.len() != obligations.len()
        || (outcome == "allow" && !obligations.is_empty())
        || (outcome == "allow_with_obligations" && obligations.is_empty())
    {
        return None;
    }
    Some(Policy {
        outcome,
        obligations,
    })
}

fn apply<'a>(subject: &'a str, report: &Value, blockers: &mut Blockers<'a>) {
    let Some(policy) = policy(report) else {
        blockers.add(
            INVALID,
            subject,
            "scoped policy recommendation is missing or malformed",
            json!({"state": "invalid"}),
        );
        return;
    };
    match policy.outcome {
        "block" => blockers.add(
            PROHIBITED,
            subject,
            "scoped provenance is prohibited by policy",
            json!({"outcome": "block"}),
        ),
        "review" => blockers.add(
            REVIEW,
            subject,
            "scoped provenance needs explicit review",
            json!({"outcome": "review"}),
        ),
        _ => {}
    }
    for kind in policy.obligations {
        let reason = match kind {
            "retain_license" => "license retention is unresolved",
            "retain_notice" => "NOTICE retention is unresolved",
            "provide_attribution" => "attribution is unresolved",
            "provide_source" => "source provision is unresolved",
            "state_modifications" => "modification disclosure is unresolved",
            "review_required" => "required review is unresolved",
            _ => unreachable!("validated obligation kind"),
        };
        // A report is a recommendation, not a receipt proving an obligation
        // has been met. Do not trust arbitrary state/waiver fields.
        blockers.add(
            UNRESOLVED,
            subject,
            reason,
            json!({"kind": kind, "state": "unresolved"}),
        );
    }
}

/// Map exact repository-relative paths to root and segment-related components,
/// and report blockers without mutating task state. Empty/uncovered scopes are
/// explicitly blocked because this check is opt-in rather than advisory.
pub fn check(scopes: &[String], reports: &BTreeMap<String, Value>) -> Result<Value, &'static str> {
    if scopes.len() > MAX_SCOPES || reports.len() > MAX_REPORTS {
        return Err("provenance gate input exceeds its scope or report limit");
    }
    let mut unique_scopes = BTreeSet::new();
    for path in scopes {
        if !is_canonical_path(path) {
            return Err("invalid repository-relative provenance gate scope");
        }
        unique_scopes.insert(path.as_str());
    }
    let mut blockers = Blockers::default();
    if unique_scopes.is_empty() {
        blockers.add(
            UNCOVERED,
            "",
            "no repository scope was supplied",
            json!({"state": "empty_scope"}),
        );
        return Ok(blockers.finish());
    }

    let mut components = BTreeMap::new();
    for (subject, report) in reports {
        if subject == ROOT_SUBJECT {
            continue;
        }
        let path = subject
            .strip_prefix(COMPONENT_PREFIX)
            .filter(|path| is_canonical_path(path))
            .ok_or("invalid canonical provenance subject ID")?;
        components.insert(path, (subject.as_str(), report));
    }

    let root = reports.get(ROOT_SUBJECT);
    let mut selected = BTreeMap::new();
    if let Some(report) = root {
        selected.insert(ROOT_SUBJECT, report);
    }
    for path in unique_scopes {
        let vendor = vendor_boundary(path);
        let mut covered = vendor.is_none() && root.is_some();
        for ancestor in path
            .match_indices('/')
            .map(|(offset, _)| &path[..offset])
            .chain(std::iter::once(path))
        {
            if let Some(&(subject, report)) = components.get(ancestor) {
                selected.insert(subject, report);
                covered |= vendor.is_none_or(|boundary| ancestor.len() > boundary);
            }
        }
        // A directory-level scope also touches its descendants. An exact path
        // and slash boundary are both required: vendor/a is not vendor/ab.
        let prefix = format!("{path}/");
        for (&candidate, &(subject, report)) in components.range(prefix.as_str()..) {
            if !candidate.starts_with(&prefix) {
                break;
            }
            selected.insert(subject, report);
            covered = true;
        }
        if !covered {
            let reason = if vendor.is_some() {
                "no committed component report covers this vendored scope"
            } else {
                "no committed attribution report covers this scope"
            };
            blockers.add(UNCOVERED, path, reason, json!({"state": "uncovered"}));
        }
    }
    for (subject, report) in selected {
        apply(subject, report, &mut blockers);
    }
    Ok(blockers.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(outcome: &str, obligations: Vec<Value>) -> Value {
        json!({ "policy_recommendation": { "outcome": outcome, "obligations": obligations } })
    }

    fn inputs(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    fn reports(items: &[(&str, Value)]) -> BTreeMap<String, Value> {
        items
            .iter()
            .map(|(key, value)| ((*key).to_owned(), value.clone()))
            .collect()
    }

    #[test]
    fn scope_is_segment_bounded_and_ignores_unrelated_blocks() {
        let records = reports(&[
            ("component:vendor/a", report("block", vec![])),
            ("component:vendor/ab", report("allow", vec![])),
            ("component:vendor/c", json!({})),
        ]);
        let pass = check(&inputs(&["vendor/ab/code.rs"]), &records).unwrap();
        assert_eq!(pass, json!({"gate_state":"passed","blockers":[]}));
        for path in ["vendor/a", "vendor/a/src/code.rs", "vendor"] {
            let blocked = check(&inputs(&[path]), &records).unwrap();
            assert_eq!(blocked["gate_state"], "blocked", "{path}");
            assert!(
                blocked["blockers"].as_array().unwrap().iter().any(|row| {
                    row["rule_id"] == PROHIBITED && row["subject"] == "component:vendor/a"
                }),
                "{path}"
            );
        }
    }

    #[test]
    fn root_applies_to_every_scope() {
        let root = reports(&[("project:root", report("block", vec![]))]);
        let blocked = check(&inputs(&["src/work.rs", "tests/fixture.json"]), &root).unwrap();
        assert_eq!(blocked["blockers"].as_array().unwrap().len(), 1);
        assert_eq!(blocked["blockers"][0]["subject"], "project:root");
        let root = reports(&[("project:root", report("allow", vec![]))]);
        assert_eq!(
            check(&inputs(&["src/work.rs"]), &root).unwrap()["gate_state"],
            "passed"
        );
    }

    #[test]
    fn empty_and_partially_covered_scopes_do_not_pass() {
        let items = reports(&[("component:vendor/a", report("allow", vec![]))]);
        let absent = check(&[], &items).unwrap();
        assert_eq!(absent["gate_state"], "blocked");
        assert_eq!(absent["blockers"][0]["detail"]["state"], "empty_scope");
        let partial = check(&inputs(&["src/work.rs", "vendor/a/x"]), &items).unwrap();
        assert_eq!(partial["gate_state"], "blocked");
        assert_eq!(partial["blockers"][0]["rule_id"], UNCOVERED);
        assert_eq!(partial["blockers"][0]["subject"], "src/work.rs");
    }

    #[test]
    fn root_and_enclosing_app_do_not_cover_unidentified_vendored_code() {
        let mut items = reports(&[
            ("project:root", report("allow", vec![])),
            ("component:apps/native", report("allow", vec![])),
            ("component:apps/native/vendor", report("allow", vec![])),
            ("component:apps/native/vendor/ab", report("allow", vec![])),
        ]);
        let paths = inputs(&["apps/native/vendor/a/src/work.rs"]);
        let no_component = check(&paths, &items).unwrap();
        assert_eq!(no_component["gate_state"], "blocked");
        assert_eq!(no_component["blockers"][0]["rule_id"], UNCOVERED);
        items.insert(
            "component:apps/native/vendor/a".to_owned(),
            report("allow", vec![]),
        );
        assert_eq!(check(&paths, &items).unwrap()["gate_state"], "passed");
    }

    #[test]
    fn policy_review_invalid_decisions_and_unresolved_obligations_fail_closed() {
        let review = report("review", vec![]);
        let unresolved = report(
            "allow_with_obligations",
            vec![json!({"kind":"retain_license", "state":"satisfied", "waived": true})],
        );
        let invalids = [
            json!({}),
            json!({"policy_recommendation":{"outcome":"allow"}}),
            report("unknown", vec![]),
            report("allow_with_obligations", vec![]),
            report("allow", vec![json!({"kind":"retain_notice"})]),
            report("review", vec![json!({"kind":"unrecognized"})]),
        ];
        for bad in invalids {
            let used = reports(&[("project:root", bad)]);
            let gate = check(&inputs(&["src/main.rs"]), &used).unwrap();
            assert_eq!(gate["gate_state"], "blocked");
            assert_eq!(gate["blockers"][0]["rule_id"], INVALID);
        }
        let used = reports(&[("component:apps/a", review), ("project:root", unresolved)]);
        let gate = check(&inputs(&["apps/a/src/main.rs"]), &used).unwrap();
        assert_eq!(gate["gate_state"], "blocked");
        assert_eq!(gate["blockers"][0]["rule_id"], UNRESOLVED);
        assert_eq!(gate["blockers"][0]["detail"]["state"], "unresolved");
        assert_eq!(gate["blockers"][1]["rule_id"], REVIEW);
    }

    #[test]
    fn blocker_order_and_coverage_are_deterministic_when_scopes_overlap() {
        let many = reports(&[
            ("component:vendor/z", report("block", vec![])),
            (
                "component:vendor/a",
                report(
                    "review",
                    vec![
                        json!({"kind":"retain_notice"}),
                        json!({"kind":"provide_source"}),
                    ],
                ),
            ),
        ]);
        let x = check(&inputs(&["vendor/z/test", "vendor", "src/work"]), &many).unwrap();
        let y = check(
            &inputs(&["src/work", "vendor", "vendor", "vendor/z/test"]),
            &many,
        )
        .unwrap();
        assert_eq!(x, y);
        let rows = x["blockers"].as_array().unwrap();
        assert_eq!(rows.len(), 5);
        assert_eq!(rows[0]["rule_id"], UNRESOLVED);
        assert_eq!(rows[1]["rule_id"], UNRESOLVED);
        assert_eq!(rows[2]["rule_id"], PROHIBITED);
        assert_eq!(rows[3]["rule_id"], REVIEW);
        assert_eq!(rows[4]["rule_id"], UNCOVERED);
    }

    #[test]
    fn noncanonical_and_windows_aliased_paths_are_rejected() {
        let invalid = [
            "",
            ".",
            "./src",
            "src/..",
            "src//a",
            "src/",
            "/src",
            "C:src",
            "C:/src",
            "src/main.rs:stream",
            r"src\main.rs",
            "src/a.",
            "src/a ",
            "src/NUL.txt",
            "src/COM¹",
            "src/<file>",
            "src/main\n.rs",
        ];
        for path in invalid {
            assert!(
                check(&inputs(&[path]), &BTreeMap::new()).is_err(),
                "{path:?}"
            );
        }
        assert!(is_canonical_path("src/über cool.rs"));
        let invalid_subject = reports(&[("component:../vendor", report("allow", vec![]))]);
        assert!(check(&inputs(&["src/normal.rs"]), &invalid_subject).is_err());
    }
}
