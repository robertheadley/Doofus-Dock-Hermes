//! Read-only, task-bound paging of already-redacted terminal evidence.

use crate::{
    context_packet, context_task_search, memory_store_read::read_project_json,
    memory_task_links::task_outputs,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::Path;

pub(crate) const DIRECTORY: &str = ".doofus/context-artifacts";
const PREFIX: &str = ".doofus/context-artifacts/";
const SUFFIX: &str = ".txt#terminal-redacted-v1";
const MAX_REQUEST: usize = 4096;
pub(crate) const MAX_CONTENT: usize = 512 * 1024;
const MAX_ARTIFACTS: usize = 64;
const MAX_LINES: usize = 16384;
const MAX_LINE_BYTES: usize = 4096;
const PAGE_BYTES: usize = 8192;
const MAX_PAGE_LINES: usize = 32;
const MAX_SEARCH_HITS: usize = 64;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u8,
    task_id: String,
    select: Selection,
}

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
enum Selection {
    List,
    CompilePacket {
        packet: context_packet::Request,
    },
    SearchTask {
        query: String,
        max_hits: Option<usize>,
        cursor: Option<context_task_search::Cursor>,
    },
    Search {
        artifact_sha256: String,
        query: String,
        start_line: Option<usize>,
        max_hits: Option<usize>,
    },
    Page {
        artifact_sha256: String,
        start_line: Option<usize>,
        max_lines: Option<usize>,
    },
}

fn canonical_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn locator(digest: &str) -> String {
    format!("{PREFIX}{digest}{SUFFIX}")
}

fn declared_artifacts(outputs: &[Value]) -> Result<BTreeSet<&str>, &'static str> {
    let mut references = BTreeSet::new();
    for output in outputs {
        let Some(reference) = output
            .as_str()
            .and_then(|output| output.strip_prefix(PREFIX))
        else {
            continue;
        };
        let digest = reference
            .strip_suffix(SUFFIX)
            .filter(|digest| canonical_digest(digest))
            .ok_or("malformed task terminal context reference")?;
        references.insert(digest);
        if references.len() > MAX_ARTIFACTS {
            return Err("task terminal context exceeds its artifact limit");
        }
    }
    Ok(references)
}

pub(crate) fn read_artifact(
    root: &Path,
    digest: &str,
    declarations: &BTreeSet<&str>,
) -> Result<String, &'static str> {
    if !canonical_digest(digest) || !declarations.contains(digest) {
        return Err("task terminal context artifact is unavailable");
    }
    let path = root.join(DIRECTORY).join(format!("{digest}.txt"));
    let bytes = read_project_json(&path, MAX_CONTENT)?;
    if format!("{:x}", Sha256::digest(&bytes)) != digest {
        return Err("task terminal context artifact digest does not match");
    }
    String::from_utf8(bytes).map_err(|_| "task terminal context is not UTF-8")
}

pub(crate) fn parse_lines(text: &str) -> Result<Vec<&str>, &'static str> {
    let mut lines = Vec::new();
    for line in text.lines() {
        if lines.len() == MAX_LINES || line.len() > MAX_LINE_BYTES {
            return Err("task terminal context exceeds its line limits");
        }
        if line.chars().any(|c| {
            c != '\t'
                && (c.is_control()
                    || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        }) {
            return Err("task terminal context contains non-displayable control characters");
        }
        lines.push(line);
    }
    Ok(lines)
}

fn start_at(line: Option<usize>, count: usize) -> Result<usize, &'static str> {
    let offset = line
        .unwrap_or(1)
        .checked_sub(1)
        .ok_or("invalid terminal context start line")?;
    if offset > count {
        return Err("invalid terminal context start line");
    }
    Ok(offset)
}

fn page(
    lines: &[&str],
    from: Option<usize>,
    max_lines: Option<usize>,
) -> Result<Value, &'static str> {
    let start = start_at(from, lines.len())?;
    let limit = max_lines.unwrap_or(16);
    if !(1..=MAX_PAGE_LINES).contains(&limit) {
        return Err("invalid terminal context page size");
    }
    let mut bytes = 0;
    let mut rows = Vec::new();
    let mut next_line = None;
    for (index, text) in lines.iter().enumerate().skip(start) {
        if rows.len() == limit || bytes + text.len() > PAGE_BYTES {
            next_line = Some(index + 1);
            break;
        }
        rows.push(json!({"line": index + 1, "text": text}));
        bytes += text.len();
    }
    Ok(json!({"operation": "page", "lines": rows, "next_line": next_line}))
}

