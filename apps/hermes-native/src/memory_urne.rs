//! Metadata-only, read-only URNE projection of already scoped legacy memory.

use crate::memory_legacy::MemoryRecord;
use doofusdock_core::{URNE_VERSION, UrneDiagnostic, UrneEdge, UrneNode, UrneProjection};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

const SOURCE: &str = "unified memory records (Doofus Memory)";
const MAX_NODES: usize = 4096;
const MAX_EDGES: usize = MAX_NODES * 2;
const MAX_INPUT_EDGES: usize = MAX_EDGES * 2;
const MAX_DIAGNOSTICS: usize = 64;

fn valid_id(id: &str) -> bool {
    (3..=128).contains(&id.len())
        && id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        })
}

// Preserve the legacy canonical relation and direction or omit it. In
// particular, memory-only names are not guessed into new URNE edge types.
pub(crate) fn relation(raw: &str) -> Option<&'static str> {
    Some(match raw.trim().to_ascii_lowercase().as_str() {
        "" | "related_to" => "related_to",
        "validates" | "validate" | "validated_by" => "validated_by",
        "supported_by" | "supports" => "supported_by",
        "corrects" | "corrected_by" | "superseded_by" | "supersedes" => "supersedes",
        "contains" | "part_of" => "contains",
        "sourced_from" | "source_of" => "sourced_from",
        "applies_to" | "constrains" => "applies_to",
        "introduced_by" | "introduces" => "introduced_by",
        "generated_by" | "generates" => "generated_by",
        "adapted_from" | "adapts" => "adapted_from",
        "wraps" | "wrapped_by" => "wraps",
        "interfaces_with" | "imports" | "uses" | "exposes" => "interfaces_with",
        "composed_with" | "composes" | "composed-of" => "composed_with",
        "implemented_by" | "implements" => "implements",
        "requires" => "requires",
        "depends_on" => "depends_on",
        "satisfies" => "satisfies",
        "produces" => "produces",
        "consumes" => "consumes",
        "contradicted_by" => "contradicted_by",
        "executed_by" => "executed_by",
        "delegated_to" => "delegated_to",
        "planned_by" => "planned_by",
        "derived_from" => "derived_from",
        "invalidates" => "invalidates",
        "references" => "references",
        _ => return None,
    })
}

fn provenance(id: &str) -> Map<String, Value> {
    Map::from_iter([
        ("kind".into(), json!("source_subsystem")),
        ("name".into(), json!(SOURCE)),
        ("identifier".into(), json!(id)),
    ])
}

fn metadata(record: &MemoryRecord) -> Map<String, Value> {
    let mut metadata = Map::from_iter([("record_version".into(), json!(record.record_version))]);
    for (name, value, allowed) in [
        (
            "class",
            record.class.as_str(),
            &[
                "declarative",
                "episodic",
                "procedural",
                "preference",
                "structural",
                "operational",
            ][..],
        ),
        (
            "status",
            record.status.as_str(),
            &[
                "candidate",
                "accepted",
                "reaffirmed",
                "rejected",
                "superseded",
                "expired",
                "archived",
                "quarantined",
            ][..],
        ),
        (
            "authority_source",
            record.authority_source.as_str(),
            &[
                "user",
                "project",
                "agent",
                "repository",
                "test",
                "tool_output",
                "document",
                "model",
                "imported",
            ][..],
        ),
        (
            "authority_strength",
            record.authority_strength.as_str(),
            &["explicit", "verified", "inferred", "observed", "derived"][..],
        ),
    ] {
        if allowed.contains(&value) {
            metadata.insert(name.into(), json!(value));
        }
    }
    for (name, value) in [
        ("validity_from", record.validity_from.as_str()),
        ("updated_at", record.updated_at.as_str()),
    ] {
        if value.len() <= 40 && OffsetDateTime::parse(value, &Rfc3339).is_ok() {
            metadata.insert(name.into(), json!(value));
        }
    }
    // Scope values, type, subject and content are free text, never graph data.
    metadata
}

fn node(record: &MemoryRecord) -> UrneNode {
    // In the legacy status projection, accepted/reaffirmed are not validation
    // states. Preserve source status separately rather than inventing a pass.
    let state = if record.status == "superseded" {
        "superseded"
    } else {
        "unknown"
    };
    UrneNode {
        id: format!("memory:{}", record.id),
        node_type: "memory".into(),
        label: record.id.clone(),
        state: state.into(),
        source: SOURCE.into(),
        source_ref: record.id.clone(),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        metadata: metadata(record),
        provenance: provenance(&record.id),
    }
}

