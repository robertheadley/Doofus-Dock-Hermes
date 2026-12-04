//! Explicit operator-only read of a single project memory store.

use crate::memory_legacy::MemoryRecord;
use crate::{memory_neighbors, memory_store_read, memory_task_links, memory_urne};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const MAX_REQUEST_BYTES: usize = 16 * 1024;
const MAX_SCOPE_VALUE_BYTES: usize = 512;
const MAX_QUERY_BYTES: usize = 256;
const MAX_QUERY_WORDS: usize = 16;
const MAX_HITS: usize = 25;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u8,
    scope: Scope,
    query: Option<String>,
    neighbors: Option<NeighborRequest>,
    #[serde(default)]
    include_task_links: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NeighborRequest {
    record_id: String,
    max_hops: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    project: String,
    repository: Option<String>,
    workspace: Option<String>,
    branch: Option<String>,
    task: Option<String>,
    role: Option<String>,
    user: Option<String>,
}

fn scope_token_valid(value: &str) -> bool {
    !value.is_empty()
        && value == value.trim()
        && value.len() <= MAX_SCOPE_VALUE_BYTES
        && !value.chars().any(char::is_control)
}

impl Scope {
    fn as_map(&self) -> Result<BTreeMap<&'static str, &str>, &'static str> {
        let values = [
            ("project", Some(self.project.as_str())),
            ("repository", self.repository.as_deref()),
            ("workspace", self.workspace.as_deref()),
            ("branch", self.branch.as_deref()),
            ("task", self.task.as_deref()),
            ("role", self.role.as_deref()),
            ("user", self.user.as_deref()),
        ];
        let mut scope = BTreeMap::new();
        for (key, value) in values {
            if let Some(value) = value {
                if !scope_token_valid(value) {
                    return Err("invalid operator memory scope");
                }
                scope.insert(key, value);
            }
        }
        Ok(scope)
    }
}

fn in_scope(record: &BTreeMap<String, Option<String>>, trusted: &BTreeMap<&str, &str>) -> bool {
    // Require an exact project anchor. A record without a project association
    // never becomes readable just because it was copied to a project store.
    record.get("project").and_then(Option::as_deref) == trusted.get("project").copied()
        && trusted.contains_key("project")
        && record.iter().all(|(key, value)| {
            value
                .as_deref()
                .is_none_or(|value| trusted.get(key.as_str()).copied() == Some(value))
        })
}

fn currently_readable(record: &MemoryRecord, now: OffsetDateTime) -> bool {
    if !matches!(record.status.as_str(), "accepted" | "reaffirmed")
        || record.quarantined
        || record.provenance_status.as_deref() == Some("invalidated")
        // TTL parity is not established; do not expose time-limited records.
        || record.ttl.is_some()
    {
        return false;
    }
    OffsetDateTime::parse(&record.validity_from, &Rfc3339).is_ok_and(|start| start <= now)
        && record
            .validity_until
            .as_deref()
            .is_none_or(|end| OffsetDateTime::parse(end, &Rfc3339).is_ok_and(|end| now < end))
}

fn query_words(query: Option<&str>) -> Result<Vec<String>, &'static str> {
    let Some(query) = query else {
        return Ok(Vec::new());
    };
    if query.len() > MAX_QUERY_BYTES || query.chars().any(char::is_control) {
        return Err("invalid memory query");
    }
    let mut words = query
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>();
    words.sort_unstable();
    words.dedup();
    if words.is_empty() || words.len() > MAX_QUERY_WORDS {
        return Err("invalid number of memory query terms");
    }
    Ok(words)
}

fn lexical_score(record: &MemoryRecord, terms: &[String]) -> Option<usize> {
    let subject = record.subject.to_lowercase();
    let content = record.content.to_lowercase();
    let match_word = |text: &str, term: &str| {
        text.split(|character: char| !character.is_alphanumeric())
            .any(|word| word == term)
    };
    let mut score = 0;
    for term in terms {
        if match_word(&subject, term) {
            score += 2;
        } else if match_word(&content, term) {
            score += 1;
        } else {
            return None;
        }
    }
    Some(score)
}

