//! Read-only view of checksum-verified legacy Doofus memory records.

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

pub const MAX_RECORD_BYTES: usize = 256 * 1024;

pub fn is_legacy_id(id: &str) -> bool {
    #[cfg(windows)]
    {
        let stem = id.split('.').next().unwrap_or_default();
        if matches!(stem, "con" | "prn" | "aux" | "nul")
            || stem
                .strip_prefix("com")
                .or_else(|| stem.strip_prefix("lpt"))
                .is_some_and(|digit| matches!(digit.as_bytes(), [b'1'..=b'9']))
        {
            return false;
        }
    }
    let bytes = id.as_bytes();
    (3..=128).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(byte))
}
const MAX_DEPTH: usize = 40;
const MAX_EDGES: usize = 1_024;
const BAD_FORMAT: &str = "legacy memory JSON is not compact, sorted canonical data";
const BAD_SCHEMA: &str = "invalid legacy memory record schema";

const SCOPES: &[&str] = &[
    "user",
    "workspace",
    "project",
    "repository",
    "branch",
    "task",
    "role",
];
const CLASSES: &[&str] = &[
    "declarative",
    "episodic",
    "procedural",
    "preference",
    "structural",
    "operational",
];
const STATUSES: &[&str] = &[
    "candidate",
    "accepted",
    "reaffirmed",
    "rejected",
    "superseded",
    "expired",
    "archived",
    "quarantined",
];
const SOURCES: &[&str] = &[
    "user",
    "project",
    "agent",
    "repository",
    "test",
    "tool_output",
    "document",
    "model",
    "imported",
];
const STRENGTHS: &[&str] = &["explicit", "verified", "inferred", "observed", "derived"];
const CREATORS: &[&str] = &[
    "user",
    "agent",
    "planner",
    "implementer",
    "reviewer",
    "debugger",
    "ui-designer",
    "imported",
];
const RELATIONS: &[&str] = &[
    "motivates",
    "supports",
    "conflicts_with",
    "supersedes",
    "rejected_because",
    "implemented_by",
    "located_in",
    "depends_on",
    "calls",
    "imports",
    "extends",
    "implements",
    "references",
    "tested_by",
    "validated_by",
    "failed_during",
    "corrected_by",
    "regressed_after",
    "derived_from",
    "mentioned_in",
    "applies_to",
    "contradicts",
    "reaffirms",
    "planned_by",
    "assigned_to",
    "blocks",
    "unblocks",
    "completed_by",
];
const BASIS_TYPES: &[&str] = &[
    "evidence",
    "requirement",
    "plan",
    "plan_revision",
    "artifact",
    "file",
    "symbol",
    "decision",
    "other",
];

/// Sourced values from a single legacy record, not a new authoritative record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryRecord {
    pub id: String,
    pub record_type: String,
    pub class: String,
    pub subject: String,
    pub content: String,
    pub status: String,
    pub authority_source: String,
    pub authority_strength: String,
    pub validity_from: String,
    pub validity_until: Option<String>,
    pub updated_at: String,
    pub ttl: Option<u64>,
    pub quarantined: bool,
    pub scope: BTreeMap<String, Option<String>>,
    pub edges: Vec<(String, String)>,
    pub record_version: u64,
    pub checksum: String,
    pub provenance_status: Option<String>,
}

pub struct CanonicalField {
    pub member: Range<usize>,
    pub value: Range<usize>,
}

struct CanonicalScan<'a> {
    bytes: &'a [u8],
    pos: usize,
    fields: BTreeMap<String, CanonicalField>,
}

