//! Deterministic, advisory license policy for one provenance conclusion.
//!
//! Defaults come from the original Hermes-Doofus attribution policy. This
//! module does not load project files, grant permissions, or make legal claims.

use crate::provenance::{Conclusion, State, canonical_license};
use serde::de::{self, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_RULES: usize = 128;
const MAX_RULE_BYTES: usize = 256;
const MAX_EXPRESSION_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ObligationKind {
    ProvideAttribution,
    ProvideSource,
    RetainLicense,
    RetainNotice,
    ReviewRequired,
    StateModifications,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyConfig {
    prohibited: Option<Vec<String>>,
    review: Option<Vec<String>>,
    obligations: Option<ObligationRules>,
    default_obligations: Option<Vec<ObligationKind>>,
    notice_required: Option<Vec<String>>,
}

#[derive(Debug)]
struct ObligationRules(BTreeMap<String, Vec<ObligationKind>>);

impl<'de> Deserialize<'de> for ObligationRules {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RulesVisitor;

        impl<'de> Visitor<'de> for RulesVisitor {
            type Value = ObligationRules;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map of license rules to obligation lists")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut rules = BTreeMap::new();
                while let Some((rule, obligations)) = map.next_entry()? {
                    if rules.len() == MAX_RULES {
                        return Err(de::Error::custom("too many license obligation rules"));
                    }
                    if rules.insert(rule, obligations).is_some() {
                        return Err(de::Error::custom("duplicate license obligation rule"));
                    }
                }
                Ok(ObligationRules(rules))
            }
        }

        deserializer.deserialize_map(RulesVisitor)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Allow,
    AllowWithObligations,
    Review,
    Block,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicySource {
    BuiltInDefaults,
    Request,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Obligation {
    pub kind: ObligationKind,
    /// IDs supporting the underlying conclusion, not proof that the
    /// recommendation was satisfied or that a NOTICE exists.
    pub evidence_ids: Vec<String>,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Decision {
    pub outcome: Outcome,
    pub obligations: Vec<Obligation>,
    pub reasons: Vec<&'static str>,
    pub policy_source: PolicySource,
}

struct Expression {
    key: String,
    terms: BTreeSet<String>,
}

impl Expression {
    fn parse(input: &str, max_bytes: usize) -> Option<Self> {
        if input.len() > max_bytes
            || !input
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b" .+-()".contains(&b))
        {
            return None;
        }
        // Validate balanced grouping and operand/operator ordering. Evaluate
        // policy against every leaf, not just the first OR or AND branch.
        let separated = input.replace('(', " ( ").replace(')', " ) ");
        let mut key = Vec::new();
        let mut terms = BTreeSet::new();
        let mut depth = 0_usize;
        let mut needs_operand = true;
        for token in separated.split_ascii_whitespace() {
            match token {
                "(" if needs_operand => depth += 1,
                ")" if !needs_operand && depth > 0 => depth -= 1,
                "AND" | "OR" if !needs_operand => needs_operand = true,
                "AND" | "OR" | "WITH" | "(" | ")" => return None,
                term if needs_operand
                    && term
                        .as_bytes()
                        .first()
                        .is_some_and(u8::is_ascii_alphanumeric)
                    && !["AND", "OR", "WITH"]
                        .iter()
                        .any(|operator| term.eq_ignore_ascii_case(operator)) =>
                {
                    terms.insert(term.to_ascii_lowercase());
                    needs_operand = false;
                }
                _ => return None,
            }
            key.push(token.to_ascii_lowercase());
        }
        if needs_operand || depth != 0 {
            return None;
        }
        // Redundant outer groups should not make an exact rule silently miss.
        let mut start = 0;
        let mut end = key.len();
        while end - start > 2 && key[start] == "(" && key[end - 1] == ")" {
            let mut level = 0_usize;
            let encloses_all = key[start..end - 1].iter().all(|part| {
                match part.as_str() {
                    "(" => level += 1,
                    ")" => level -= 1,
                    _ => {}
                }
                level != 0
            });
            if !encloses_all {
                break;
            }
            start += 1;
            end -= 1;
        }
        Some(Self {
            key: key[start..end].join(" "),
            terms,
        })
    }
}

#[derive(Default)]
struct Rules {
    prohibited: BTreeSet<String>,
    review: BTreeSet<String>,
    obligations: BTreeMap<String, BTreeSet<ObligationKind>>,
    default_obligations: Option<BTreeSet<ObligationKind>>,
    notice_required: Option<BTreeSet<String>>,
}

fn validated_rule(rule: &str) -> Result<String, &'static str> {
    Expression::parse(rule, MAX_RULE_BYTES)
        .map(|parsed| parsed.key)
        .ok_or("invalid license policy rule")
}

fn validated_rules(raw: Option<&Vec<String>>) -> Result<BTreeSet<String>, &'static str> {
    let Some(raw) = raw else {
        return Ok(BTreeSet::new());
    };
    if raw.len() > MAX_RULES {
        return Err("too many license policy rules");
    }
    raw.iter().map(|rule| validated_rule(rule)).collect()
}

fn validated_obligations(raw: &[ObligationKind]) -> Result<BTreeSet<ObligationKind>, &'static str> {
    if raw.len() > 6 {
        return Err("too many obligations in license policy rule");
    }
    let kinds: BTreeSet<_> = raw.iter().copied().collect();
    if kinds.len() != raw.len() {
        return Err("duplicate obligation in license policy rule");
    }
    Ok(kinds)
}

