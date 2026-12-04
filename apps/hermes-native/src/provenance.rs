//! Deterministic license-evidence conclusion for a single subject.
//!
//! Ports the legacy Hermes-Doofus conclusion and detector-family rules. This
//! module does not discover evidence, infer origin, or apply license policy.

use std::collections::{BTreeMap, BTreeSet};

const MAX_OBSERVATIONS: usize = 4096;
const MAX_ID_BYTES: usize = 128;
const MAX_ASSERTION_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Observation<'a> {
    pub id: &'a str,
    pub kind: &'a str,
    pub assertion: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Unknown,
    Ambiguous,
    Conflicting,
    Supported,
    Confirmed,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Ambiguous => "ambiguous",
            Self::Conflicting => "conflicting",
            Self::Supported => "supported",
            Self::Confirmed => "confirmed",
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct Conclusion {
    pub state: State,
    /// Canonical expression only when every license term is recognized.
    pub license: Option<String>,
    pub evidence_ids: Vec<String>,
    /// Each disagreeing license assertion with all evidence IDs for that side.
    pub conflicts: BTreeMap<String, Vec<String>>,
}

fn detector_family(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "manifest_declaration" => "declaration",
        "license_file" | "copying_file" => "license_file",
        "notice_file" => "notice_file",
        "source_header" => "source_header",
        "lockfile_entry" => "lockfile",
        "git_remote" | "git_submodule" => "git",
        "vendored_marker" => "vendored",
        "code_blob_identity" => "git_object_identity",
        "code_git_ancestry" | "code_region_introduced" => "git_history",
        "code_raw_identity"
        | "code_normalized_identity"
        | "code_token_identity"
        | "code_structural_identity" => "code_fingerprint",
        "code_region_raw" | "code_region_token" | "code_region_structural_identity" => {
            "code_region"
        }
        "code_region_structural_shape" => "code_region_shape",
        "exact_structural_shape_candidate" => "structural_candidate",
        _ => return None,
    })
}

const SPDX_IDS: &[&str] = &[
    "0BSD",
    "Apache-2.0",
    "Artistic-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "BSD-4-Clause",
    "BSL-1.0",
    "CC-BY-4.0",
    "CC-BY-SA-4.0",
    "CC0-1.0",
    "EPL-1.0",
    "EPL-2.0",
    "GPL-2.0-only",
    "GPL-2.0-or-later",
    "GPL-3.0-only",
    "GPL-3.0-or-later",
    "ISC",
    "LGPL-2.1-only",
    "LGPL-2.1-or-later",
    "LGPL-3.0-only",
    "LGPL-3.0-or-later",
    "MIT",
    "MIT-0",
    "MPL-2.0",
    "MS-PL",
    "PostgreSQL",
    "Python-2.0",
    "Unlicense",
    "WTFPL",
    "Zlib",
];

fn canonical_term(term: &str) -> Option<&'static str> {
    Some(match term.to_ascii_lowercase().as_str() {
        "apache 2.0"
        | "apache2"
        | "apache-2"
        | "apache license 2.0"
        | "apache software license" => "Apache-2.0",
        "bsd" | "bsd 3-clause" | "bsd-3" => "BSD-3-Clause",
        "bsd 2-clause" | "bsd-2" => "BSD-2-Clause",
        "gplv2" | "gpl-2.0" => "GPL-2.0-only",
        "gplv3" | "gpl-3.0" => "GPL-3.0-only",
        "lgplv3" => "LGPL-3.0-only",
        "mit license" | "mit licence" => "MIT",
        "mpl 2.0" | "mozilla public license 2.0" => "MPL-2.0",
        "the unlicense" | "public domain" => "Unlicense",
        "zlib license" => "Zlib",
        _ => {
            return SPDX_IDS
                .iter()
                .copied()
                .find(|id| id.eq_ignore_ascii_case(term));
        }
    })
}

