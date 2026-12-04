//! License-declaration observations from caller-supplied JSON manifests.
//!
//! These assertions describe project-owned fields, not installed dependencies,
//! license-file contents, or a policy decision.

use crate::provenance::canonical_license;
use serde::{Deserialize, Deserializer, de::IgnoredAny};
use std::collections::BTreeSet;

/// Maximum byte count accepted by the JSON manifest collector.
pub const MAX_MANIFEST_BYTES: usize = 65_536;
const MAX_EXPRESSION_BYTES: usize = 256;
const MAX_ALTERNATIVES: usize = 16;
const UNKNOWN_DECLARATION: &str = "license-declared-unknown:manifest";

#[derive(Deserialize)]
struct Manifest {
    #[serde(default, deserialize_with = "present")]
    license: Option<Declaration>,
    #[serde(default, deserialize_with = "present")]
    licenses: Option<Declaration>,
}

fn present<'de, D>(deserializer: D) -> Result<Option<Declaration>, D::Error>
where
    D: Deserializer<'de>,
{
    Declaration::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Declaration {
    Text(String),
    LegacyObject(LegacyLicense),
    List(Vec<Alternative>),
    Other(IgnoredAny),
}

#[derive(Deserialize)]
struct LegacyLicense {
    #[serde(rename = "type")]
    identifier: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Alternative {
    Text(String),
    LegacyObject(LegacyLicense),
    Other(IgnoredAny),
}

#[derive(Clone, Copy)]
enum ManifestKind {
    Package,
    Composer,
}

/// Observe license assertions in a package.json or composer.json object.
///
/// Missing license fields produce no evidence. An explicit but unrecognized,
/// unsupported, or ambiguous declaration produces a fixed unknown assertion.
/// Only bounded expressions recognized by the existing conclusion parser can
/// be returned; unrelated manifest fields, license-file references, URLs, and
/// malformed input are never exposed. No files are read and no policy is run.
pub fn collect_manifest_assertions(kind: &str, text: &str) -> Result<Vec<String>, &'static str> {
    let kind = match kind {
        "package_json" => ManifestKind::Package,
        "composer_json" => ManifestKind::Composer,
        _ => return Err("unsupported JSON manifest kind"),
    };
    if text.len() > MAX_MANIFEST_BYTES {
        return Err("JSON manifest exceeds 65536 bytes");
    }
    // Reject arrays even though a derived serde struct may accept a sequence.
    if !text.trim_start().starts_with('{') {
        return Err("JSON manifest must be an object");
    }
    let manifest: Manifest = serde_json::from_str(text).map_err(|_| "malformed JSON manifest")?;
    let declaration = match (kind, manifest.license, manifest.licenses) {
        (kind, Some(value), _) => read_license(kind, value),
        (ManifestKind::Package, None, Some(Declaration::List(values))) => {
            legacy_package_list(values)
        }
        (ManifestKind::Package, None, Some(_)) => None,
        (_, None, _) => return Ok(Vec::new()),
    };
    let assertion = declaration.map_or_else(
        || UNKNOWN_DECLARATION.to_owned(),
        |expression| format!("license:{expression}"),
    );
    Ok(vec![assertion])
}

fn read_license(kind: ManifestKind, declaration: Declaration) -> Option<String> {
    match (kind, declaration) {
        (kind, Declaration::Text(value)) => normalize_expression(&value, kind),
        (ManifestKind::Package, Declaration::LegacyObject(value)) => {
            normalize_expression(&value.identifier, kind)
        }
        (ManifestKind::Composer, Declaration::List(values)) => composer_alternatives(values),
        _ => None,
    }
}

fn normalize_expression(value: &str, kind: ManifestKind) -> Option<String> {
    if value.len() > MAX_EXPRESSION_BYTES
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() || byte == b' ')
    {
        return None;
    }
    // Composer documents lower-case "and" and "or" operators as well as
    // array alternatives. Tokenize operators independently of identifiers.
    let normalized;
    let value = if matches!(kind, ManifestKind::Composer) {
        let tokens = value.replace('(', " ( ").replace(')', " ) ");
        normalized = tokens
            .split_ascii_whitespace()
            .map(|token| match token {
                "and" => "AND",
                "or" => "OR",
                _ => token,
            })
            .collect::<Vec<_>>()
            .join(" ");
        normalized.as_str()
    } else {
        value
    };
    canonical_license(value).filter(|expression| expression.len() <= MAX_EXPRESSION_BYTES)
}

fn composer_alternatives(values: Vec<Alternative>) -> Option<String> {
    if values.is_empty() || values.len() > MAX_ALTERNATIVES {
        return None;
    }
    let alternatives: BTreeSet<String> = values
        .into_iter()
        .map(|value| match value {
            Alternative::Text(value) => normalize_expression(&value, ManifestKind::Composer),
            _ => None,
        })
        .collect::<Option<_>>()?;
    if alternatives.len() == 1 {
        return alternatives.into_iter().next();
    }
    let expression = alternatives
        .into_iter()
        .map(|value| {
            if value.contains(' ') {
                format!("({value})")
            } else {
                value
            }
        })
        .collect::<Vec<_>>()
        .join(" OR ");
    (expression.len() <= MAX_EXPRESSION_BYTES).then_some(expression)
}