impl CanonicalScan<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn consume(&mut self, byte: u8) -> bool {
        if self.peek() != Some(byte) {
            return false;
        }
        self.pos += 1;
        true
    }

    fn expect(&mut self, byte: u8) -> Result<(), &'static str> {
        self.consume(byte).then_some(()).ok_or(BAD_FORMAT)
    }

    fn string(&mut self) -> Result<String, &'static str> {
        let start = self.pos;
        self.expect(b'"')?;
        loop {
            match self.peek() {
                Some(b'"') => {
                    self.pos += 1;
                    let raw = &self.bytes[start..self.pos];
                    let parsed: String = serde_json::from_slice(raw).map_err(|_| BAD_FORMAT)?;
                    // Python's writer uses ensure_ascii=False and the same
                    // mandatory JSON escapes. Refuse alternate spellings.
                    if serde_json::to_string(&parsed)
                        .map_err(|_| BAD_FORMAT)?
                        .as_bytes()
                        != raw
                    {
                        return Err(BAD_FORMAT);
                    }
                    return Ok(parsed);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    self.peek().ok_or(BAD_FORMAT)?;
                    self.pos += 1;
                }
                Some(0..=31) | None => return Err(BAD_FORMAT),
                Some(_) => self.pos += 1,
            }
        }
    }

    fn value(&mut self, depth: usize) -> Result<(), &'static str> {
        if depth > MAX_DEPTH {
            return Err(BAD_FORMAT);
        }
        match self.peek() {
            Some(b'{') => self.object(depth),
            Some(b'[') => {
                self.pos += 1;
                if self.consume(b']') {
                    return Ok(());
                }
                loop {
                    self.value(depth + 1)?;
                    if self.consume(b']') {
                        return Ok(());
                    }
                    self.expect(b',')?;
                }
            }
            Some(b'"') => self.string().map(|_| ()),
            Some(b't') => self.literal(b"true"),
            Some(b'f') => self.literal(b"false"),
            Some(b'n') => self.literal(b"null"),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(BAD_FORMAT),
        }
    }

    fn literal(&mut self, token: &[u8]) -> Result<(), &'static str> {
        if !self.bytes[self.pos..].starts_with(token) {
            return Err(BAD_FORMAT);
        }
        self.pos += token.len();
        Ok(())
    }

    fn digits(&mut self) -> &[u8] {
        let start = self.pos;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.pos += 1;
        }
        &self.bytes[start..self.pos]
    }

    fn number(&mut self) -> Result<(), &'static str> {
        let negative = self.consume(b'-');
        let digits = self.digits();
        if digits.is_empty() || (digits.len() > 1 && digits[0] == b'0') {
            return Err(BAD_FORMAT);
        }
        let zero = digits == b"0";
        let one_significand_digit = digits.len() == 1;
        let fraction = self.consume(b'.');
        if fraction {
            let places = self.digits();
            if places.is_empty() || (places.len() > 1 && places.last() == Some(&b'0')) {
                return Err(BAD_FORMAT);
            }
        }
        if self.consume(b'e') {
            if zero || !one_significand_digit || !(self.consume(b'+') || self.consume(b'-')) {
                return Err(BAD_FORMAT);
            }
            let exponent = self.digits();
            if exponent.len() < 2 || (exponent.len() > 2 && exponent[0] == b'0') {
                return Err(BAD_FORMAT);
            }
        } else if negative && zero && !fraction {
            return Err(BAD_FORMAT);
        }
        Ok(())
    }

    fn object(&mut self, depth: usize) -> Result<(), &'static str> {
        self.expect(b'{')?;
        if self.consume(b'}') {
            return Ok(());
        }
        let mut previous: Option<String> = None;
        loop {
            let start = self.pos;
            let key = self.string()?;
            // Key order is by Unicode code point (also UTF-8 binary order).
            // A repeated decoded key also fails here, including nested keys.
            if previous.as_ref().is_some_and(|prior| prior >= &key) {
                return Err(BAD_FORMAT);
            }
            self.expect(b':')?;
            let value_start = self.pos;
            self.value(depth + 1)?;
            if depth == 0 {
                let member = if previous.is_none() {
                    start..(self.pos + usize::from(self.peek() == Some(b',')))
                } else {
                    (start - 1)..self.pos
                };
                self.fields.insert(
                    key.clone(),
                    CanonicalField {
                        member,
                        value: value_start..self.pos,
                    },
                );
            }
            previous = Some(key);
            if self.consume(b'}') {
                return Ok(());
            }
            self.expect(b',')?;
        }
    }
}

/// Locate uniquely keyed canonical top-level member and value ranges without
/// re-serializing any data (Python and Rust can spell the same float differently).
pub fn canonical_fields(bytes: &[u8]) -> Result<BTreeMap<String, CanonicalField>, &'static str> {
    let mut scan = CanonicalScan {
        bytes,
        pos: 0,
        fields: BTreeMap::new(),
    };
    scan.object(0)?;
    if scan.pos != bytes.len() {
        return Err(BAD_FORMAT);
    }
    Ok(scan.fields)
}