impl Rules {
    fn validate(config: Option<&PolicyConfig>) -> Result<Self, &'static str> {
        let Some(config) = config else {
            return Ok(Self::default());
        };
        let mut rules = Self {
            prohibited: validated_rules(config.prohibited.as_ref())?,
            review: validated_rules(config.review.as_ref())?,
            default_obligations: config
                .default_obligations
                .as_deref()
                .map(validated_obligations)
                .transpose()?,
            notice_required: config
                .notice_required
                .as_ref()
                .map(|raw| validated_rules(Some(raw)))
                .transpose()?,
            ..Self::default()
        };
        if let Some(ObligationRules(ref configured)) = config.obligations {
            for (rule, kinds) in configured {
                let key = validated_rule(rule)?;
                if rules
                    .obligations
                    .insert(key, validated_obligations(kinds)?)
                    .is_some()
                {
                    return Err("duplicate normalized license obligation rule");
                }
            }
        }
        Ok(rules)
    }
}

fn matches_rule(rules: &BTreeSet<String>, expression: &Expression) -> bool {
    rules.contains(&expression.key) || expression.terms.iter().any(|term| rules.contains(term))
}

fn default_kinds(license: &str) -> Option<&'static [ObligationKind]> {
    use ObligationKind::*;
    Some(match license {
        "mit-0" | "0bsd" | "unlicense" | "cc0-1.0" => &[],
        "mit" | "bsd-2-clause" | "bsd-3-clause" | "isc" | "zlib" | "python-2.0" | "postgresql"
        | "ms-pl" | "bsl-1.0" => &[RetainLicense],
        "bsd-4-clause" => &[RetainLicense, ProvideAttribution],
        "cc-by-4.0" => &[ProvideAttribution],
        "cc-by-sa-4.0" => &[ProvideAttribution, ProvideSource],
        "apache-2.0" => &[RetainLicense, RetainNotice],
        "artistic-2.0" => &[RetainLicense, StateModifications],
        "mpl-2.0" | "lgpl-2.1-only" | "lgpl-2.1-or-later" | "lgpl-3.0-only"
        | "lgpl-3.0-or-later" => &[
            RetainLicense,
            ProvideSource,
            StateModifications,
            ReviewRequired,
        ],
        "epl-2.0" => &[RetainLicense, RetainNotice, ProvideSource, ReviewRequired],
        "epl-1.0" => &[RetainLicense, ProvideSource, ReviewRequired],
        "gpl-2.0-only" | "gpl-2.0-or-later" | "gpl-3.0-only" | "gpl-3.0-or-later" => {
            &[ReviewRequired]
        }
        // The legacy conclusion recognizes WTFPL but the default policy table
        // has no specific entry for it. Treat it as an explicit fallback case.
        _ => return None,
    })
}