fn search(
    lines: &[&str],
    query: &str,
    from: Option<usize>,
    max_hits: Option<usize>,
) -> Result<Value, &'static str> {
    let start = start_at(from, lines.len())?;
    let limit = max_hits.unwrap_or(16);
    if !(1..=MAX_SEARCH_HITS).contains(&limit) {
        return Err("invalid terminal context search size");
    }
    if query.is_empty()
        || query.trim() != query
        || query.len() > 160
        || query.chars().any(char::is_control)
    {
        return Err("invalid literal terminal context query");
    }
    let query = query.to_ascii_lowercase();
    let mut hits = Vec::new();
    let mut next_line = None;
    for (index, text) in lines.iter().enumerate().skip(start) {
        if text.to_ascii_lowercase().contains(&query) {
            if hits.len() == limit {
                next_line = Some(index + 1);
                break;
            }
            hits.push(index + 1);
        }
    }
    Ok(json!({"operation": "search", "matching_lines": hits, "next_line": next_line}))
}

pub fn run(root: &Path, input: impl Read, mut output: impl Write) -> Result<(), &'static str> {
    if !root.is_absolute() {
        return Err("context project root must be explicit and absolute");
    }
    let mut bytes = Vec::new();
    input
        .take((MAX_REQUEST + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read terminal context request")?;
    if bytes.len() > MAX_REQUEST {
        return Err("terminal context request exceeds byte limit");
    }
    let request: Request =
        serde_json::from_slice(&bytes).map_err(|_| "invalid terminal context request")?;
    if request.schema_version != 1 {
        return Err("unsupported terminal context schema version");
    }
    let outputs = task_outputs(root, &request.task_id)?;
    let declarations = declared_artifacts(&outputs)?;
    let result = match request.select {
        Selection::List => {
            json!({"operation": "list", "declared_artifact_sha256": declarations})
        }
        Selection::CompilePacket { packet } => {
            context_packet::compile(root, &request.task_id, &declarations, packet)?
        }
        Selection::SearchTask {
            query,
            max_hits,
            cursor,
        } => context_task_search::search(
            root,
            &request.task_id,
            &declarations,
            &query,
            max_hits,
            cursor,
        )?,
        Selection::Search {
            artifact_sha256,
            query,
            start_line,
            max_hits,
        } => {
            let text = read_artifact(root, &artifact_sha256, &declarations)?;
            let mut result = search(&parse_lines(&text)?, &query, start_line, max_hits)?;
            result["artifact_sha256"] = json!(artifact_sha256);
            result
        }
        Selection::Page {
            artifact_sha256,
            start_line,
            max_lines,
        } => {
            let text = read_artifact(root, &artifact_sha256, &declarations)?;
            let mut result = page(&parse_lines(&text)?, start_line, max_lines)?;
            result["artifact_sha256"] = json!(artifact_sha256);
            result
        }
    };
    let envelope = json!({
        "schema_version": 1, "kind": "doofus_task_terminal_context",
        "task_id": request.task_id, "result": result,
    });
    let mut bytes =
        serde_json::to_vec(&envelope).map_err(|_| "cannot encode terminal context result")?;
    bytes.push(b'\n');
    output
        .write_all(&bytes)
        .map_err(|_| "cannot write terminal context result")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_literal_lines_and_resumes_at_the_next_match() {
        let lines = parse_lines("one\r\nWARN α\r\nnot it\nwarn β\n").unwrap();
        let first = search(&lines, "warn", None, Some(1)).unwrap();
        assert_eq!(first["matching_lines"], json!([2]));
        assert_eq!(first["next_line"], 4);
        assert_eq!(
            search(&lines, "warn", Some(4), Some(1)).unwrap()["matching_lines"],
            json!([4])
        );
    }

    #[test]
    fn pages_by_utf8_byte_budget_without_splitting_lines() {
        let large = "é".repeat(2000);
        let lines = vec![large.as_str(); 4];
        let first = page(&lines, None, Some(4)).unwrap();
        assert_eq!(first["lines"].as_array().unwrap().len(), 2);
        assert_eq!(first["next_line"], 3);
        assert_eq!(
            page(&lines, Some(3), None).unwrap()["next_line"],
            Value::Null
        );
    }

    #[test]
    fn ignores_unrelated_outputs_and_refuses_malformed_context_locators() {
        let digest = "1".repeat(64);
        let refs = vec![
            json!({"path":"private.log"}),
            json!(format!("{PREFIX}{digest}{SUFFIX}")),
        ];
        assert_eq!(
            declared_artifacts(&refs).unwrap(),
            BTreeSet::from([digest.as_str()])
        );
        assert!(
            declared_artifacts(&[json!(
                ".doofus/context-artifacts/../secret.txt#terminal-redacted-v1"
            )])
            .is_err()
        );
    }

    #[test]
    fn refuses_control_sequences_including_terminal_title_changes() {
        assert!(parse_lines("text\u{1b}]2;private\u{7}\n").is_err());
        assert!(parse_lines("text\rcarriage return\n").is_err());
        assert!(parse_lines("text\u{202e}other\n").is_err());
        assert!(parse_lines("plain\ttext\r\n").is_ok());
    }
}