/// Validate and project legacy writer bytes. The checksum is a consistency
/// check, not authentication. No file is rewritten and no authority is lifted.
pub fn parse_record(bytes: &[u8]) -> Result<MemoryRecord, &'static str> {
    if bytes.is_empty() || bytes.len() > MAX_RECORD_BYTES {
        return Err("legacy memory record exceeds supported byte bounds");
    }
    // A single optional LF or CRLF terminates the on-disk record; the
    // checksum still covers the exact canonical JSON, not the terminator.
    let bytes = bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
        .unwrap_or(bytes);
    let mut fields = canonical_fields(bytes)?;
    let range = fields
        .remove("checksum")
        .ok_or("legacy memory record is missing its checksum")?
        .member;
    let value: Value = serde_json::from_slice(bytes).map_err(|_| BAD_FORMAT)?;
    let data = value.as_object().ok_or(BAD_SCHEMA)?;
    let expected = text(data, "checksum", 71)?;
    let mut digest = Sha256::new();
    digest.update(&bytes[..range.start]);
    digest.update(&bytes[range.end..]);
    if expected != format!("sha256:{:x}", digest.finalize()) {
        return Err("legacy memory checksum mismatch");
    }
    let mut record = project(data)?;
    record.checksum = expected.to_owned();
    Ok(record)
}

fn project(data: &Map<String, Value>) -> Result<MemoryRecord, &'static str> {
    only(
        data,
        &[
            "schema_version",
            "record_version",
            "id",
            "type",
            "class",
            "scope",
            "subject",
            "content",
            "rationale",
            "authority",
            "confidence",
            "status",
            "derived",
            "validity",
            "ttl",
            "relations",
            "edges",
            "provenance",
            "review",
            "quarantine",
            "created_at",
            "updated_at",
            "checksum",
        ],
    )?;
    if data.get("schema_version").and_then(Value::as_u64) != Some(1) {
        return Err("unsupported legacy memory schema version");
    }
    let record_version = data
        .get("record_version")
        .and_then(Value::as_u64)
        .filter(|value| *value > 0)
        .ok_or(BAD_SCHEMA)?;
    let id = text(data, "id", 128)?;
    let id_bytes = id.as_bytes();
    if id_bytes.len() < 3
        || !id_bytes[0].is_ascii_lowercase()
        || !id_bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(byte))
    {
        return Err(BAD_SCHEMA);
    }
    optional_text(data, "rationale", 2048)?;
    if data.get("derived").is_some_and(|value| !value.is_boolean()) {
        return Err(BAD_SCHEMA);
    }
    confidence(data.get("confidence").ok_or(BAD_SCHEMA)?)?;
    let ttl = match data.get("ttl") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_u64()
                .filter(|value| *value > 0)
                .ok_or(BAD_SCHEMA)?,
        ),
    };
    let authority = object(data, "authority")?;
    only(authority, &["source", "strength", "precedence"])?;
    if authority
        .get("precedence")
        .is_some_and(|value| !value.is_null() && !matches!(value.as_u64(), Some(1..=7)))
    {
        return Err(BAD_SCHEMA);
    }
    let validity = object(data, "validity")?;
    only(validity, &["from", "until"])?;
    let validity_from = stamp(validity, "from")?;
    let validity_until = optional_stamp(validity, "until")?.map(str::to_owned);
    let updated_at = stamp(data, "updated_at")?;
    stamp(data, "created_at")?;

    let raw_scope = object(data, "scope")?;
    only(raw_scope, SCOPES)?;
    if raw_scope.len() != SCOPES.len() {
        return Err(BAD_SCHEMA);
    }
    let mut scope = BTreeMap::new();
    for field in SCOPES {
        scope.insert(
            (*field).to_owned(),
            optional_text(raw_scope, field, 1024)?.map(str::to_owned),
        );
    }
    if !scope
        .values()
        .any(|value| value.as_ref().is_some_and(|value| !value.is_empty()))
        || scope
            .values()
            .flatten()
            .any(|value| value.trim().is_empty() || value.chars().any(char::is_control))
    {
        return Err(BAD_SCHEMA);
    }
    if let Some(review) = data.get("review") {
        let review = review.as_object().ok_or(BAD_SCHEMA)?;
        only(
            review,
            &[
                "review_status",
                "reviewed_at",
                "reviewed_by",
                "rejection_reason",
            ],
        )?;
        if review.contains_key("review_status") {
            member(
                review,
                "review_status",
                &[
                    "not_required",
                    "pending",
                    "approved",
                    "rejected",
                    "auto_accepted",
                ],
            )?;
        }
        optional_stamp(review, "reviewed_at")?;
        optional_text(review, "reviewed_by", 512)?;
        optional_text(review, "rejection_reason", 2048)?;
    }
    let quarantined = if let Some(quarantine) = data.get("quarantine") {
        let quarantine = quarantine.as_object().ok_or(BAD_SCHEMA)?;
        only(quarantine, &["quarantined", "reason", "detected_by"])?;
        optional_text(quarantine, "reason", 2048)?;
        optional_text(quarantine, "detected_by", 512)?;
        quarantine
            .get("quarantined")
            .map(Value::as_bool)
            .unwrap_or(Some(false))
            .ok_or(BAD_SCHEMA)?
    } else {
        false
    };

    Ok(MemoryRecord {
        checksum: String::new(),
        id: id.to_owned(),
        record_type: text(data, "type", 256)?.to_owned(),
        class: member(data, "class", CLASSES)?.to_owned(),
        subject: text(data, "subject", 256)?.to_owned(),
        content: text(data, "content", 8192)?.to_owned(),
        status: member(data, "status", STATUSES)?.to_owned(),
        authority_source: member(authority, "source", SOURCES)?.to_owned(),
        authority_strength: member(authority, "strength", STRENGTHS)?.to_owned(),
        validity_from: validity_from.to_owned(),
        validity_until,
        updated_at: updated_at.to_owned(),
        ttl,
        quarantined,
        scope,
        edges: relationship_edges(data)?,
        record_version,
        provenance_status: provenance_status(object(data, "provenance")?)?,
    })
}