fn closes_cycle(
    outgoing: &[Vec<usize>],
    source: usize,
    target: usize,
    visited: &mut [usize],
    visit: usize,
    stack: &mut Vec<usize>,
) -> bool {
    stack.clear();
    stack.push(target);
    visited[target] = visit;
    while let Some(current) = stack.pop() {
        if current == source {
            return true;
        }
        for &next in &outgoing[current] {
            if visited[next] != visit {
                visited[next] = visit;
                stack.push(next);
            }
        }
    }
    false
}

fn diagnostic(code: &str, node_id: &str, message: &str) -> UrneDiagnostic {
    UrneDiagnostic {
        code: code.into(),
        node_id: node_id.into(),
        source: SOURCE.into(),
        message: message.into(),
    }
}

/// Convert visible records to the existing URNE v2 envelope. The caller must
/// apply scope and validity checks beforehand. Inaccessible targets are
/// silently omitted, including from diagnostics. No writes or cross-store
/// inference; graph metadata is not a memory search result.
pub fn project(records: &[MemoryRecord]) -> Result<UrneProjection, &'static str> {
    if records.len() > MAX_NODES {
        return Err("memory URNE node budget exceeded");
    }
    let mut input_edges = 0_usize;
    let mut visible = BTreeMap::new();
    for record in records {
        if !valid_id(&record.id) || record.record_version == 0 {
            return Err("invalid visible memory identity or record version");
        }
        input_edges = input_edges
            .checked_add(record.edges.len())
            .filter(|&count| count <= MAX_INPUT_EDGES)
            .ok_or("memory URNE input edge budget exceeded")?;
        if let Some(previous) = visible.insert(record.id.as_str(), record)
            && previous != record
        {
            return Err("conflicting visible memory identity");
        }
    }

    let mut graph = UrneProjection {
        version: URNE_VERSION,
        nodes: visible.values().map(|record| node(record)).collect(),
        edges: Vec::new(),
        diagnostics: Vec::new(),
        sources: BTreeMap::from([("memory".into(), SOURCE.into())]),
    };
    let ordered: Vec<_> = visible.values().copied().collect();
    let indexes: BTreeMap<_, _> = visible.keys().copied().zip(0..).collect();
    let mut candidates = BTreeSet::new();
    let mut unsupported = BTreeSet::new();
    for (source, record) in ordered.iter().enumerate() {
        for (kind, target) in &record.edges {
            let Some(&target) = indexes.get(target.as_str()) else {
                continue;
            };
            if let Some(kind) = relation(kind) {
                candidates.insert((kind, source, target));
            } else {
                unsupported.insert(source);
            }
        }
    }

    let mut cycles = BTreeSet::new();
    let mut outgoing = vec![Vec::new(); ordered.len()];
    let mut visited = vec![0; ordered.len()];
    let mut stack = Vec::new();
    let mut truncated_edges = false;
    for (index, (kind, source, target)) in candidates.into_iter().enumerate() {
        if graph.edges.len() == MAX_EDGES {
            truncated_edges = true;
            break;
        }
        if !outgoing[source].contains(&target) {
            if closes_cycle(
                &outgoing,
                source,
                target,
                &mut visited,
                index + 1,
                &mut stack,
            ) {
                cycles.insert(source);
                continue;
            }
            outgoing[source].push(target);
        }

        let source_id = graph.nodes[source].id.clone();
        let target_id = graph.nodes[target].id.clone();
        graph.nodes[source].child_ids.push(target_id.clone());
        graph.nodes[target].parent_ids.push(source_id.clone());
        graph.edges.push(UrneEdge {
            source: source_id,
            target: target_id,
            edge_type: kind.into(),
            metadata: Map::new(),
            provenance: provenance(&ordered[source].id),
        });
    }
    for node in &mut graph.nodes {
        node.parent_ids.sort_unstable();
        node.parent_ids.dedup();
        node.child_ids.sort_unstable();
        node.child_ids.dedup();
    }

    // Only visible sources may appear in diagnostics. Collect by code and
    // source ID so no output depends on input ordering or duplicate edges.
    let tagged = cycles
        .into_iter()
        .map(|source| {
            (
                "cyclic_edge_omitted",
                source,
                "a visible edge would close a cycle",
            )
        })
        .chain(unsupported.into_iter().map(|source| {
            (
                "unsupported_edge_type",
                source,
                "a visible edge has no canonical URNE type",
            )
        }));
    let limit = MAX_DIAGNOSTICS - 1;
    let mut truncated_diagnostics = false;
    for (code, source, message) in tagged {
        if graph.diagnostics.len() == limit {
            truncated_diagnostics = true;
            break;
        }
        graph
            .diagnostics
            .push(diagnostic(code, &graph.nodes[source].id, message));
    }
    if truncated_edges || truncated_diagnostics {
        graph.diagnostics.push(diagnostic(
            "projection_budget_reached",
            "",
            "additional visible edges or diagnostics were omitted",
        ));
    }
    graph
        .diagnostics
        .sort_by(|a, b| (&a.code, &a.node_id).cmp(&(&b.code, &b.node_id)));
    Ok(graph)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, edges: &[(&str, &str)]) -> MemoryRecord {
        MemoryRecord {
            checksum: String::new(),
            id: id.into(),
            record_type: "PRIVATE-TYPE".into(),
            class: "operational".into(),
            subject: "PRIVATE-SUBJECT".into(),
            content: "PRIVATE-CONTENT".into(),
            status: "accepted".into(),
            authority_source: "user".into(),
            authority_strength: "explicit".into(),
            validity_from: "2026-01-01T00:00:00Z".into(),
            validity_until: None,
            updated_at: "2026-01-02T00:00:00Z".into(),
            ttl: None,
            quarantined: false,
            scope: BTreeMap::from([("project".into(), Some("PRIVATE-PROJECT".into()))]),
            edges: edges
                .iter()
                .map(|(kind, target)| ((*kind).into(), (*target).into()))
                .collect(),
            record_version: 1,
            provenance_status: None,
        }
    }

    #[test]
    fn scope_safe_projection_reuses_urne_envelope_and_preserves_source_identity() {
        let visible = [
            record(
                "mem_start",
                &[
                    ("supports", "mem_next"),
                    ("contradicts", "mem_hidden"),
                    ("references", "task:foreign"),
                ],
            ),
            record("mem_next", &[]),
        ];
        let result = project(&visible).unwrap();
        assert_eq!(result.version, URNE_VERSION);
        assert_eq!(result.nodes[0].id, "memory:mem_next");
        assert_eq!(result.nodes[0].parent_ids, ["memory:mem_start"]);
        assert_eq!(result.nodes[1].id, "memory:mem_start");
        assert_eq!(result.nodes[1].label, "mem_start");
        assert_eq!(result.nodes[1].source_ref, "mem_start");
        assert_eq!(result.nodes[1].state, "unknown");
        assert_eq!(result.nodes[1].metadata["status"], "accepted");
        assert_eq!(result.nodes[1].metadata["class"], "operational");
        assert_eq!(result.nodes[1].metadata["authority_strength"], "explicit");
        assert_eq!(
            result.nodes[1].metadata["updated_at"],
            "2026-01-02T00:00:00Z"
        );
        assert_eq!(result.nodes[1].provenance["identifier"], "mem_start");
        assert_eq!(result.nodes[1].child_ids, ["memory:mem_next"]);
        assert_eq!(result.edges.len(), 1);
        assert_eq!(result.edges[0].edge_type, "supported_by");
        assert!(result.diagnostics.is_empty());
        let serialized = serde_json::to_string(&result).unwrap();
        for secret in ["PRIVATE-", "mem_hidden", "task:foreign"] {
            assert!(!serialized.contains(secret), "{secret}");
        }
    }

    #[test]
    fn relation_dedup_and_cycle_handling_are_deterministic() {
        let a = record("mem_a", &[("supports", "mem_b"), ("supported_by", "mem_b")]);
        let b = record(
            "mem_b",
            &[
                ("unsupported_secret_relation", "mem_a"),
                ("supported_by", "mem_a"),
                ("references", "mem_b"),
            ],
        );
        let forwards = project(&[a.clone(), b.clone(), a.clone()]).unwrap();
        let reverse = project(&[b, a]).unwrap();
        assert_eq!(forwards, reverse);
        assert_eq!(forwards.edges.len(), 1);
        assert_eq!(forwards.edges[0].source, "memory:mem_a");
        assert_eq!(forwards.edges[0].target, "memory:mem_b");
        assert_eq!(forwards.diagnostics.len(), 2);
        assert_eq!(forwards.diagnostics[0].code, "cyclic_edge_omitted");
        assert_eq!(forwards.diagnostics[1].code, "unsupported_edge_type");
        assert!(
            !serde_json::to_string(&forwards)
                .unwrap()
                .contains("unsupported_secret_relation")
        );
    }

    #[test]
    fn contradictory_identity_or_input_budgets_fail_closed() {
        let a = record("mem_a", &[]);
        let mut b = a.clone();
        b.record_version += 1;
        assert!(project(&[a.clone(), b]).is_err());
        assert!(project(&[record("mem\na", &[])]).is_err());
        assert!(project(&vec![a; MAX_NODES + 1]).is_err());
        assert!(
            project(&[record(
                "mem_a",
                &vec![("contains", "mem_hidden"); MAX_INPUT_EDGES + 1]
            )])
            .is_err()
        );
    }

    #[test]
    fn diagnostic_limit_is_bounded_and_unknown_metadata_is_omitted() {
        let mut vis = (0..MAX_DIAGNOSTICS + 20)
            .map(|i| record(&format!("visible_{i}"), &[("unsupported", "mem_target")]))
            .collect::<Vec<_>>();
        let mut target = record("mem_target", &[]);
        target.class = "unrecognized-secret-phrase".into();
        target.updated_at = "not a production timestamp".into();
        vis.push(target);
        let graph = project(&vis).unwrap();
        assert_eq!(graph.diagnostics.len(), MAX_DIAGNOSTICS);
        assert!(
            graph
                .diagnostics
                .iter()
                .any(|item| item.code == "projection_budget_reached")
        );
        let rendered = serde_json::to_string(&graph).unwrap();
        assert!(!rendered.contains("unrecognized-secret-phrase"));
        assert!(!rendered.contains("not a production timestamp"));
    }
}

