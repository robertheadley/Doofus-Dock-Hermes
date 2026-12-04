//! Compile caller-selected task evidence into a bounded, review-only packet.

use crate::context_output::{parse_lines, read_artifact};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MAX_ANCHORS: usize = 24;
const MAX_RADIUS: usize = 2;
const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;
const MIN_BUDGET: usize = 128;
const PACKET_ERROR: &str = "could not encode task context packet";

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Role {
    Planner,
    Implementer,
    Reviewer,
    Debugger,
    UiDesigner,
}

impl Role {
    fn byte_budget(self) -> usize {
        match self {
            Self::Implementer | Self::Debugger => 6144,
            Self::Planner | Self::Reviewer => 4096,
            Self::UiDesigner => 3072,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    artifact_sha256: String,
    line: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    role: Role,
    anchors: Vec<Anchor>,
    surrounding_lines: Option<usize>,
    byte_budget: Option<usize>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Selection {
    Selected,
    Surrounding,
}

#[derive(Serialize)]
struct Evidence<'a> {
    artifact_sha256: &'a str,
    line: usize,
    selection: Selection,
    text: &'a str,
}

struct BudgetedEvidence<'a> {
    current: usize,
    limit: usize,
    evidence: Vec<Evidence<'a>>,
}

impl<'a> BudgetedEvidence<'a> {
    fn new(limit: usize) -> Self {
        Self {
            current: 2,
            limit,
            evidence: Vec::new(),
        } // JSON array brackets.
    }

    fn append(&mut self, line: Evidence<'a>) -> Result<bool, &'static str> {
        let row = serde_json::to_vec(&line).map_err(|_| PACKET_ERROR)?;
        let required = row.len() + usize::from(!self.evidence.is_empty());
        if self.current + required > self.limit {
            return Ok(false);
        }
        self.current += required;
        self.evidence.push(line);
        Ok(true)
    }
}

/// Assemble only from verified artifacts of the current task. No source
/// data is elevated into instructions, written, or sent to a backend.
pub(crate) fn compile(
    root: &Path,
    task: &str,
    sources: &BTreeSet<&str>,
    request: Request,
) -> Result<Value, &'static str> {
    if !(1..=MAX_ANCHORS).contains(&request.anchors.len()) {
        return Err("task context packet requires between one and 24 anchors");
    }
    let radius = request.surrounding_lines.unwrap_or(0);
    if radius > MAX_RADIUS {
        return Err("task context surrounding line limit exceeded");
    }
    let role_limit = request.role.byte_budget();
    let budget = request.byte_budget.unwrap_or(role_limit);
    if !(MIN_BUDGET..=role_limit).contains(&budget) {
        return Err("invalid task context byte budget for this role");
    }

    // Read each selected source once. Even selections later skipped by the
    // output budget must refer to an attached, verified, readable artifact.
    let mut artifacts = BTreeMap::<&str, String>::new();
    let mut source_bytes = 0;
    for anchor in &request.anchors {
        if let std::collections::btree_map::Entry::Vacant(entry) =
            artifacts.entry(anchor.artifact_sha256.as_str())
        {
            let text = read_artifact(root, &anchor.artifact_sha256, sources)?;
            source_bytes += text.len();
            if source_bytes > MAX_SOURCE_BYTES {
                return Err("task context packet exceeds its source byte budget");
            }
            entry.insert(text);
        }
    }
    let lines = artifacts
        .iter()
        .map(|(&digest, text)| Ok((digest, parse_lines(text)?)))
        .collect::<Result<BTreeMap<_, _>, &'static str>>()?;
    let mut selected = Vec::new();
    let mut seen = BTreeSet::new();
    for anchor in &request.anchors {
        let digest = anchor.artifact_sha256.as_str();
        if !(1..=lines[digest].len()).contains(&anchor.line) {
            return Err("task context source line is unavailable");
        }
        if seen.insert((digest, anchor.line)) {
            selected.push((digest, anchor.line));
        }
    }

    let mut packet = BudgetedEvidence::new(budget);
    let mut kept = Vec::new();
    let mut omitted_selected = 0;
    let mut omitted_surrounding = 0;
    for (digest, line) in selected {
        if packet.append(Evidence {
            artifact_sha256: digest,
            line,
            selection: Selection::Selected,
            text: lines[digest][line - 1],
        })? {
            kept.push((digest, line));
        } else {
            omitted_selected += 1;
        }
    }
    // Caller order is priority. Nearby context never displaces a selected
    // line or leaks back in around an anchor that couldn't fit.
    for (digest, anchor) in kept {
        let source = &lines[digest];
        for step in 1..=radius {
            for line in [anchor.saturating_sub(step), anchor + step] {
                if !(1..=source.len()).contains(&line) || !seen.insert((digest, line)) {
                    continue;
                }
                if !packet.append(Evidence {
                    artifact_sha256: digest,
                    line,
                    selection: Selection::Surrounding,
                    text: source[line - 1],
                })? {
                    omitted_surrounding += 1;
                }
            }
        }
    }

    let mut result = json!({
        "operation": "compile_packet",
        "role": request.role,
        "content_treatment": "untrusted_evidence_only",
        "evidence_byte_budget": budget,
        "evidence_bytes": packet.current,
        "omitted_selected": omitted_selected,
        "omitted_surrounding": omitted_surrounding,
        "evidence": packet.evidence,
    });
    let mut digest = Sha256::new();
    digest.update(b"doofus-task-context-packet-v1\0");
    digest.update(task);
    digest.update(b"\0");
    digest.update(serde_json::to_vec(&result).map_err(|_| PACKET_ERROR)?);
    result["packet_sha256"] = json!(format!("{:x}", digest.finalize()));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unicode_evidence(line: usize) -> Evidence<'static> {
        Evidence {
            artifact_sha256: "0123456789abcdef",
            line,
            selection: Selection::Selected,
            text: "Café \"quote\"\ttab",
        }
    }

    #[test]
    fn byte_budget_counts_json_escapes_delimiters_and_utf8_exactly() {
        let exact = serde_json::to_vec(&vec![unicode_evidence(1), unicode_evidence(2)])
            .unwrap()
            .len();
        let mut enough = BudgetedEvidence::new(exact);
        assert!(enough.append(unicode_evidence(1)).unwrap());
        assert!(enough.append(unicode_evidence(2)).unwrap());
        assert_eq!(enough.current, exact);
        let mut short = BudgetedEvidence::new(exact - 1);
        assert!(short.append(unicode_evidence(1)).unwrap());
        assert!(!short.append(unicode_evidence(2)).unwrap());
        assert_eq!(
            short.current,
            serde_json::to_vec(&short.evidence).unwrap().len()
        );
    }
}
