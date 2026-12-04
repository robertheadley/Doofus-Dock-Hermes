//! Read-only audit, recovery preview, and scoped history of the original journal.

use crate::memory_legacy::{CanonicalField, MemoryRecord, canonical_fields, parse_record};
use crate::memory_store_read::{is_legacy_id, read_project_json};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

const MAX_JOURNAL_BYTES: usize = 8 * 1024 * 1024;
const MAX_LINE_BYTES: usize = 320 * 1024;
const MAX_EVENTS: usize = 8192;
const MAX_RECOVERY_CANDIDATES: usize = 128;
const MAX_HISTORY_VERSIONS: usize = 32;
pub(crate) const DEFAULT_HISTORY_VERSIONS: usize = 16;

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

pub(crate) struct VerifiedJournal {
    tip: Option<String>,
    records: BTreeMap<String, MemoryRecord>,
    checkpoint_verified: bool,
    recovery_ready: bool,
}

pub(crate) fn read(root: &Path) -> Result<Vec<u8>, &'static str> {
    let path = root
        .join(".doofus")
        .join("memory")
        .join("events")
        .join("events.jsonl");
    read_project_json(&path, MAX_JOURNAL_BYTES)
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

// Visit only verified record payloads; no caller may expose accumulated
// output until this walk has verified every event, including the suffix.
fn scan(
    bytes: &[u8],
    mut visit: impl FnMut(MemoryRecord, &'static str) -> Result<(), &'static str>,
) -> Result<Option<String>, &'static str> {
    if bytes.len() > MAX_JOURNAL_BYTES {
        return Err("legacy memory journal exceeds its byte limit");
    }
    let mut previous: Option<String> = None;
    let mut sequence = 0_u64;
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        if line.len() > MAX_LINE_BYTES || sequence as usize == MAX_EVENTS {
            return Err("legacy memory journal exceeds its event limit");
        }
        let line = line
            .strip_suffix(b"\n")
            .ok_or("legacy memory journal has a torn final line")?;
        // Framing is outside the event digest. Accept a single CR before LF
        // for Windows copies, but never discard whitespace within the event.
        let line = line.strip_suffix(b"\r").unwrap_or(line);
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
        let operation = match event["kind"].as_str() {
            Some("record.create") => Some("create"),
            Some("record.update") => Some("update"),
            Some("record.status_change") => Some("status_change"),
            Some("edge.add" | "edge.remove") if event["edge"].is_object() => None,
            Some("snapshot") => None,
            _ => return Err("unsupported legacy memory journal event kind"),
        };
        if let Some(operation) = operation {
            let record = parse_record(payload)
                .map_err(|_| "invalid authoritative record in legacy memory journal")?;
            if event["record_id"].as_str() != Some(record.id.as_str())
                || event["record_version"].as_u64() != Some(record.record_version)
            {
                return Err("legacy memory journal record identity or version does not match");
            }
            visit(record, operation)?;
        }
        previous = Some(event_hash);
    }
    Ok(previous)
}

// Classify repeated legacy record writes consistently across journal views.
fn advances(
    prior: &MemoryRecord,
    next: &MemoryRecord,
    require_monotonic: bool,
) -> Result<bool, &'static str> {
    match next.record_version.cmp(&prior.record_version) {
        std::cmp::Ordering::Equal if next.checksum != prior.checksum => {
            Err("legacy memory journal carries conflicting record versions")
        }
        std::cmp::Ordering::Less if require_monotonic => {
            Err("legacy memory journal record version regressed")
        }
        order => Ok(order.is_gt()),
    }
}

fn verify(
    bytes: &[u8],
    retain: impl Fn(&str) -> bool,
    require_monotonic: bool,
) -> Result<VerifiedJournal, &'static str> {
    let mut records: BTreeMap<String, MemoryRecord> = BTreeMap::new();
    let tip = scan(bytes, |record, _| {
        if !retain(&record.id) {
            return Ok(());
        }
        if let Some(prior) = records.get(&record.id)
            && !advances(prior, &record, require_monotonic)?
        {
            return Ok(());
        }
        records.insert(record.id.clone(), record);
        Ok(())
    })?;
    Ok(VerifiedJournal {
        tip,
        records,
        checkpoint_verified: false,
        recovery_ready: false,
    })
}