fn relationship_edges(data: &Map<String, Value>) -> Result<Vec<(String, String)>, &'static str> {
    let relations = object(data, "relations")?;
    only(relations, RELATIONS)?;
    let mut count = 0;
    let mut result = BTreeSet::new();
    for (relation, targets) in relations {
        for target in targets.as_array().ok_or(BAD_SCHEMA)? {
            count += 1;
            if count > MAX_EDGES {
                return Err(BAD_SCHEMA);
            }
            let target = edge_target(target.as_str().ok_or(BAD_SCHEMA)?)?;
            result.insert((relation.to_owned(), target.to_owned()));
        }
    }
    if let Some(edges) = data.get("edges") {
        for edge in edges.as_array().ok_or(BAD_SCHEMA)? {
            count += 1;
            if count > MAX_EDGES {
                return Err(BAD_SCHEMA);
            }
            let edge = edge.as_object().ok_or(BAD_SCHEMA)?;
            only(
                edge,
                &[
                    "relation",
                    "target_id",
                    "confidence",
                    "valid_from",
                    "valid_until",
                    "created_by",
                    "created_at",
                    "note",
                ],
            )?;
            let relation = member(edge, "relation", RELATIONS)?;
            let target = edge_target(text(edge, "target_id", 512)?)?;
            member(edge, "created_by", CREATORS)?;
            stamp(edge, "created_at")?;
            optional_stamp(edge, "valid_from")?;
            optional_stamp(edge, "valid_until")?;
            optional_text(edge, "note", 512)?;
            if let Some(value) = edge.get("confidence") {
                confidence(value)?;
            }
            // The projection emits declared relationships, not active
            // assertions. Explicit edge metadata remains in the source.
            result.insert((relation.to_owned(), target.to_owned()));
        }
    }
    Ok(result.into_iter().collect())
}

fn edge_target(value: &str) -> Result<&str, &'static str> {
    if value.is_empty()
        || value.len() > 512
        || value.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        Err(BAD_SCHEMA)
    } else {
        Ok(value)
    }
}

