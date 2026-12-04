//! Explicit operator-only read of a single project memory store.

use crate::memory_legacy::MemoryRecord;
use crate::{memory_journal, memory_neighbors, memory_store_read, memory_task_links, memory_urne};
use serde::Deserialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::Path;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const MAX_REQUEST_BYTES: usize = 16 * 1024;
const MAX_SCOPE_VALUE_BYTES: usize = 512;
const MAX_QUERY_BYTES: usize = 256;
const MAX_QUERY_WORDS: usize = 16;
const MAX_HITS: usize = 25;
const MAX_CONFLICT_PAIRS: usize = 128;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u8,
    scope: Scope,
    query: Option<String>,
    neighbors: Option<NeighborRequest>,
    #[serde(default)]
    include_task_links: bool,
    #[serde(default)]
    include_conflicts: bool,
    #[serde(default)]
    audit_journal: bool,
    journal_backing: Option<JournalBackingRequest>,
    recovery_preview: Option<RecoveryRequest>,
    history: Option<HistoryRequest>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JournalBackingRequest {
    expected_tip: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoryRequest {
    record_id: String,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryRequest {
    expected_tip: String,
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

#[derive(Debug, PartialEq, Eq)]
struct LexicalMatch {
    subject_terms: usize,
    content_terms: usize,
}

impl LexicalMatch {
    fn score(&self) -> usize {
        2 * self.subject_terms + self.content_terms
    }
}

fn lexical_match(subject: &str, content: &str, terms: &[String]) -> Option<LexicalMatch> {
    let subject = subject.to_lowercase();
    let content = content.to_lowercase();
    let match_word = |text: &str, term: &str| {
        text.split(|character: char| !character.is_alphanumeric())
            .any(|word| word == term)
    };
    let mut matched = LexicalMatch {
        subject_terms: 0,
        content_terms: 0,
    };
    for term in terms {
        if match_word(&subject, term) {
            matched.subject_terms += 1;
        } else if match_word(&content, term) {
            matched.content_terms += 1;
        } else {
            return None;
        }
    }
    Some(matched)
}

fn declared_conflicts<'a>(
    records: impl IntoIterator<Item = (&'a str, &'a [(String, String)])>,
    limit: usize,
) -> serde_json::Value {
    let visible: BTreeMap<_, _> = records.into_iter().collect();
    let mut pairs = BTreeMap::<(&str, &str), BTreeSet<(&str, &str)>>::new();
    let mut truncated = false;
    for (&id, edges) in &visible {
        for (relation, target) in *edges {
            let target = target.as_str();
            if !matches!(relation.as_str(), "conflicts_with" | "contradicts")
                || target == id
                || !visible.contains_key(target)
            {
                continue;
            }
            let pair = if id < target {
                (id, target)
            } else {
                (target, id)
            };
            if !pairs.contains_key(&pair) && pairs.len() == limit {
                truncated = true;
                if pairs.last_key_value().is_none_or(|(last, _)| pair >= *last) {
                    continue;
                }
                pairs.pop_last();
            }
            pairs.entry(pair).or_default().insert((id, relation));
        }
    }
    json!({
        "pairs": pairs.into_iter().map(|((left, right), declarations)| json!({
            "record_ids": [left, right],
            "declarations": declarations.into_iter().map(|(record_id, relation)| {
                json!({"record_id": record_id, "relation": relation})
            }).collect::<Vec<_>>()
        })).collect::<Vec<_>>(),
        "truncated": truncated
    })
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
    let eligible =
        |record: &MemoryRecord| in_scope(&record.scope, &scope) && currently_readable(record, now);
    let history_anchor = request
        .history
        .as_ref()
        .map(|history| {
            records
                .iter()
                .find(|record| record.id == history.record_id && eligible(record))
                .ok_or("memory history record is unavailable")
        })
        .transpose()?;
    let strict = request.journal_backing.is_some();
    let recovery = request.recovery_preview.is_some();
    let strict_tip = request
        .journal_backing
        .as_ref()
        .and_then(|backing| backing.expected_tip.as_deref());
    let recovery_tip = request
        .recovery_preview
        .as_ref()
        .map(|preview| preview.expected_tip.as_str());
    if let (Some(left), Some(right)) = (strict_tip, recovery_tip)
        && left != right
    {
        return Err("memory journal checkpoints disagree");
    }
    let journal = (strict || request.audit_journal || recovery || request.history.is_some())
        .then(|| memory_journal::read(root))
        .transpose()?;
    let inspected = if let Some(journal) = &journal
        && (strict || request.audit_journal || recovery)
    {
        let eligible_records = records
            .iter()
            .filter(|record| eligible(record))
            .collect::<Vec<_>>();
        Some(memory_journal::inspect(
            journal,
            &eligible_records,
            strict,
            recovery,
            strict_tip.or(recovery_tip),
        )?)
    } else {
        None
    };
    let visible_record = |record: &MemoryRecord| {
        eligible(record)
            && (!strict
                || inspected
                    .as_ref()
                    .is_some_and(|journal| journal.backs(record)))
    };
    let recovery_preview = inspected
        .as_ref()
        .filter(|_| recovery)
        .map(|journal| journal.recovery(&records, eligible))
        .transpose()?;
    let journal_audit = inspected
        .as_ref()
        .filter(|_| request.audit_journal)
        .map(|journal| {
            let visible = records
                .iter()
                .filter(|record| visible_record(record))
                .collect::<Vec<_>>();
            journal.audit(&visible)
        });
    let history = if let Some((query, anchor)) = request.history.zip(history_anchor) {
        if !visible_record(anchor) {
            return Err("memory history record is unavailable");
        }
        let bytes = journal.as_deref().ok_or("memory journal was not read")?;
        Some(memory_journal::history(
            bytes,
            anchor,
            query
                .limit
                .unwrap_or(memory_journal::DEFAULT_HISTORY_VERSIONS),
            eligible,
        )?)
    } else {
        None
    };
    let visible = records
        .into_iter()
        .filter(visible_record)
        .collect::<Vec<_>>();
    let mut hits = if terms.is_empty() {
        Vec::new()
    } else {
        visible
            .iter()
            .filter_map(|record| {
                lexical_match(&record.subject, &record.content, &terms)
                    .map(|matched| (record, matched))
            })
            .collect::<Vec<_>>()
    };
    hits.sort_unstable_by(|(a, ma), (b, mb)| mb.score().cmp(&ma.score()).then(a.id.cmp(&b.id)));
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
        "recall_hits": hits.into_iter().map(|(record, matched)| json!({
            "record_id": record.id, "score": matched.score(),
            "authority_source": record.authority_source, "authority_strength": record.authority_strength,
            "match_explanation": {
                "subject_terms": matched.subject_terms, "content_terms": matched.content_terms,
                "recorded_authority_used_for_scoring": false
            }
        })).collect::<Vec<_>>(),
        "urne": graph,
    });
    if let Some(neighbors) = neighbors {
        result["related_memory"] = neighbors;
    }
    if request.include_conflicts {
        result["declared_conflicts"] = declared_conflicts(
            visible
                .iter()
                .map(|record| (record.id.as_str(), record.edges.as_slice())),
            MAX_CONFLICT_PAIRS,
        );
    }
    if let Some(journal) = inspected.filter(|_| strict) {
        result["journal_backing"] = journal.backing_summary();
    }
    if let Some(preview) = recovery_preview {
        result["recovery_preview"] = preview;
    }
    if let Some(audit) = journal_audit {
        result["journal_audit"] = audit;
    }
    if let Some(history) = history {
        result["memory_history"] = history;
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
    fn lexical_explanation_counts_best_field_once_per_term() {
        let terms = query_words(Some("package evidence")).unwrap();
        let matched = lexical_match("Package build", "Package and evidence", &terms).unwrap();
        assert_eq!(
            matched,
            LexicalMatch {
                subject_terms: 1,
                content_terms: 1
            }
        );
        assert_eq!(matched.score(), 3);
        assert!(lexical_match("packager", "evidence", &terms).is_none());
    }

    #[test]
    fn only_visible_explicit_conflicts_survive_and_inverse_declarations_merge() {
        let a = [
            ("conflicts_with".to_owned(), "visible.b".to_owned()),
            ("contradicts".to_owned(), "hidden.c".to_owned()),
            ("conflicts_with".to_owned(), "visible.a".to_owned()),
        ];
        let b = [("contradicts".to_owned(), "visible.a".to_owned())];
        let report = declared_conflicts([("visible.a", &a[..]), ("visible.b", &b[..])], 4);
        assert_eq!(
            report["pairs"][0]["record_ids"],
            json!(["visible.a", "visible.b"])
        );
        assert_eq!(
            report["pairs"][0]["declarations"].as_array().unwrap().len(),
            2
        );
        assert_eq!(report["pairs"].as_array().unwrap().len(), 1);
        assert_eq!(report["truncated"], false);
        assert!(!report.to_string().contains("hidden.c"));
    }

    #[test]
    fn conflict_bound_keeps_canonical_order_and_signals_truncation() {
        let a = [
            ("conflicts_with".to_owned(), "last.c".to_owned()),
            ("conflicts_with".to_owned(), "mid.b".to_owned()),
        ];
        let report = declared_conflicts(
            [("first.a", &a[..]), ("mid.b", &[][..]), ("last.c", &[][..])],
            1,
        );
        assert_eq!(
            report["pairs"][0]["record_ids"],
            json!(["first.a", "last.c"])
        );
        assert_eq!(report["truncated"], true);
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