/// Show eligible versions for one known, currently readable disk record.
pub(crate) fn history(
    bytes: &[u8],
    disk: &MemoryRecord,
    limit: usize,
    eligible: impl Fn(&MemoryRecord) -> bool,
) -> Result<Value, &'static str> {
    if !(1..=MAX_HISTORY_VERSIONS).contains(&limit) {
        return Err("invalid memory history limit");
    }
    let permitted = |record: &MemoryRecord| {
        record.class == disk.class && record.scope == disk.scope && eligible(record)
    };
    let mut latest = None::<MemoryRecord>;
    let mut versions = VecDeque::with_capacity(limit);
    let mut truncated = false;
    scan(bytes, |record, operation| {
        if record.id != disk.id {
            return Ok(());
        }
        if let Some(prior) = &latest
            && !advances(prior, &record, true)?
        {
            return Ok(());
        }
        if record.record_version <= disk.record_version && permitted(&record) {
            if versions.len() == limit {
                versions.pop_front();
                truncated = true;
            }
            versions.push_back(json!({
                "record_version": record.record_version,
                "operation": operation,
                "status": record.status,
                "updated_at": record.updated_at,
                "matches_disk": record.record_version == disk.record_version && record.checksum == disk.checksum,
            }));
        }
        latest = Some(record);
        Ok(())
    })?;
    // A newer journal write can already restrict access even if the disk
    // still has the previous version. Suppress history without a reason.
    if latest.as_ref().is_some_and(|record| !permitted(record)) {
        versions.clear();
        truncated = false;
    }
    Ok(json!({
        "record_id": disk.id,
        "versions": versions.into_iter().rev().collect::<Vec<_>>(),
        "truncated": truncated,
    }))
}

/// Verify the one journal snapshot used by recall, audit and recovery.
pub(crate) fn inspect(
    bytes: &[u8],
    visible: &[&MemoryRecord],
    strict: bool,
    recovery: bool,
    expected_tip: Option<&str>,
) -> Result<VerifiedJournal, &'static str> {
    if let Some(tip) = expected_tip {
        let digest = tip.strip_prefix("sha256:").unwrap_or_default();
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err("memory journal requires a canonical trusted tip");
        }
    } else if recovery {
        return Err("memory recovery requires a trusted journal tip");
    }
    let ids = visible
        .iter()
        .map(|record| record.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut journal = verify(bytes, |id| recovery || ids.contains(id), strict || recovery)?;
    if let Some(tip) = expected_tip {
        if journal.tip.as_deref() != Some(tip) {
            return Err("legacy memory journal does not match the trusted tip");
        }
        journal.checkpoint_verified = true;
    }
    journal.recovery_ready = recovery;
    Ok(journal)
}

impl VerifiedJournal {
    pub(crate) fn backs(&self, disk: &MemoryRecord) -> bool {
        self.records.get(&disk.id).is_some_and(|record| {
            record.record_version == disk.record_version && record.checksum == disk.checksum
        })
    }

    pub(crate) fn backing_summary(&self) -> Value {
        json!({"mode": "journal_backed_only", "checkpoint_verified": self.checkpoint_verified})
    }

    pub(crate) fn audit(&self, visible: &[&MemoryRecord]) -> Value {
        let mut visible = visible.to_vec();
        visible.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        json!({
            "integrity": "consistent",
            "records": visible.into_iter().map(|record| {
                let status = if self.backs(record) {
                    "matched"
                } else if self.records.contains_key(&record.id) {
                    "different_from_recorded_write"
                } else {
                    "no_recorded_write"
                };
                json!({"record_id": record.id, "backing": status})
            }).collect::<Vec<_>>()
        })
    }

    // Preview the record side of legacy replay, never its edge mutations. Use all
    // materialized records for the identity check, including those we cannot show.
    // Filter the latest journal payload, not historical versions (which could
    // have an earlier, less restrictive scope or status).
    pub(crate) fn recovery(
        &self,
        records: &[MemoryRecord],
        eligible: impl Fn(&MemoryRecord) -> bool,
    ) -> Result<Value, &'static str> {
        if !self.recovery_ready {
            return Err("memory recovery requires a trusted journal tip");
        }
        let materialized = records
            .iter()
            .map(|r| (r.id.as_str(), r))
            .collect::<BTreeMap<_, _>>();
        let mut candidates = Vec::new();
        let mut truncated = false;
        for pending in self.records.values() {
            if !is_legacy_id(&pending.id) || !eligible(pending) {
                continue;
            }
            let (status, disk_version) = match materialized.get(pending.id.as_str()) {
                None => ("missing_record", None),
                Some(existing) if existing.class != pending.class || !eligible(existing) => {
                    continue;
                }
                Some(existing) if existing.record_version < pending.record_version => {
                    ("journal_version_ahead", Some(existing.record_version))
                }
                Some(existing)
                    if existing.record_version == pending.record_version
                        && existing.checksum != pending.checksum =>
                {
                    ("same_version_conflict", Some(existing.record_version))
                }
                Some(_) => continue,
            };
            if candidates.len() == MAX_RECOVERY_CANDIDATES {
                truncated = true;
                break;
            }
            candidates.push(json!({
                "record_id": pending.id,
                "status": status,
                "journal_version": pending.record_version,
                "disk_version": disk_version,
            }));
        }
        Ok(json!({ "tip_verified": true, "records": candidates, "truncated": truncated }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_journal_reports_consistency_without_claiming_backing() {
        let result = inspect(b"", &[], false, false, None).unwrap().audit(&[]);
        assert_eq!(result["integrity"], "consistent");
        assert_eq!(result["records"], json!([]));
    }

    #[test]
    fn refuses_torn_and_duplicate_event_input() {
        assert!(inspect(b"{}", &[], false, false, None).is_err());
        assert!(inspect(b"{\"seq\":1,\"seq\":1}\n", &[], false, false, None).is_err());
    }
}