fn obligation_kinds(expression: &Expression, rules: &Rules) -> BTreeSet<ObligationKind> {
    let mut kinds = BTreeSet::new();
    for term in &expression.terms {
        if let Some(configured) = rules.obligations.get(term) {
            kinds.extend(configured);
        } else if let Some(defaults) = default_kinds(term) {
            kinds.extend(defaults);
        } else if let Some(defaults) = rules.default_obligations.as_ref() {
            kinds.extend(defaults);
        } else {
            kinds.insert(ObligationKind::RetainLicense);
        }
    }
    // Exact compound rules are additive; they cannot strip obligations from
    // a constituent license by declaring an empty rule for the whole group.
    if let Some(configured) = rules.obligations.get(&expression.key) {
        kinds.extend(configured);
    }
    kinds
}

/// Recommend an outcome for already-concluded evidence. Request policies are
/// validated even if the conclusion is unresolved. Invalid configuration is
/// an error, not a substitute for a less restrictive built-in policy.
pub fn decide(
    conclusion: &Conclusion,
    config: Option<&PolicyConfig>,
    notice_evidence_ids: &[&str],
) -> Result<Decision, &'static str> {
    use ObligationKind::{RetainNotice, ReviewRequired};

    let policy_source = match config {
        Some(_) => PolicySource::Request,
        None => PolicySource::BuiltInDefaults,
    };
    let rules = Rules::validate(config)?;
    if notice_evidence_ids.len() > 4096
        || notice_evidence_ids.iter().any(|id| {
            id.len() > 128
                || id.strip_prefix("ev:").is_none_or(|suffix| {
                    suffix.is_empty()
                        || !suffix
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || b"._-:".contains(&byte))
                })
        })
    {
        return Err("invalid notice evidence IDs");
    }
    let notice_present = !notice_evidence_ids.is_empty();
    let expression = conclusion
        .license
        .as_deref()
        .filter(|value| value.len() <= MAX_EXPRESSION_BYTES)
        .and_then(canonical_license)
        .and_then(|value| Expression::parse(&value, MAX_EXPRESSION_BYTES));
    let trusted = matches!(conclusion.state, State::Confirmed | State::Supported)
        && !conclusion.evidence_ids.is_empty()
        && conclusion.conflicts.is_empty();

    let mut reasons = Vec::new();
    let mut kinds = BTreeSet::new();
    let outcome;
    if let Some(expression) = expression.as_ref().filter(|_| trusted) {
        if matches_rule(&rules.prohibited, expression) {
            reasons.push("a license or expression is prohibited by the supplied policy");
            outcome = Outcome::Block;
        } else {
            kinds = obligation_kinds(expression, &rules);
            if kinds.contains(&ReviewRequired) || matches_rule(&rules.review, expression) {
                kinds.insert(ReviewRequired);
                reasons.push("the license or expression requires explicit review");
                outcome = Outcome::Review;
            } else if kinds.is_empty() && !notice_present {
                reasons.push("the selected policy records no obligations");
                outcome = Outcome::Allow;
            } else {
                reasons.push("the selected policy records obligations");
                outcome = Outcome::AllowWithObligations;
            }
        }
    } else {
        kinds.insert(ReviewRequired);
        reasons.push(match conclusion.state {
            State::Unknown => "no license was established",
            State::Ambiguous => "license evidence is ambiguous",
            State::Conflicting => "license evidence conflicts",
            _ => "the conclusion does not carry a trusted license with supporting evidence",
        });
        outcome = Outcome::Review;
    }

    if notice_present {
        let listed = expression.as_ref().is_some_and(|expression| {
            if let Some(configured) = rules.notice_required.as_ref() {
                matches_rule(configured, expression)
            } else {
                ["apache-2.0", "bsd-3-clause", "epl-2.0", "mpl-2.0"]
                    .iter()
                    .any(|name| expression.terms.contains(*name))
            }
        });
        reasons.push(if listed {
            "an observed NOTICE is listed by the selected policy for retention"
        } else {
            "retain the observed NOTICE regardless of the license recommendation"
        });
        kinds.insert(RetainNotice);
    }
    let obligations = kinds
        .into_iter()
        .map(|kind| {
            let mut evidence_ids = conclusion.evidence_ids.clone();
            if kind == RetainNotice {
                evidence_ids.extend(notice_evidence_ids.iter().map(|id| (*id).to_owned()));
                evidence_ids.sort();
                evidence_ids.dedup();
            }
            Obligation { kind, evidence_ids }
        })
        .collect();

    Ok(Decision {
        outcome,
        obligations,
        reasons,
        policy_source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provenance::{Observation, conclude};

    fn license(expression: &str) -> Conclusion {
        conclude(&[Observation {
            id: "ev:license",
            kind: "manifest_declaration",
            assertion: &format!("license:{expression}"),
        }])
        .unwrap()
    }

    fn config(data: &str) -> PolicyConfig {
        serde_json::from_str(data).unwrap()
    }

    fn kinds(decision: &Decision) -> Vec<ObligationKind> {
        decision.obligations.iter().map(|item| item.kind).collect()
    }

    #[test]
    fn defaults_preserve_permissive_and_review_outcomes() {
        use ObligationKind::*;
        let mit = decide(&license("MIT"), None, &[]).unwrap();
        assert_eq!(mit.outcome, Outcome::AllowWithObligations);
        assert_eq!(mit.policy_source, PolicySource::BuiltInDefaults);
        assert_eq!(kinds(&mit), [RetainLicense]);
        assert_eq!(mit.obligations[0].evidence_ids, ["ev:license"]);
        let apache = decide(&license("Apache-2.0"), None, &[]).unwrap();
        assert_eq!(kinds(&apache), [RetainLicense, RetainNotice]);
        assert_eq!(
            decide(&license("MIT-0"), None, &[]).unwrap().outcome,
            Outcome::Allow
        );
        let gpl = decide(&license("GPL-3.0-or-later"), None, &[]).unwrap();
        assert_eq!(gpl.outcome, Outcome::Review);
        assert_eq!(kinds(&gpl), [ReviewRequired]);
        let serialized = serde_json::to_value(mit).unwrap();
        assert_eq!(serialized["outcome"], "allow_with_obligations");
        assert_eq!(serialized["obligations"][0]["kind"], "retain_license");
        assert_eq!(serialized["policy_source"], "built_in_defaults");
    }

    #[test]
    fn nested_branch_prohibition_outranks_review() {
        let result = decide(
            &license("MIT OR (Apache-2.0 AND GPL-3.0-only)"),
            Some(&config(
                r#"{"prohibited":["gpl-3.0-only"],"review":["MIT"]}"#,
            )),
            &[],
        )
        .unwrap();
        assert_eq!(result.outcome, Outcome::Block);
        assert_eq!(result.policy_source, PolicySource::Request);
        let exact = config(r#"{"prohibited":["( MIT OR ( Apache-2.0 AND GPL-3.0-only ) )"]}"#);
        assert_eq!(
            decide(
                &license("MIT OR (Apache-2.0 AND GPL-3.0-only)"),
                Some(&exact),
                &[]
            )
            .unwrap()
            .outcome,
            Outcome::Block
        );
    }

    #[test]
    fn compound_obligations_are_conservative_even_with_exact_overrides() {
        use ObligationKind::*;
        let policy =
            config(r#"{"obligations":{"MIT OR (Apache-2.0 AND CC-BY-4.0)":["provide_source"]}}"#);
        let decision = decide(
            &license("MIT OR (Apache-2.0 AND CC-BY-4.0)"),
            Some(&policy),
            &[],
        )
        .unwrap();
        assert_eq!(decision.outcome, Outcome::AllowWithObligations);
        assert_eq!(
            kinds(&decision),
            [
                ProvideAttribution,
                ProvideSource,
                RetainLicense,
                RetainNotice
            ]
        );
        let policy = config(r#"{"obligations":{"mit":[]}}"#);
        assert_eq!(
            decide(&license("MIT"), Some(&policy), &[]).unwrap().outcome,
            Outcome::Allow
        );
        let policy = config(r#"{"default_obligations":["state_modifications"]}"#);
        assert_eq!(
            kinds(&decide(&license("WTFPL"), Some(&policy), &[]).unwrap()),
            [StateModifications]
        );
    }

    #[test]
    fn unknown_and_conflicting_never_allow_and_keep_observed_notices() {
        let conflict = conclude(&[
            Observation {
                id: "ev:1",
                kind: "license_file",
                assertion: "license:MIT",
            },
            Observation {
                id: "ev:2",
                kind: "source_header",
                assertion: "license:Apache-2.0",
            },
        ])
        .unwrap();
        let policy = config(r#"{"default_obligations":[],"obligations":{"MIT":[]}}"#);
        for c in [conclude(&[]).unwrap(), license("Unknown-1.0"), conflict] {
            let result = decide(&c, Some(&policy), &["ev:notice", "ev:notice"]).unwrap();
            assert_eq!(result.outcome, Outcome::Review);
            assert_eq!(
                kinds(&result),
                [ObligationKind::RetainNotice, ObligationKind::ReviewRequired]
            );
            let evidence = &result.obligations[0].evidence_ids;
            assert_eq!(evidence.iter().filter(|id| *id == "ev:notice").count(), 1);
        }
        let result = decide(&license("MIT-0"), None, &["ev:notice"]).unwrap();
        assert_eq!(result.outcome, Outcome::AllowWithObligations);
        assert_eq!(
            result.obligations[0].evidence_ids,
            ["ev:license", "ev:notice"]
        );
        let policy = config(r#"{"prohibited":["MIT-0"]}"#);
        let blocked = decide(&license("MIT-0"), Some(&policy), &["ev:notice"]).unwrap();
        assert_eq!(blocked.outcome, Outcome::Block);
        assert_eq!(kinds(&blocked), [ObligationKind::RetainNotice]);
        assert!(decide(&license("MIT-0"), None, &["not-an-evidence-id"]).is_err());
    }

    #[test]
    fn invalid_policy_is_rejected_before_any_fallback_or_conclusion() {
        for invalid in [
            r#"{"unknown_rule":[]}"#,
            r#"{"prohibited":"MIT"}"#,
            r#"{"review":[1]}"#,
            r#"{"obligations":{"MIT":["not_an_obligation"]}}"#,
            r#"{"obligations":{"MIT":[],"MIT":["retain_license"]}}"#,
        ] {
            assert!(
                serde_json::from_str::<PolicyConfig>(invalid).is_err(),
                "{invalid}"
            );
        }
        for invalid in [
            r#"{"prohibited":["MIT OR"]}"#,
            r#"{"review":["MIT OR ()"]}"#,
            r#"{"review":["MIT WITH Apache-2.0"]}"#,
            r#"{"review":["MIT *"]}"#,
            r#"{"obligations":{"MIT":[],"mit":["retain_license"]}}"#,
            r#"{"default_obligations":["retain_license","retain_license"]}"#,
        ] {
            assert!(
                decide(&conclude(&[]).unwrap(), Some(&config(invalid)), &[]).is_err(),
                "{invalid}"
            );
        }
        let huge = serde_json::json!({"prohibited": vec!["MIT"; MAX_RULES+1]}).to_string();
        assert!(decide(&license("MIT"), Some(&config(&huge)), &[]).is_err());
    }
}