/// Safe operator preview. Uses only the project's explicit legacy store, never
/// a profile, workspace discovery, SQLite index, or external agent memory hook.
pub fn run(root: &Path, input: impl Read, mut output: impl Write) -> Result<(), &'static str> {
    if !root.is_absolute() {
        return Err("memory project root must be explicit and absolute");
    }
    let mut bytes = Vec::new();
    input
        .take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read operator memory request")?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err("operator memory request exceeds byte limit");
    }
    let request: Request =
        serde_json::from_slice(&bytes).map_err(|_| "invalid operator memory request JSON")?;
    if request.schema_version != 1 {
        return Err("unsupported operator memory schema version");
    }
    let scope = request.scope.as_map()?;
    let task_for_links = if request.include_task_links {
        Some(
            scope
                .get("task")
                .copied()
                .ok_or("memory task links require an explicit task scope")?,
        )
    } else {
        None
    };
    let terms = query_words(request.query.as_deref())?;
    let records = memory_store_read::read_store(&root.join(".doofus").join("memory"))?;
    let now = OffsetDateTime::now_utc();
    let visible = records
        .into_iter()
        .filter(|record| in_scope(&record.scope, &scope) && currently_readable(record, now))
        .collect::<Vec<_>>();
    let mut hits = if terms.is_empty() {
        Vec::new()
    } else {
        visible
            .iter()
            .filter_map(|record| lexical_score(record, &terms).map(|score| (record, score)))
            .collect::<Vec<_>>()
    };
    hits.sort_unstable_by(|(a, score_a), (b, score_b)| score_b.cmp(score_a).then(a.id.cmp(&b.id)));
    hits.truncate(MAX_HITS);
    let mut graph = memory_urne::project(&visible)?;
    let neighbors = request
        .neighbors
        .as_ref()
        .map(|query| {
            memory_neighbors::neighbors(&graph, &query.record_id, query.max_hops.unwrap_or(1))
        })
        .transpose()?;
    if let Some(task_id) = task_for_links {
        memory_task_links::attach(root, task_id, &visible, &mut graph)?;
    }
    let mut result = json!({
        "schema_version": 1,
        "kind": "doofus_project_memory_preview",
        "recall_hits": hits.into_iter().map(|(record, score)| json!({
            "record_id": record.id, "score": score,
            "authority_source": record.authority_source, "authority_strength": record.authority_strength,
        })).collect::<Vec<_>>(),
        "urne": graph,
    });
    if let Some(neighbors) = neighbors {
        result["related_memory"] = neighbors;
    }
    serde_json::to_writer(&mut output, &result)
        .map_err(|_| "cannot write project memory preview")?;
    output
        .write_all(b"\n")
        .map_err(|_| "cannot finish project memory preview")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caller_must_match_project_and_every_record_restriction() {
        let mut scope = BTreeMap::from([("project", "one"), ("branch", "main")]);
        let record = BTreeMap::from([
            ("project".to_owned(), Some("one".to_owned())),
            ("branch".to_owned(), Some("main".to_owned())),
        ]);
        assert!(in_scope(&record, &scope));
        scope.insert("branch", "other");
        assert!(!in_scope(&record, &scope));
        scope.remove("branch");
        assert!(!in_scope(&record, &scope));
        assert!(!in_scope(&BTreeMap::new(), &scope));
    }

    #[test]
    fn query_terms_are_bounded_literal_and_deduplicated() {
        assert_eq!(
            query_words(Some("Build-order build")).unwrap(),
            ["build", "order"]
        );
        assert!(query_words(Some("...")).is_err());
        assert!(query_words(Some(&"x".repeat(MAX_QUERY_BYTES + 1))).is_err());
    }
}
