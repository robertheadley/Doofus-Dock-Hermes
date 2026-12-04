//! Read-only, single-subject JSON adapter for the native attribution core.

use crate::provenance::{Observation, conclude};
use crate::provenance_headers::collect_spdx_headers;
use crate::provenance_license_files::collect_license_file_assertion;
use crate::provenance_manifests::collect_manifest_assertions;
use crate::provenance_policy::{PolicyConfig, decide};
use serde::{Deserialize, Deserializer, de};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::{Read, Write};

const MAX_REQUEST_BYTES: usize = 1024 * 1024;
const MAX_INPUTS: usize = 128;
const MAX_LABEL_BYTES: usize = 256;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u8,
    subject_id: String,
    #[serde(default)]
    observations: Vec<InputObservation>,
    #[serde(default)]
    source_prefixes: Vec<SourcePrefix>,
    #[serde(default)]
    manifests: Vec<Manifest>,
    #[serde(default)]
    license_documents: Vec<LicenseDocument>,
    #[serde(default)]
    evaluate_policy: bool,
    #[serde(default, deserialize_with = "deserialize_policy")]
    policy: Option<PolicyConfig>,
}

fn deserialize_policy<'de, D: Deserializer<'de>>(
    input: D,
) -> Result<Option<PolicyConfig>, D::Error> {
    struct PolicyObject;
    impl<'de> de::Visitor<'de> for PolicyObject {
        type Value = Option<PolicyConfig>;

        fn expecting(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            output.write_str("a policy object")
        }

        fn visit_map<M: de::MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
            PolicyConfig::deserialize(de::value::MapAccessDeserializer::new(map)).map(Some)
        }
    }
    input.deserialize_map(PolicyObject)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputObservation {
    id: String,
    kind: String,
    assertion: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourcePrefix {
    source_id: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    source_id: String,
    format: String,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LicenseDocument {
    source_id: String,
    kind: LicenseDocumentKind,
    text: String,
}

#[derive(Deserialize)]
enum LicenseDocumentKind {
    #[serde(rename = "license_file")]
    License,
    #[serde(rename = "copying_file")]
    Copying,
    #[serde(rename = "notice_file")]
    Notice,
}

impl LicenseDocumentKind {
    fn as_str(&self) -> &'static str {
        match self {
            Self::License => "license_file",
            Self::Copying => "copying_file",
            Self::Notice => "notice_file",
        }
    }
}

struct Collected<'a> {
    id: String,
    source_id: &'a str,
    kind: &'static str,
    assertion: String,
}

fn observation_id(
    domain: &[u8],
    subject_id: &str,
    source_id: &str,
    index: usize,
    value: &str,
) -> String {
    let mut digest = Sha256::new();
    digest.update(domain);
    digest.update(subject_id.as_bytes());
    digest.update(b"\0");
    digest.update(source_id.as_bytes());
    digest.update(b"\0");
    digest.update((index as u64).to_be_bytes());
    digest.update(value.as_bytes());
    format!("ev:{:x}", digest.finalize())
}

fn valid_label(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= MAX_LABEL_BYTES
        && !value.chars().any(char::is_control)
}

fn inspect(request: Request) -> Result<Value, &'static str> {
    if request.schema_version != 1 {
        return Err("unsupported provenance request schema version");
    }
    if !valid_label(&request.subject_id) {
        return Err("invalid provenance subject identifier");
    }
    if request.observations.len() > MAX_INPUTS
        || request.source_prefixes.len() + request.manifests.len() + request.license_documents.len()
            > MAX_INPUTS
    {
        return Err("too many provenance inputs");
    }

    let mut source_ids = BTreeSet::new();
    let mut collected = Vec::new();
    for source in &request.source_prefixes {
        if !valid_label(&source.source_id) || !source_ids.insert(source.source_id.as_str()) {
            return Err("invalid or duplicate source identifier");
        }
        for (index, expression) in collect_spdx_headers(source.text.as_bytes())?
            .into_iter()
            .enumerate()
        {
            if request.observations.len() + collected.len() >= MAX_INPUTS {
                return Err("too many provenance observations");
            }
            collected.push(Collected {
                id: observation_id(
                    b"doofus-provenance-source-header-v1\0",
                    &request.subject_id,
                    &source.source_id,
                    index,
                    &expression,
                ),
                source_id: &source.source_id,
                kind: "source_header",
                assertion: format!("license:{expression}"),
            });
        }
    }
    for manifest in &request.manifests {
        if !valid_label(&manifest.source_id) || !source_ids.insert(manifest.source_id.as_str()) {
            return Err("invalid or duplicate source identifier");
        }
        for (index, assertion) in collect_manifest_assertions(&manifest.format, &manifest.text)?
            .into_iter()
            .enumerate()
        {
            if request.observations.len() + collected.len() >= MAX_INPUTS {
                return Err("too many provenance observations");
            }
            collected.push(Collected {
                id: observation_id(
                    b"doofus-provenance-manifest-v1\0",
                    &request.subject_id,
                    &manifest.source_id,
                    index,
                    &assertion,
                ),
                source_id: &manifest.source_id,
                kind: "manifest_declaration",
                assertion,
            });
        }
    }

    for document in &request.license_documents {
        if !valid_label(&document.source_id) || !source_ids.insert(document.source_id.as_str()) {
            return Err("invalid or duplicate source identifier");
        }
        if request.observations.len() + collected.len() >= MAX_INPUTS {
            return Err("too many provenance observations");
        }
        let kind = document.kind.as_str();
        let assertion = collect_license_file_assertion(kind, &document.text)?;
        let id = observation_id(
            b"doofus-provenance-license-document-v1\0",
            &request.subject_id,
            &document.source_id,
            0,
            &format!("{kind}:{assertion}"),
        );
        collected.push(Collected {
            id,
            source_id: &document.source_id,
            kind,
            assertion: assertion.to_owned(),
        });
    }

    let mut observations = request
        .observations
        .iter()
        .map(|item| Observation {
            id: &item.id,
            kind: &item.kind,
            assertion: &item.assertion,
        })
        .collect::<Vec<_>>();
    observations.extend(collected.iter().map(|item| Observation {
        id: &item.id,
        kind: item.kind,
        assertion: &item.assertion,
    }));
    let conclusion = conclude(&observations)?;
    let policy_recommendation = if request.evaluate_policy || request.policy.is_some() {
        let notice_ids = observations
            .iter()
            .filter(|item| item.kind == "notice_file")
            .map(|item| item.id)
            .collect::<Vec<_>>();
        let decision = decide(&conclusion, request.policy.as_ref(), &notice_ids)?;
        Some(
            serde_json::to_value(decision)
                .map_err(|_| "could not encode provenance policy recommendation")?,
        )
    } else {
        None
    };
    let mut report = json!({
        "schema_version": 1,
        "subject_id": request.subject_id,
        "collected_observations": collected.iter().map(|item| json!({
            "id": item.id, "source_id": item.source_id, "kind": item.kind, "assertion": item.assertion,
        })).collect::<Vec<_>>(),
        "conclusion": {
            "state": conclusion.state.as_str(),
            "license": conclusion.license,
            "evidence_ids": conclusion.evidence_ids,
            "conflicts": conclusion.conflicts,
        }
    });
    if let Some(decision) = policy_recommendation {
        report["policy_recommendation"] = decision;
    }
    Ok(report)
}

