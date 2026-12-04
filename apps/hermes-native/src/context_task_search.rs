//! Ephemeral FTS5 over verified terminal artifacts from one canonical task.

use crate::context_output::{parse_lines, read_artifact};
use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::Path;

const MAX_CORPUS_BYTES: usize = 8 * 1024 * 1024;
const MAX_CORPUS_LINES: usize = 65_536;
const DEFAULT_HITS: usize = 20;
const MAX_HITS: usize = 64;
const MAX_TERMS: usize = 12;
const INDEX_ERROR: &str = "task terminal search could not build its in-memory FTS5 index";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cursor {
    snapshot_sha256: String,
    offset: usize,
}

// FTS5 receives a parameterized AND expression made exclusively from
// literal words. No caller-supplied query syntax reaches the FTS parser.
fn query_expression(query: &str) -> Result<String, &'static str> {
    if query.len() > 160 || query.chars().any(char::is_control) {
        return Err("invalid task terminal search query");
    }
    let terms = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect::<BTreeSet<_>>();
    if !(1..=MAX_TERMS).contains(&terms.len()) {
        return Err("task terminal search requires one to twelve literal terms");
    }
    Ok(terms
        .iter()
        .map(|term| format!("\"{term}\""))
        .collect::<Vec<_>>()
        .join(" AND "))
}

fn snapshot(task: &str, expression: &str, sources: &BTreeSet<&str>) -> String {
    let mut digest = Sha256::new();
    digest.update(b"doofus-task-terminal-fts5-v1\0");
    digest.update(task);
    digest.update(b"\0");
    digest.update(expression);
    for source in sources {
        digest.update(b"\0");
        digest.update(source);
    }
    format!("{:x}", digest.finalize())
}

pub(crate) fn search(
    root: &Path,
    task: &str,
    sources: &BTreeSet<&str>,
    query: &str,
    limit: Option<usize>,
    cursor: Option<Cursor>,
) -> Result<Value, &'static str> {
    let expression = query_expression(query)?;
    let limit = limit.unwrap_or(DEFAULT_HITS);
    if !(1..=MAX_HITS).contains(&limit) {
        return Err("invalid task terminal search page size");
    }
    let snapshot_sha256 = snapshot(task, &expression, sources);
    let offset = match cursor {
        Some(cursor)
            if cursor.offset > 0
                && cursor.offset <= MAX_CORPUS_LINES
                && cursor.snapshot_sha256 == snapshot_sha256 =>
        {
            cursor.offset
        }
        Some(_) => {
            return Err(
                "task terminal search cursor no longer matches this query and task snapshot",
            );
        }
        None => 0,
    };

    // No disk-backed SQLite file, profile-wide index, or second authority.
    // Force temporaries into memory even for the ranked SQL sort.
    let mut db = Connection::open_in_memory().map_err(|_| INDEX_ERROR)?;
    db.execute_batch(
        "
        PRAGMA temp_store=MEMORY;
        CREATE VIRTUAL TABLE terminal USING fts5(
            text, digest UNINDEXED, line UNINDEXED, tokenize='unicode61'
        );
    ",
    )
    .map_err(|_| INDEX_ERROR)?;
    let mut corpus_bytes = 0;
    let mut corpus_lines = 0;
    let tx = db.transaction().map_err(|_| INDEX_ERROR)?;
    {
        let mut insert = tx
            .prepare("INSERT INTO terminal(text, digest, line) VALUES (?1, ?2, ?3)")
            .map_err(|_| INDEX_ERROR)?;
        for digest in sources {
            let text = read_artifact(root, digest, sources)?;
            let lines = parse_lines(&text)?;
            corpus_bytes += text.len();
            corpus_lines += lines.len();
            if corpus_bytes > MAX_CORPUS_BYTES || corpus_lines > MAX_CORPUS_LINES {
                return Err("task terminal search exceeds its corpus budget");
            }
            for (index, line) in lines.into_iter().enumerate() {
                if !line.trim().is_empty() {
                    insert
                        .execute(params![line, digest, (index + 1) as u32])
                        .map_err(|_| INDEX_ERROR)?;
                }
            }
        }
    }
    tx.commit().map_err(|_| INDEX_ERROR)?;

    let mut statement = db
        .prepare(
            "
        SELECT digest, line
        FROM terminal
        WHERE terminal MATCH ?1
        ORDER BY bm25(terminal), digest COLLATE BINARY, CAST(line AS INTEGER)
        LIMIT ?2 OFFSET ?3
    ",
        )
        .map_err(|_| INDEX_ERROR)?;
    let rows = statement
        .query_map(
            params![expression, (limit + 1) as u32, offset as u32],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?)),
        )
        .map_err(|_| INDEX_ERROR)?;
    let mut results = Vec::new();
    for row in rows {
        let (digest, line) = row.map_err(|_| INDEX_ERROR)?;
        results.push(json!({"artifact_sha256": digest, "line": line}));
    }
    let next_cursor = (results.len() > limit).then(|| {
        results.truncate(limit);
        json!({"snapshot_sha256": snapshot_sha256, "offset": offset + limit})
    });

    Ok(json!({
        "operation": "search_task",
        "engine": "fts5",
        "matches": results,
        "next_cursor": next_cursor,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_never_becomes_native_fts_query_syntax() {
        assert_eq!(
            query_expression("build OR \"warnings*\"").unwrap(),
            r#""build" AND "or" AND "warnings""#
        );
        assert!(query_expression("**{}").is_err());
        assert!(query_expression("warn\nBuild").is_err());
    }

    #[test]
    fn pagination_is_bound_to_the_scoped_artifact_set_and_terms() {
        let sources = BTreeSet::from(["a", "b"]);
        let other = BTreeSet::from(["a"]);
        let same = snapshot("task", "build", &sources);
        assert_ne!(same, snapshot("other", "build", &sources));
        assert_ne!(same, snapshot("task", "warning", &sources));
        assert_ne!(same, snapshot("task", "build", &other));
    }
}