pub(crate) fn canonical_license(expression: &str) -> Option<String> {
    let expression = expression.split_whitespace().collect::<Vec<_>>().join(" ");
    // Legacy aliases can contain spaces, but only for an entire expression
    // (or a single grouped alias), never as terms in a compound expression.
    let mut single = expression.as_str();
    while let Some(inner) = single
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
    {
        single = inner.trim();
    }
    if let Some(term) = canonical_term(single) {
        return Some(term.to_owned());
    }

    // Preserve valid grouping rather than flattening precedence. Unsupported
    // WITH exceptions and malformed syntax cannot produce a trusted license.
    let tokens = expression.replace('(', " ( ").replace(')', " ) ");
    let mut normalized = String::new();
    let mut need_term = true;
    let mut depth = 0_usize;
    for token in tokens.split_whitespace() {
        match token {
            "(" if need_term => {
                if !normalized.is_empty() && !normalized.ends_with('(') {
                    normalized.push(' ');
                }
                normalized.push('(');
                depth += 1;
            }
            ")" if !need_term && depth > 0 => {
                normalized.push(')');
                depth -= 1;
            }
            "AND" | "OR" if !need_term => {
                normalized.push(' ');
                normalized.push_str(token);
                need_term = true;
            }
            "AND" | "OR" | "WITH" | "(" | ")" => return None,
            term if need_term => {
                if !normalized.is_empty() && !normalized.ends_with('(') {
                    normalized.push(' ');
                }
                normalized.push_str(canonical_term(term)?);
                need_term = false;
            }
            _ => return None,
        }
    }
    (!need_term && depth == 0).then_some(normalized)
}

fn owned_ids(ids: BTreeSet<&str>) -> Vec<String> {
    ids.into_iter().map(str::to_owned).collect()
}

#[derive(Default)]
struct Claims<'a> {
    ids: BTreeSet<&'a str>,
    families: BTreeSet<&'static str>,
}