/// Read a bounded request from stdin and write one JSON report. Never opens a
/// file, records an authorization, or modifies the canonical evidence ledger.
pub fn run(input: impl Read, mut output: impl Write) -> Result<(), &'static str> {
    let mut bytes = Vec::new();
    input
        .take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "could not read provenance request")?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err("provenance request exceeds byte limit");
    }
    let request = serde_json::from_slice(&bytes).map_err(|_| "invalid provenance request JSON")?;
    let report = inspect(request)?;
    serde_json::to_writer(&mut output, &report).map_err(|_| "could not write provenance report")?;
    output
        .write_all(b"\n")
        .map_err(|_| "could not complete provenance report")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(value: Value) -> Value {
        let input = serde_json::to_vec(&value).unwrap();
        let mut output = Vec::new();
        run(input.as_slice(), &mut output).unwrap();
        serde_json::from_slice(&output).unwrap()
    }

    #[test]
    fn independent_observations_confirm_and_keep_stable_source_ids() {
        let input = json!({
            "schema_version": 1, "subject_id": "component:fixture",
            "observations": [{
                "id": format!("ev:{}", "a".repeat(64)),
                "kind": "manifest_declaration", "assertion": "license:MIT"
            }],
            "source_prefixes": [{
                "source_id": "src/lib.rs", "text": "// SPDX-License-Identifier: MIT\nfn answer() {}"
            }]
        });
        let output = report(input.clone());
        assert_eq!(report(input), output);
        assert_eq!(output["conclusion"]["state"], "confirmed");
        assert_eq!(output["conclusion"]["license"], "MIT");
        let id = &output["collected_observations"][0]["id"];
        assert!(id.as_str().unwrap().starts_with("ev:"));
        assert!(
            output["conclusion"]["evidence_ids"]
                .as_array()
                .unwrap()
                .contains(id)
        );
        assert!(!output.to_string().contains("fn answer"));
    }

    #[test]
    fn unsupported_schema_and_oversized_input_emit_no_conclusion() {
        let mut output = Vec::new();
        assert!(
            run(
                r#"{"schema_version":2,"subject_id":"sample"}"#.as_bytes(),
                &mut output
            )
            .is_err()
        );
        assert!(run(std::io::repeat(b' '), &mut output).is_err());
        assert!(output.is_empty());
    }

    #[test]
    fn null_and_duplicate_policy_entries_do_not_bypass_review_rules() {
        for policy in ["null", "[]", r#"{"prohibited":["MIT"],"prohibited":[]}"#] {
            let request = format!(
                r#"{{"schema_version":1,"subject_id":"sample","evaluate_policy":true,"policy":{policy}}}"#
            );
            let mut output = Vec::new();
            assert!(run(request.as_bytes(), &mut output).is_err());
            assert!(output.is_empty());
        }
    }

    #[test]
    fn malformed_or_duplicated_sources_emit_no_conclusion() {
        let input = json!({
            "schema_version": 1, "subject_id": "component:fixture",
            "source_prefixes": [
                {"source_id": "same", "text": "// SPDX-License-Identifier: MIT"},
                {"source_id": "same", "text": "// SPDX-License-Identifier: Apache-2.0"},
            ]
        });
        let mut output = Vec::new();
        assert!(run(input.to_string().as_bytes(), &mut output).is_err());
        assert!(output.is_empty());
    }
}
