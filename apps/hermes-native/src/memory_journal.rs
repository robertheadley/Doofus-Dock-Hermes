//! Read-only verification of the original project journal. No replay or writes.

use crate::memory_legacy::{CanonicalField, MemoryRecord, canonical_fields, parse_record};
use crate::memory_store_read::read_project_json;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MAX_JOURNAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_LINE_BYTES: usize = 320 * 1024;
const MAX_EVENTS: usize = 8192;

const EVENT_KEYS: &[&str] = &[
    "by",
    "edge",
    "hash",
    "kind",
    "payload",
    "payload_hash",
    "prev_hash",
    "record_id",
    "record_version",
    "root",
    "seq",
    "ts",
];

/// Audit a caller-selected quiescent project's journal and only report backing
/// for currently visible records; this is consistency evidence, not authority.
pub fn audit(root: &Path, visible: &[MemoryRecord]) -> Result<Value, &'static str> {
    let path = root
        .join(".doofus")
        .join("memory")
        .join("events")
        .join("events.jsonl");
    let bytes = read_project_json(&path, MAX_JOURNAL_BYTES)?;
    audit_bytes(&bytes, visible)
}

fn hash(chunks: &[&[u8]]) -> String {
    let mut digest = Sha256::new();
    for chunk in chunks {
        digest.update(chunk);
    }
    format!("sha256:{:x}", digest.finalize())
}

fn canonical_object_value<'a>(
    fields: &BTreeMap<String, CanonicalField>,
    key: &str,
    line: &'a [u8],
    data: &Value,
) -> Result<&'a [u8], &'static str> {
    match &data[key] {
        Value::Null => Ok(b"{}"),
        Value::Object(_) => Ok(&line[fields[key].value.clone()]),
        _ => Err("invalid legacy memory journal payload shape"),
    }
}

fn audit_bytes(bytes: &[u8], visible: &[MemoryRecord]) -> Result<Value, &'static str> {
    if bytes.len() > MAX_JOURNAL_BYTES {
        return Err("legacy memory journal exceeds its byte limit");
    }
    let visible_ids = visible
        .iter()
        .map(|record| record.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut backed = BTreeMap::<String, (u64, String)>::new();
    let mut previous: Option<String> = None;
    let mut sequence = 0_u64;
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        if line.len() > MAX_LINE_BYTES || sequence as usize == MAX_EVENTS {
            return Err("legacy memory journal exceeds its event limit");
        }
        let line = line
            .strip_suffix(b"\n")
            .ok_or("legacy memory journal has a torn final line")?;
        let fields = canonical_fields(line).map_err(|_| "malformed legacy memory journal event")?;
        if fields.len() != EVENT_KEYS.len()
            || EVENT_KEYS.iter().any(|&key| !fields.contains_key(key))
        {
            return Err("unsupported legacy memory journal event schema");
        }
        let event: Value =
            serde_json::from_slice(line).map_err(|_| "malformed legacy memory journal event")?;
        sequence += 1;
        if event["seq"].as_u64() != Some(sequence) || event["root"].as_str() != Some("project") {
            return Err("legacy project memory journal sequence or root does not match");
        }
        let valid_previous = match &previous {
            Some(prior) => event["prev_hash"].as_str() == Some(prior.as_str()),
            None => event["prev_hash"].is_null(),
        };
        if !valid_previous {
            return Err("legacy memory journal chain link is invalid");
        }
        let hash_member = &fields["hash"].member;
        let event_hash = hash(&[&line[..hash_member.start], &line[hash_member.end..]]);
        let payload = canonical_object_value(&fields, "payload", line, &event)?;
        let edge = canonical_object_value(&fields, "edge", line, &event)?;
        if event["hash"].as_str() != Some(event_hash.as_str())
            || event["payload_hash"].as_str() != Some(hash(&[payload, edge]).as_str())
        {
            return Err("legacy memory journal event or payload hash does not match");
        }
        if event["by"].as_str().is_none_or(str::is_empty)
            || event["ts"].as_str().is_none_or(str::is_empty)
        {
            return Err("legacy memory journal event is missing writer metadata");
        }
        match event["kind"].as_str() {
            Some("record.create" | "record.update" | "record.status_change") => {
                let record = parse_record(payload)
                    .map_err(|_| "invalid authoritative record in legacy memory journal")?;
                if event["record_id"].as_str() != Some(record.id.as_str())
                    || event["record_version"].as_u64() != Some(record.record_version)
                {
                    return Err("legacy memory journal record identity or version does not match");
                }
                if visible_ids.contains(record.id.as_str()) {
                    match backed.get(&record.id) {
                        Some((version, checksum))
                            if *version == record.record_version
                                && checksum != &record.checksum =>
                        {
                            return Err(
                                "legacy memory journal carries conflicting record versions",
                            );
                        }
                        Some((version, _)) if *version >= record.record_version => {}
                        _ => {
                            backed.insert(record.id, (record.record_version, record.checksum));
                        }
                    }
                }
            }
            Some("edge.add" | "edge.remove") if event["edge"].is_object() => {}
            Some("snapshot") => {}
            _ => return Err("unsupported legacy memory journal event kind"),
        }
        previous = Some(event_hash);
    }

    let mut visible = visible.iter().collect::<Vec<_>>();
    visible.sort_unstable_by(|a, b| a.id.cmp(&b.id));
    Ok(json!({
        "integrity": "consistent",
        "records": visible.into_iter().map(|record| {
            let status = match backed.get(&record.id) {
                Some((version, checksum)) if *version == record.record_version && checksum == &record.checksum => "matched",
                Some(_) => "different_from_recorded_write",
                None => "no_recorded_write",
            };
            json!({"record_id": record.id, "backing": status})
        }).collect::<Vec<_>>()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_journal_reports_consistency_without_claiming_backing() {
        let result = audit_bytes(b"", &[]).unwrap();
        assert_eq!(result["integrity"], "consistent");
        assert_eq!(result["records"], json!([]));
    }

    #[test]
    fn refuses_torn_and_duplicate_event_input() {
        assert!(audit_bytes(b"{}", &[]).is_err());
        assert!(audit_bytes(b"{\"seq\":1,\"seq\":1}\n", &[]).is_err());
    }
}