fn provenance_status(provenance: &Map<String, Value>) -> Result<Option<String>, &'static str> {
    only(
        provenance,
        &[
            "created_by",
            "conversation_id",
            "session_id",
            "message_id",
            "file",
            "source_span",
            "created_by_role",
            "basis",
            "provenance_status",
            "provenance_reason",
            "last_confirmed_at",
        ],
    )?;
    member(provenance, "created_by", CREATORS)?;
    for field in [
        "conversation_id",
        "session_id",
        "message_id",
        "file",
        "source_span",
        "created_by_role",
    ] {
        optional_text(provenance, field, 1024)?;
    }
    optional_stamp(provenance, "last_confirmed_at")?;
    let mut basis_refs = BTreeSet::new();
    if let Some(raw) = provenance.get("basis").filter(|value| !value.is_null()) {
        let refs = raw.as_array().ok_or(BAD_SCHEMA)?;
        if refs.len() > 40 {
            return Err(BAD_SCHEMA);
        }
        for reference in refs {
            let reference = reference.as_object().ok_or(BAD_SCHEMA)?;
            only(reference, &["ref", "ref_type", "revision"])?;
            basis_refs.insert(edge_target(text(reference, "ref", 512)?)?);
            member(reference, "ref_type", BASIS_TYPES)?;
            optional_text(reference, "revision", 256)?;
        }
    }
    let state = optional_text(provenance, "provenance_status", 16)?;
    if state.is_some_and(|state| !["current", "invalidated", "unknown"].contains(&state)) {
        return Err(BAD_SCHEMA);
    }
    let reason = provenance
        .get("provenance_reason")
        .filter(|value| !value.is_null());
    if let Some(reason) = reason {
        let reason = reason.as_object().ok_or(BAD_SCHEMA)?;
        only(
            reason,
            &[
                "code",
                "ref",
                "ref_type",
                "recorded_revision",
                "current_revision",
                "detail",
            ],
        )?;
        text(reason, "code", 128)?;
        let reference = edge_target(text(reason, "ref", 512)?)?;
        if !basis_refs.is_empty() && !basis_refs.contains(reference) {
            return Err(BAD_SCHEMA);
        }
        optional_text(reason, "ref_type", 32)?;
        optional_text(reason, "recorded_revision", 256)?;
        optional_text(reason, "current_revision", 256)?;
        optional_text(reason, "detail", 2048)?;
    }
    match state {
        Some("invalidated") if reason.is_none() => Err(BAD_SCHEMA),
        Some("current") if reason.is_some() => Err(BAD_SCHEMA),
        // Match the legacy accessor, never treating an ungrounded current
        // declaration as authority for retrieval.
        Some("current") if basis_refs.is_empty() => Ok(Some("unknown".to_owned())),
        state => Ok(state.map(str::to_owned)),
    }
}

fn only(map: &Map<String, Value>, allowed: &[&str]) -> Result<(), &'static str> {
    if map.keys().all(|key| allowed.contains(&key.as_str())) {
        Ok(())
    } else {
        Err(BAD_SCHEMA)
    }
}

fn object<'a>(
    map: &'a Map<String, Value>,
    key: &str,
) -> Result<&'a Map<String, Value>, &'static str> {
    map.get(key).and_then(Value::as_object).ok_or(BAD_SCHEMA)
}

fn optional_text<'a>(
    map: &'a Map<String, Value>,
    key: &str,
    limit: usize,
) -> Result<Option<&'a str>, &'static str> {
    match map.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_str()
            .filter(|value| value.chars().count() <= limit && !value.contains('\0'))
            .map(Some)
            .ok_or(BAD_SCHEMA),
    }
}

fn text<'a>(map: &'a Map<String, Value>, key: &str, limit: usize) -> Result<&'a str, &'static str> {
    optional_text(map, key, limit)?
        .filter(|value| !value.is_empty())
        .ok_or(BAD_SCHEMA)
}

fn member<'a>(
    map: &'a Map<String, Value>,
    key: &str,
    allowed: &[&str],
) -> Result<&'a str, &'static str> {
    let value = text(map, key, 64)?;
    allowed.contains(&value).then_some(value).ok_or(BAD_SCHEMA)
}

fn confidence(value: &Value) -> Result<(), &'static str> {
    value
        .as_f64()
        .filter(|value| (0.0..=1.0).contains(value))
        .map(|_| ())
        .ok_or(BAD_SCHEMA)
}

fn stamp<'a>(map: &'a Map<String, Value>, key: &str) -> Result<&'a str, &'static str> {
    optional_stamp(map, key)?.ok_or(BAD_SCHEMA)
}

fn optional_stamp<'a>(
    map: &'a Map<String, Value>,
    key: &str,
) -> Result<Option<&'a str>, &'static str> {
    let value = optional_text(map, key, 40)?;
    if value.is_some_and(|value| !valid_stamp(value)) {
        Err(BAD_SCHEMA)
    } else {
        Ok(value)
    }
}