#[cfg(test)]
mod architecture_audit_experiment {
    use super::closes_cycle;
    use std::hint::black_box;
    use std::time::Instant;

    // Reproduce the projection's ordered cycle decision for each candidate.
    // The candidate skips DFS only while every accepted edge follows index order.
    fn decisions(
        size: usize,
        edges: &[(u8, usize, usize)],
        use_forward_fast_path: bool,
    ) -> Vec<bool> {
        let mut outgoing = vec![Vec::new(); size];
        let mut visited = vec![0; size];
        let mut stack = Vec::new();
        let mut forward_only = true;
        let mut result = Vec::with_capacity(edges.len());
        for (index, &(_, source, target)) in edges.iter().enumerate() {
            if outgoing[source].contains(&target) {
                result.push(true);
                continue;
            }
            let cycle = if use_forward_fast_path && forward_only && source < target {
                false
            } else {
                closes_cycle(
                    &outgoing,
                    source,
                    target,
                    &mut visited,
                    index + 1,
                    &mut stack,
                )
            };
            result.push(!cycle);
            if !cycle {
                outgoing[source].push(target);
                forward_only &= source < target;
            }
        }
        result
    }

    #[test]
    fn candidate_matches_existing_cycle_decisions() {
        let mut seed = 79_u64;
        for _ in 0..512 {
            let mut edges = Vec::new();
            for source in 0..8 {
                for target in 0..8 {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    if seed >> 61 == 0 {
                        edges.push(((seed >> 56) as u8, source, target));
                    }
                }
            }
            edges.sort_unstable();
            assert_eq!(decisions(8, &edges, false), decisions(8, &edges, true));
        }
    }