/// Evaluate at most 4096 observations. Malformed records are errors; missing
/// or uninterpretable license evidence is a valid, untrusted conclusion.
/// Identical IDs are idempotent, but reusing an ID for a different observation
/// is rejected rather than counted as independent evidence.
pub fn conclude(observations: &[Observation<'_>]) -> Result<Conclusion, &'static str> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err("too many attribution observations");
    }
    let mut seen = BTreeMap::new();
    let mut unknown_ids = BTreeSet::new();
    let mut by_expression = BTreeMap::<&str, Claims<'_>>::new();
    for item in observations {
        if item.id.len() > MAX_ID_BYTES
            || item.id.strip_prefix("ev:").is_none_or(|suffix| {
                suffix.is_empty()
                    || !suffix
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"._-:".contains(&byte))
            })
        {
            return Err("invalid attribution evidence ID");
        }
        if item.assertion.len() > MAX_ASSERTION_BYTES
            || item.assertion.trim().is_empty()
            || item.assertion.contains('\0')
        {
            return Err("invalid attribution assertion");
        }
        let family = detector_family(item.kind).ok_or("unknown attribution evidence kind")?;
        if let Some(previous) = seen.insert(item.id, item) {
            if previous != item {
                return Err("attribution evidence ID reused for a different observation");
            }
            continue;
        }

        if let Some(expression) = item.assertion.strip_prefix("license:") {
            let expression = expression.trim();
            if !expression.is_empty() {
                let entry = by_expression.entry(expression).or_default();
                entry.ids.insert(item.id);
                entry.families.insert(family);
            }
        } else if item.assertion.starts_with("license-declared-unknown:")
            || item.assertion == "license-file-present"
        {
            unknown_ids.insert(item.id);
        }
    }

    let mut result = Conclusion {
        state: State::Unknown,
        license: None,
        evidence_ids: Vec::new(),
        conflicts: BTreeMap::new(),
    };
    match by_expression.len() {
        0 if !unknown_ids.is_empty() => {
            result.state = State::Ambiguous;
            result.evidence_ids = owned_ids(unknown_ids);
        }
        0 => {}
        1 => {
            let (expression, claims) = by_expression
                .into_iter()
                .next()
                .ok_or("missing attribution claim")?;
            result.license = canonical_license(expression);
            result.state = match &result.license {
                None => State::Ambiguous,
                Some(_) if claims.families.len() >= 2 => State::Confirmed,
                Some(_) => State::Supported,
            };
            result.evidence_ids = owned_ids(claims.ids);
        }
        _ => {
            result.state = State::Conflicting;
            let mut all_ids = BTreeSet::new();
            for (expression, claims) in by_expression {
                all_ids.extend(claims.ids.iter().copied());
                result
                    .conflicts
                    .insert(format!("license:{expression}"), owned_ids(claims.ids));
            }
            result.evidence_ids = owned_ids(all_ids);
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item<'a>(id: &'a str, kind: &'a str, assertion: &'a str) -> Observation<'a> {
        Observation {
            id,
            kind,
            assertion,
        }
    }

    #[test]
    fn missing_and_non_license_evidence_stay_unknown() {
        for observations in [
            vec![],
            vec![item("ev:code", "code_blob_identity", "blob:abc")],
            vec![item("ev:empty", "license_file", "license: ")],
        ] {
            let result = conclude(&observations).unwrap();
            assert_eq!(result.state, State::Unknown);
            assert_eq!(result.license, None);
            assert!(result.evidence_ids.is_empty());
        }
    }

    #[test]
    fn unreadable_evidence_does_not_become_a_license() {
        let result = conclude(&[
            item("ev:2", "manifest_declaration", "license-declared-unknown:"),
            item("ev:1", "license_file", "license-file-present"),
            item("ev:3", "git_remote", "remote:example"),
        ])
        .unwrap();
        assert_eq!(result.state, State::Ambiguous);
        assert_eq!(result.license, None);
        assert_eq!(result.evidence_ids, ["ev:1", "ev:2"]);
        for invalid in [
            "LicenseRef-unknown",
            "MIT AND LicenseRef-unknown",
            "MIT AND",
            "MIT OR AND BSD",
            "(MIT",
            "(MIT) ( OR BSD)",
            "MIT WITH Apache-2.0",
        ] {
            let assertion = format!("license:{invalid}");
            let read = item("ev:sample", "manifest_declaration", &assertion);
            let result = conclude(&[read]).unwrap();
            assert_eq!(result.state, State::Ambiguous, "{invalid}");
            assert_eq!(result.evidence_ids, ["ev:sample"]);
        }
    }

    #[test]
    fn copied_signals_do_not_confirm_but_independent_families_do() {
        let file = item("ev:2", "license_file", "license:mit license");
        let copy = item("ev:3", "copying_file", "license:mit license");
        let manifest = item("ev:1", "manifest_declaration", "license:mit license");
        let supported = conclude(&[file, copy, file]).unwrap();
        assert_eq!(supported.state, State::Supported);
        assert_eq!(supported.license.as_deref(), Some("MIT"));
        assert_eq!(supported.evidence_ids, ["ev:2", "ev:3"]);
        let confirmed = conclude(&[file, copy, manifest]).unwrap();
        assert_eq!(confirmed.state, State::Confirmed);
        assert_eq!(confirmed.evidence_ids, ["ev:1", "ev:2", "ev:3"]);

        let raw = item("ev:raw", "code_raw_identity", "license:MIT");
        let token = item("ev:token", "code_token_identity", "license:MIT");
        assert_eq!(conclude(&[raw, token]).unwrap().state, State::Supported);
    }

    #[test]
    fn disagreement_retains_each_assertion_in_stable_order() {
        let old = item("ev:z", "license_file", "license:GPL-2.0-only ");
        let new = item("ev:b", "manifest_declaration", "license:MIT");
        let header = item("ev:a", "source_header", "license:MIT");
        let result = conclude(&[old, new, header]).unwrap();
        assert_eq!(result, conclude(&[header, old, new, old]).unwrap());
        assert_eq!(result.state, State::Conflicting);
        assert_eq!(result.license, None);
        assert_eq!(result.evidence_ids, ["ev:a", "ev:b", "ev:z"]);
        assert_eq!(result.conflicts["license:GPL-2.0-only"], ["ev:z"]);
        assert_eq!(result.conflicts["license:MIT"], ["ev:a", "ev:b"]);
        let alias = item("ev:alias", "source_header", "license:mit license");
        assert_eq!(conclude(&[new, alias]).unwrap().state, State::Conflicting);
    }

    #[test]
    fn canonical_compound_license_preserves_group_precedence() {
        let raw = item(
            "ev:1",
            "manifest_declaration",
            "license:mit OR (apache2 AND gplv2)",
        );
        let result = conclude(&[raw]).unwrap();
        assert_eq!(result.state, State::Supported);
        assert_eq!(
            result.license.as_deref(),
            Some("MIT OR (Apache-2.0 AND GPL-2.0-only)")
        );
    }

    #[test]
    fn malformed_records_fail_closed_before_a_conclusion() {
        let valid = item("ev:1", "manifest_declaration", "license:MIT");
        for malformed in [
            item("ev:", "license_file", "license:MIT"),
            item("other:1", "license_file", "license:MIT"),
            item("ev:with\nnewline", "license_file", "license:MIT"),
            item("ev:2", "unregistered_kind", "license:MIT"),
            item("ev:3", "license_file", " "),
            item("ev:4", "license_file", "license:MIT\0"),
            item("ev:1", "license_file", "license:MIT"),
        ] {
            assert!(conclude(&[valid, malformed]).is_err(), "{malformed:?}");
        }
        let bad = "X".repeat(MAX_ASSERTION_BYTES + 1);
        assert!(conclude(&[item("ev:2", "license_file", &bad)]).is_err());
        assert!(conclude(&vec![valid; MAX_OBSERVATIONS + 1]).is_err());
    }
}