fn legacy_package_list(values: Vec<Alternative>) -> Option<String> {
    if values.is_empty() || values.len() > MAX_ALTERNATIVES {
        return None;
    }
    let alternatives: BTreeSet<String> = values
        .into_iter()
        .map(|value| match value {
            Alternative::LegacyObject(value) => {
                normalize_expression(&value.identifier, ManifestKind::Package)
            }
            _ => None,
        })
        .collect::<Option<_>>()?;
    // The deprecated object array has no explicit AND/OR operator. Recover
    // only an unambiguous single expression; never assume how the licenses
    // relate or silently pick the first declaration.
    if alternatives.len() == 1 {
        alternatives.into_iter().next()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npm_reads_modern_or_unambiguous_legacy_fields_without_echoing_urls() {
        for (manifest, expected) in [
            (
                r#"{"license":"(MIT OR Apache-2.0)","private":true}"#,
                "license:(MIT OR Apache-2.0)",
            ),
            (
                r#"{"license":{"type":"ISC","url":"https://user:secret@example.org"}}"#,
                "license:ISC",
            ),
            (
                r#"{"licenses":[{"type":"MIT","url":"https://user:secret@example.org"}]}"#,
                "license:MIT",
            ),
            (
                r#"{"licenses":[{"type":"MIT"},{"type":"ISC"}]}"#,
                UNKNOWN_DECLARATION,
            ),
            (
                r#"{"license":{"type":"ISC","type":"MIT"}}"#,
                UNKNOWN_DECLARATION,
            ),
            (
                r#"{"license":"SEE LICENSE IN my-private-path","licenses":[{"type":"MIT"}]}"#,
                UNKNOWN_DECLARATION,
            ),
            (r#"{"license":"UNLICENSED"}"#, UNKNOWN_DECLARATION),
        ] {
            assert_eq!(
                collect_manifest_assertions("package_json", manifest).unwrap(),
                [expected]
            );
        }
    }

    #[test]
    fn composer_preserves_all_alternatives_and_operators() {
        for (manifest, expected) in [
            (r#"{"license":["MIT","ISC","MIT"]}"#, "license:ISC OR MIT"),
            (
                r#"{"license":["MIT and Apache-2.0","ISC"]}"#,
                "license:ISC OR (MIT AND Apache-2.0)",
            ),
            (
                r#"{"license":"(MIT or Apache-2.0)"}"#,
                "license:(MIT OR Apache-2.0)",
            ),
            (
                r#"{"license":["MIT","https://user:secret@example.org"]}"#,
                UNKNOWN_DECLARATION,
            ),
            (r#"{"license":"proprietary"}"#, UNKNOWN_DECLARATION),
            (r#"{"license":{"type":"MIT"}}"#, UNKNOWN_DECLARATION),
        ] {
            assert_eq!(
                collect_manifest_assertions("composer_json", manifest).unwrap(),
                [expected]
            );
        }
    }

    #[test]
    fn missing_fields_are_not_evidence_but_explicit_unreadable_fields_are() {
        for kind in ["package_json", "composer_json"] {
            for manifest in [
                "{}",
                r#"{"private":true,"name":"draft","dependencies":{"secret":"https://example.org"}}"#,
                r#"{"metadata":{"license":"MIT"}}"#,
            ] {
                assert!(
                    collect_manifest_assertions(kind, manifest)
                        .unwrap()
                        .is_empty()
                );
            }
            for manifest in [
                r#"{"license":null}"#,
                r#"{"license":""}"#,
                r#"{"license":[]}"#,
                r#"{"license":{"file":"secrets.txt","text":"private contents"}}"#,
            ] {
                assert_eq!(
                    collect_manifest_assertions(kind, manifest).unwrap(),
                    [UNKNOWN_DECLARATION]
                );
            }
        }
    }

    #[test]
    fn rejects_non_objects_duplicate_declarations_malformed_json_and_oversize() {
        for manifest in ["[]", "null", "\"MIT\""] {
            assert_eq!(
                collect_manifest_assertions("package_json", manifest),
                Err("JSON manifest must be an object")
            );
        }
        for manifest in [
            "{\"license\": \"secret",
            r#"{"license":"MIT","license":"ISC"}"#,
            r#"{"license":"MIT"} {"license":"ISC"}"#,
        ] {
            assert_eq!(
                collect_manifest_assertions("package_json", manifest),
                Err("malformed JSON manifest")
            );
        }
        let mut padded = "{}".to_owned();
        padded.extend(std::iter::repeat_n(' ', MAX_MANIFEST_BYTES - 2));
        assert!(
            collect_manifest_assertions("package_json", &padded)
                .unwrap()
                .is_empty()
        );
        padded.push(' ');
        assert_eq!(
            collect_manifest_assertions("package_json", &padded),
            Err("JSON manifest exceeds 65536 bytes")
        );
        assert_eq!(
            collect_manifest_assertions("pyproject_toml", "{}"),
            Err("unsupported JSON manifest kind")
        );
        let oversized = format!(
            r#"{{"license":"{}"}}"#,
            "A".repeat(MAX_EXPRESSION_BYTES + 1)
        );
        assert_eq!(
            collect_manifest_assertions("package_json", &oversized).unwrap(),
            [UNKNOWN_DECLARATION]
        );
        let alternatives = vec!["MIT"; MAX_ALTERNATIVES + 1];
        let oversized = serde_json::json!({ "license": alternatives }).to_string();
        assert_eq!(
            collect_manifest_assertions("composer_json", &oversized).unwrap(),
            [UNKNOWN_DECLARATION]
        );
    }
}