    #[test]
    #[ignore = "manual bounded benchmark"]
    fn measure_cycle_decisions() {
        let mut cases = Vec::new();
        for size in [100_usize, 500, 1000, 2000] {
            let split = size / 4;
            let mut edges: Vec<_> = (split..size - 1).map(|i| (0, i, i + 1)).collect();
            edges.extend((0..split).map(|i| (1, i, split)));
            edges.push((2, size - 1, 0));
            edges.sort_unstable();
            let reference = decisions(size, &edges, false);
            assert_eq!(reference, decisions(size, &edges, true));
            let mut baseline = Vec::new();
            let mut candidate = Vec::new();
            for _ in 0..5 {
                for (enabled, samples) in [(false, &mut baseline), (true, &mut candidate)] {
                    let start = Instant::now();
                    assert_eq!(
                        black_box(decisions(size, black_box(&edges), enabled)),
                        reference
                    );
                    samples.push(start.elapsed().as_nanos() as u64);
                }
            }
            cases.push(serde_json::json!({
                "nodes": size, "edges": edges.len(),
                "baseline_ns": baseline, "candidate_ns": candidate
            }));
        }
        println!(
            "AUDIT_BENCH={}",
            serde_json::json!({
                "schema": 1, "debug_assertions": cfg!(debug_assertions),
                "method": "Cycle-decision kernel only; candidate uses forward-order fast path with DFS fallback. No production change.",
                "cases": cases
            })
        );
    }
}