fn valid_stamp(value: &str) -> bool {
    fn integer(bytes: &[u8]) -> Option<u32> {
        bytes.iter().try_fold(0, |n, byte| {
            byte.is_ascii_digit()
                .then(|| n * 10 + u32::from(byte - b'0'))
        })
    }
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return false;
    }
    let Some(year) = integer(&bytes[..4]).filter(|year| *year != 0) else {
        return false;
    };
    let days = match integer(&bytes[5..7]) {
        Some(4 | 6 | 9 | 11) => 30,
        Some(2) if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        Some(2) => 28,
        Some(1 | 3 | 5 | 7 | 8 | 10 | 12) => 31,
        _ => return false,
    };
    if !integer(&bytes[8..10]).is_some_and(|day| (1..=days).contains(&day))
        || !matches!(integer(&bytes[11..13]), Some(0..=23))
        || !matches!(integer(&bytes[14..16]), Some(0..=59))
        || !matches!(integer(&bytes[17..19]), Some(0..=59))
    {
        return false;
    }
    let mut zone = &bytes[19..];
    if let Some(fraction) = zone.strip_prefix(b".") {
        let digits = fraction
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits == 0 {
            return false;
        }
        zone = &fraction[digits..];
    }
    zone == b"Z"
        || (zone.len() == 6
            && matches!(zone[0], b'+' | b'-')
            && zone[3] == b':'
            && matches!(integer(&zone[1..3]), Some(0..=23))
            && matches!(integer(&zone[4..6]), Some(0..=59)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Generated by pinned legacy Python new_record().canonical_json(with_checksum=True).
    const PYTHON_RECORD: &str = r###"{"authority":{"source":"user","strength":"explicit"},"checksum":"sha256:3f18597997f0a508c85a4903fecccdd7dcd09249078d7c9aa6a84faf506158e7","class":"declarative","confidence":1e-07,"content":"ふたつ\npaths","created_at":"2026-12-03T10:00:00.000Z","derived":false,"edges":[{"created_at":"2026-12-03T10:00:00.000Z","created_by":"agent","relation":"supports","target_id":"mem.target"}],"id":"mem.fixture","provenance":{"created_by":"agent"},"quarantine":{"detected_by":null,"quarantined":false,"reason":null},"rationale":null,"record_version":2,"relations":{"applies_to":[],"assigned_to":[],"blocks":[],"calls":[],"completed_by":[],"conflicts_with":[],"contradicts":[],"corrected_by":[],"depends_on":[],"derived_from":[],"extends":[],"failed_during":[],"implemented_by":[],"implements":[],"imports":[],"located_in":[],"mentioned_in":[],"motivates":[],"planned_by":[],"reaffirms":[],"references":[],"regressed_after":[],"rejected_because":[],"supersedes":[],"supports":["mem.target"],"tested_by":[],"unblocks":[],"validated_by":[]},"review":{"rejection_reason":null,"review_status":"not_required","reviewed_at":null,"reviewed_by":null},"schema_version":1,"scope":{"branch":null,"project":"project-1","repository":null,"role":null,"task":null,"user":null,"workspace":null},"status":"accepted","subject":"café","ttl":null,"type":"architecture_decision","updated_at":"2026-12-03T10:00:00.000Z","validity":{"from":"2026-12-03T10:00:00.000Z","until":null}}"###;

    #[test]
    fn accepts_only_one_optional_windows_record_terminator() {
        let expected = parse_record(PYTHON_RECORD.as_bytes()).unwrap();
        assert_eq!(
            parse_record(format!("{PYTHON_RECORD}\r\n").as_bytes()).unwrap(),
            expected
        );
        for invalid in ["\r", " \r\n", "\r\n\r\n"] {
            assert!(parse_record(format!("{PYTHON_RECORD}{invalid}").as_bytes()).is_err());
        }
    }

    fn resign(mut raw: String) -> String {
        let marker = r#""checksum":"sha256:"#;
        let start = raw.find(marker).unwrap();
        let hash_start = start + marker.len();
        let mut unsigned = raw.clone();
        unsigned.replace_range(start..hash_start + 66, "");
        let hash = format!("{:x}", Sha256::digest(unsigned.as_bytes()));
        raw.replace_range(hash_start..hash_start + 64, &hash);
        raw
    }

    #[test]
    fn accepts_python_bytes_without_reformatting_numbers() {
        let payload = format!("{PYTHON_RECORD}\n");
        let record = parse_record(payload.as_bytes()).unwrap();
        assert!(PYTHON_RECORD.contains(r#""confidence":1e-07"#));
        assert_eq!(record.id, "mem.fixture");
        assert_eq!(record.content, "ふたつ\npaths");
        assert_eq!(record.subject, "café");
        assert_eq!(record.scope["project"].as_deref(), Some("project-1"));
        assert_eq!(record.authority_source, "user");
        assert_eq!(record.authority_strength, "explicit");
        assert_eq!(
            record.edges,
            [("supports".to_owned(), "mem.target".to_owned())]
        );
        assert_eq!(record.record_version, 2);
    }

    #[test]
    fn detects_changed_bytes_and_requires_an_original_checksum() {
        let tampered = PYTHON_RECORD.replace("café", "cafés");
        assert_eq!(
            parse_record(tampered.as_bytes()).unwrap_err(),
            "legacy memory checksum mismatch"
        );
        let start = PYTHON_RECORD.find(r#""checksum":"sha256:"#).unwrap();
        let mut unsigned = PYTHON_RECORD.to_owned();
        unsigned.replace_range(start..start + r#""checksum":"sha256:"#.len() + 66, "");
        assert_eq!(
            parse_record(unsigned.as_bytes()).unwrap_err(),
            "legacy memory record is missing its checksum"
        );
    }

    #[test]
    fn rejects_duplicate_fields_even_with_a_matching_checksum() {
        let duplicated = resign(PYTHON_RECORD.replace(
            r#""class":"declarative""#,
            r#""class":"declarative","class":"declarative""#,
        ));
        assert_eq!(parse_record(duplicated.as_bytes()).unwrap_err(), BAD_FORMAT);
        let duplicate_scope = resign(PYTHON_RECORD.replace(
            r#""project":"project-1""#,
            r#""project":"project-1","project":"project-2""#,
        ));
        assert_eq!(
            parse_record(duplicate_scope.as_bytes()).unwrap_err(),
            BAD_FORMAT
        );
    }

    #[test]
    fn rejects_unsupported_format_and_bounds() {
        assert!(parse_record(&vec![b' '; MAX_RECORD_BYTES + 1]).is_err());
        assert!(parse_record(format!(" {PYTHON_RECORD}").as_bytes()).is_err());
        let alternate_number = resign(PYTHON_RECORD.replace("1e-07", "1E-07"));
        assert_eq!(
            parse_record(alternate_number.as_bytes()).unwrap_err(),
            BAD_FORMAT
        );
        let too_long = resign(PYTHON_RECORD.replace(
            r#""content":"ふたつ\npaths""#,
            &format!(r#""content":"{}""#, "x".repeat(8193)),
        ));
        assert_eq!(parse_record(too_long.as_bytes()).unwrap_err(), BAD_SCHEMA);
    }

    #[test]
    fn validates_sourced_state_scope_and_relationships() {
        let unknown =
            resign(PYTHON_RECORD.replace(r#""status":"accepted""#, r#""status":"unrecognized""#));
        assert_eq!(parse_record(unknown.as_bytes()).unwrap_err(), BAD_SCHEMA);
        let unscoped =
            resign(PYTHON_RECORD.replace(r#""project":"project-1""#, r#""project":null"#));
        assert_eq!(parse_record(unscoped.as_bytes()).unwrap_err(), BAD_SCHEMA);
        let current = resign(PYTHON_RECORD.replace(
            r#""provenance":{"created_by":"agent"}"#,
            r#""provenance":{"created_by":"agent","provenance_status":"current"}"#,
        ));
        assert_eq!(
            parse_record(current.as_bytes())
                .unwrap()
                .provenance_status
                .as_deref(),
            Some("unknown")
        );
        let invalidated = resign(PYTHON_RECORD.replace(r#""provenance":{"created_by":"agent"}"#, r#""provenance":{"created_by":"agent","provenance_reason":{"code":"basis_evidence_invalidated","ref":"ev-1"},"provenance_status":"invalidated"}"#));
        assert_eq!(
            parse_record(invalidated.as_bytes())
                .unwrap()
                .provenance_status
                .as_deref(),
            Some("invalidated")
        );
    }
}
