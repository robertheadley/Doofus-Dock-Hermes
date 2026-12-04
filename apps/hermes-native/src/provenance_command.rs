//! Read-only, single-subject JSON adapter for the native attribution core.

use crate::provenance::{Observation, conclude};
use crate::provenance_headers::collect_spdx_headers;
use serde::Deserialize;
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
    if request.observations.len() > MAX_INPUTS || request.source_prefixes.len() > MAX_INPUTS {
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
            let mut digest = Sha256::new();
            digest.update(b"doofus-provenance-source-header-v1\0");
            digest.update(request.subject_id.as_bytes());
            digest.update(b"\0");
            digest.update(source.source_id.as_bytes());
            digest.update(b"\0");
            digest.update((index as u64).to_be_bytes());
            digest.update(expression.as_bytes());
            let id = format!("ev:{:x}", digest.finalize());
            collected.push((id, &source.source_id, format!("license:{expression}")));
        }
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
    observations.extend(collected.iter().map(|(id, _, assertion)| Observation {
        id,
        kind: "source_header",
        assertion,
    }));
    let conclusion = conclude(&observations)?;
    Ok(json!({
        "schema_version": 1,
        "subject_id": request.subject_id,
        "collected_observations": collected.iter().map(|(id, source_id, assertion)| json!({
            "id": id, "source_id": source_id, "kind": "source_header", "assertion": assertion,
        })).collect::<Vec<_>>(),
        "conclusion": {
            "state": conclusion.state.as_str(),
            "license": conclusion.license,
            "evidence_ids": conclusion.evidence_ids,
            "conflicts": conclusion.conflicts,
        }
    }))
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
