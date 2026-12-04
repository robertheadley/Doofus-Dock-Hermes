//! Metadata-only task and receipt links for an already scoped memory projection.
//!
//! The ledger remains the authority for task identity. A content-addressed
//! provenance receipt supplies evidence of what was recorded, not authorization,
//! a current gate pass, or a recomputation of its claims.

use crate::{memory_legacy::MemoryRecord, memory_store_read::read_project_json};
use doofusdock_core::{URNE_VERSION, UrneEdge, UrneNode, UrneProjection};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const TASK_SOURCE: &str = "Doofus task ledger";
const RECEIPT_SOURCE: &str = "Doofus committed provenance receipts";
const RECEIPT_DIR: &str = ".doofus/provenance-receipts";
const RECEIPT_PREFIX: &str = ".doofus/provenance-receipts/";
const RECEIPT_SUFFIX: &str = ".json#completion_gate";
const MAX_TASK_LEDGER_BYTES: usize = 4 * 1024 * 1024;
const MAX_LEDGER_TASKS: usize = 4096;
const MAX_TASK_DEPTH: usize = 32;
const MAX_TASK_REFS: usize = 512;
const MAX_RECEIPTS: usize = 64;
const MAX_RECEIPT_BYTES: usize = 8 * 1024 * 1024;
const MAX_TOTAL_RECEIPT_BYTES: usize = 16 * 1024 * 1024;
const MAX_NODES: usize = 4096;
const MAX_EDGES: usize = MAX_NODES * 2;

#[derive(Deserialize)]
struct Ledger {
    schema_version: u32,
    revision: u64,
    tasks: Vec<Task>,
}

#[derive(Deserialize)]
struct Task {
    task_id: String,
    state: String,
    verification_evidence: Vec<String>,
    #[serde(default)]
    objective: Value,
    #[serde(default)]
    dependencies: Value,
    #[serde(default)]
    acceptance_requirements: Option<Vec<Value>>,
    #[serde(default)]
    outputs: Value,
    #[serde(default)]
    children: Vec<Task>,
}

struct Receipt<'a> {
    digest: &'a str,
    gate_state: &'static str,
}

fn safe_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
}

/// Attach links for the exact task on records already visible in an URNE graph.
///
/// The supplied project root and ledgers must be trusted and quiescent. No
/// evidence path is opened except a content-addressed receipt with the exact
/// completion-gate locator. Unrelated ledger fields remain private. On error
/// the graph is left unchanged, including when a candidate receipt is missing
/// or its bytes disagree with the referenced SHA-256.
pub fn attach(
    root: &Path,
    task_id: &str,
    visible_records: &[MemoryRecord],
    graph: &mut UrneProjection,
) -> Result<(), &'static str> {
    if !safe_id(task_id) {
        return Err("invalid task ID for memory URNE links");
    }
    if visible_records.len() > MAX_NODES
        || graph.nodes.len() > MAX_NODES
        || graph.edges.len() > MAX_EDGES
    {
        return Err("memory URNE task-link input exceeds graph budget");
    }

    let nodes: BTreeMap<_, _> = graph
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect();
    let matching: BTreeSet<_> = visible_records
        .iter()
        .filter(|record| record.scope.get("task").and_then(Option::as_deref) == Some(task_id))
        .filter(|record| safe_id(&record.id))
        .filter_map(|record| {
            let id = format!("memory:{}", record.id);
            let &index = nodes.get(id.as_str())?;
            (graph.nodes[index].node_type == "memory").then_some(index)
        })
        .collect();
    if matching.is_empty() {
        return Ok(());
    }
    if graph.version != URNE_VERSION || nodes.len() != graph.nodes.len() {
        return Err("invalid memory URNE graph for task links");
    }

    if root.as_os_str().is_empty() {
        return Err("project root was not supplied for memory URNE links");
    }
    let ledger = read_ledger(root)?;
    let task = matching_task(&ledger, task_id)?;
    let digests = receipt_digests(task)?;
    let receipts = read_receipts(root, &digests)?;

    let task_node = node(
        format!("task:{task_id}"),
        "task",
        "Project task",
        &task.state,
        TASK_SOURCE,
        ".doofus/task-ledger.json".into(),
        Map::new(),
    );
    let task_node_id = task_node.id.clone();
    let mut new_nodes = Vec::with_capacity(receipts.len() + 1);
    let mut edge_candidates = BTreeSet::new();
    for index in matching {
        edge_candidates.insert((
            "applies_to",
            graph.nodes[index].id.clone(),
            task_node_id.clone(),
        ));
    }
    prepare_node(graph, &nodes, &mut new_nodes, task_node)?;
    let has_receipts = !receipts.is_empty();
    for receipt in receipts {
        let node = node(
            format!("evidence:sha256:{}", receipt.digest),
            "evidence",
            "Provenance completion receipt",
            "verified",
            RECEIPT_SOURCE,
            format!("{RECEIPT_PREFIX}{}{RECEIPT_SUFFIX}", receipt.digest),
            Map::from_iter([("gate_state".into(), json!(receipt.gate_state))]),
        );
        edge_candidates.insert(("supported_by", task_node_id.clone(), node.id.clone()));
        prepare_node(graph, &nodes, &mut new_nodes, node)?;
    }
    for edge in &graph.edges {
        edge_candidates.remove(&(
            edge.edge_type.as_str(),
            edge.source.clone(),
            edge.target.clone(),
        ));
    }
    if new_nodes.len() > MAX_NODES - graph.nodes.len()
        || edge_candidates.len() > MAX_EDGES - graph.edges.len()
    {
        return Err("memory URNE task links exceed graph budget");
    }
    if graph
        .sources
        .get("task_ledger")
        .is_some_and(|value| value != TASK_SOURCE)
        || (has_receipts
            && graph
                .sources
                .get("provenance_receipts")
                .is_some_and(|value| value != RECEIPT_SOURCE))
    {
        return Err("memory URNE task-link source conflicts with existing graph");
    }

    // Check all edge endpoints and possible cycles before changing the graph.
    // The base memory projection is acyclic; reuse of existing task/evidence
    // nodes must not allow new links to close a cycle either.
    let mut node_indices: BTreeMap<String, usize> = nodes
        .into_iter()
        .map(|(key, index)| (key.to_owned(), index))
        .collect();
    for (offset, node) in new_nodes.iter().enumerate() {
        node_indices.insert(node.id.clone(), graph.nodes.len() + offset);
    }
    let mut outgoing = vec![Vec::new(); node_indices.len()];
    for edge in &graph.edges {
        let source = node_indices
            .get(&edge.source)
            .ok_or("invalid memory URNE edge source")?;
        let target = node_indices
            .get(&edge.target)
            .ok_or("invalid memory URNE edge target")?;
        outgoing[*source].push(*target);
    }
    let mut new_edges = Vec::with_capacity(edge_candidates.len());
    for (edge_type, source, target) in edge_candidates {
        let src = node_indices[&source];
        let dst = node_indices[&target];
        if reaches(&outgoing, dst, src) {
            return Err("memory URNE task links would create a cycle");
        }
        outgoing[src].push(dst);
        new_edges.push((
            src,
            dst,
            UrneEdge {
                source,
                target,
                edge_type: edge_type.into(),
                metadata: Map::new(),
                provenance: Map::new(),
            },
        ));
    }

    graph.nodes.extend(new_nodes);
    for (src, dst, edge) in new_edges {
        let parent = &mut graph.nodes[dst].parent_ids;
        if !parent.contains(&edge.source) {
            parent.push(edge.source.clone());
        }
        let children = &mut graph.nodes[src].child_ids;
        if !children.contains(&edge.target) {
            children.push(edge.target.clone());
        }
        graph.edges.push(edge);
    }
    for node in &mut graph.nodes {
        node.parent_ids.sort_unstable();
        node.child_ids.sort_unstable();
    }
    graph
        .nodes
        .sort_by(|a, b| (&a.node_type, &a.id).cmp(&(&b.node_type, &b.id)));
    graph.edges.sort_by(|a, b| {
        (&a.edge_type, &a.source, &a.target).cmp(&(&b.edge_type, &b.source, &b.target))
    });
    graph
        .sources
        .insert("task_ledger".into(), TASK_SOURCE.into());
    if has_receipts {
        graph
            .sources
            .insert("provenance_receipts".into(), RECEIPT_SOURCE.into());
    }
    Ok(())
}

fn read_ledger(root: &Path) -> Result<Ledger, &'static str> {
    let ledger_path = root.join(".doofus").join("task-ledger.json");
    let ledger = read_project_json(&ledger_path, MAX_TASK_LEDGER_BYTES)?;
    if !ledger.trim_ascii_start().starts_with(b"{") {
        return Err("invalid project task ledger JSON");
    }
    let ledger: Ledger =
        serde_json::from_slice(&ledger).map_err(|_| "invalid project task ledger JSON")?;
    Ok(ledger)
}

/// Selected task output references from the same canonical ledger used for
/// memory/evidence links; no fallback to mutable aliases or other task IDs.
pub(crate) fn task_outputs(root: &Path, task_id: &str) -> Result<Vec<Value>, &'static str> {
    if !safe_id(task_id) {
        return Err("invalid context task ID");
    }
    let ledger = read_ledger(root)?;
    let outputs = &matching_task(&ledger, task_id)?.outputs;
    if outputs.is_null() {
        return Ok(Vec::new());
    }
    let outputs = outputs.as_array().ok_or("invalid project task outputs")?;
    if outputs.len() > MAX_TASK_REFS {
        return Err("project task exceeds its output reference budget");
    }
    Ok(outputs.clone())
}

/// Read only the provider-neutral inputs needed by a compiler preview.
pub(crate) struct PromptTask {
    pub objective: String,
    pub dependencies: Vec<String>,
    pub acceptance_requirements: Option<Vec<Value>>,
}

/// Select an exact task from one explicitly pinned ledger revision. No
/// evidence or dependency files are opened, and task state is not advanced.
pub(crate) fn prompt_task(
    root: &Path,
    task_id: &str,
    expected_revision: u64,
) -> Result<PromptTask, &'static str> {
    if !safe_id(task_id) || expected_revision == 0 {
        return Err("invalid prompt task ID or expected ledger revision");
    }
    let ledger = read_ledger(root)?;
    if ledger.revision != expected_revision {
        return Err("prompt task ledger revision changed");
    }
    let task = matching_task(&ledger, task_id)?;
    let objective = task
        .objective
        .as_str()
        .ok_or("prompt task objective is unavailable")?;
    let dependencies = task
        .dependencies
        .as_array()
        .ok_or("prompt task dependencies are unavailable")?;
    if dependencies.len() > 64 {
        return Err("prompt task exceeds its dependency budget");
    }
    let mut seen = BTreeSet::new();
    let dependencies = dependencies
        .iter()
        .map(|value| {
            let id = value
                .as_str()
                .filter(|id| safe_id(id))
                .ok_or("invalid prompt task dependency ID")?;
            if id == task_id || !seen.insert(id) {
                return Err("duplicate or self-referential prompt task dependency");
            }
            Ok(id.to_owned())
        })
        .collect::<Result<_, _>>()?;
    Ok(PromptTask {
        objective: objective.to_owned(),
        dependencies,
        acceptance_requirements: task.acceptance_requirements.clone(),
    })
}

fn matching_task<'a>(ledger: &'a Ledger, id: &str) -> Result<&'a Task, &'static str> {
    if ledger.schema_version != 1 || ledger.revision == 0 || ledger.tasks.is_empty() {
        return Err("unsupported project task ledger schema or revision");
    }
    let mut found = None;
    let mut count = 0;
    let mut pending: Vec<_> = ledger.tasks.iter().rev().map(|task| (task, 1)).collect();
    while let Some((task, depth)) = pending.pop() {
        count += 1;
        if count > MAX_LEDGER_TASKS || depth > MAX_TASK_DEPTH {
            return Err("project task ledger exceeds its task budget");
        }
        if task.task_id == id && found.replace(task).is_some() {
            return Err("duplicate task ID in project task ledger");
        }
        pending.extend(task.children.iter().rev().map(|child| (child, depth + 1)));
    }
    let task = found.ok_or("scoped task not found in project task ledger")?;
    if !matches!(
        task.state.as_str(),
        "planned"
            | "in_progress"
            | "implemented"
            | "tested"
            | "verified"
            | "accepted"
            | "blocked"
            | "failed"
            | "unknown"
    ) {
        return Err("invalid scoped task state in project task ledger");
    }
    Ok(task)
}

fn receipt_digests(task: &Task) -> Result<BTreeSet<&str>, &'static str> {
    if task.verification_evidence.len() > MAX_TASK_REFS {
        return Err("project task exceeds its evidence reference budget");
    }
    let mut digests = BTreeSet::new();
    for reference in &task.verification_evidence {
        let Some(rest) = reference.strip_prefix(RECEIPT_PREFIX) else {
            continue;
        };
        let digest = rest
            .strip_suffix(RECEIPT_SUFFIX)
            .filter(|digest| is_lower_hex(digest, 64))
            .ok_or("malformed task provenance receipt reference")?;
        digests.insert(digest);
        if digests.len() > MAX_RECEIPTS {
            return Err("project task exceeds its provenance receipt budget");
        }
    }
    Ok(digests)
}

fn read_receipts<'a>(
    root: &Path,
    digests: &BTreeSet<&'a str>,
) -> Result<Vec<Receipt<'a>>, &'static str> {
    let mut result = Vec::with_capacity(digests.len());
    let mut remaining = MAX_TOTAL_RECEIPT_BYTES;
    for &digest in digests {
        let path = root.join(RECEIPT_DIR).join(format!("{digest}.json"));
        let bytes = read_project_json(&path, remaining.min(MAX_RECEIPT_BYTES))?;
        remaining -= bytes.len();
        if format!("{:x}", Sha256::digest(&bytes)) != digest {
            return Err("task provenance receipt hash does not match its reference");
        }
        let receipt: Value =
            serde_json::from_slice(&bytes).map_err(|_| "invalid task provenance receipt JSON")?;
        // The writer uses compact serde_json serialization with the same
        // object-order feature. A round trip also rejects duplicate keys.
        if serde_json::to_vec(&receipt).is_ok_and(|canonical| canonical == bytes) {
            result.push(Receipt {
                digest,
                gate_state: validate_receipt(&receipt)?,
            });
        } else {
            return Err("task provenance receipt is not compact canonical JSON");
        }
    }
    Ok(result)
}

fn validate_receipt(receipt: &Value) -> Result<&'static str, &'static str> {
    if receipt["schema_version"].as_u64() != Some(1)
        || receipt["kind"].as_str() != Some("doofus_committed_provenance")
        || receipt["reports"]
            .as_object()
            .is_none_or(serde_json::Map::is_empty)
        || receipt["changed_paths"].as_array().is_none()
    {
        return Err("unsupported task provenance receipt schema or kind");
    }
    let src = receipt["source_revision"]
        .as_str()
        .filter(|hash| matches!(hash.len(), 40 | 64) && is_hex(hash, hash.len()))
        .ok_or("invalid source revision in task provenance receipt")?;
    if !receipt["base_revision"]
        .as_str()
        .is_some_and(|hash| is_hex(hash, src.len()))
    {
        return Err("invalid base revision in task provenance receipt");
    }
    let gate = &receipt["completion_gate"];
    let empty = gate["blockers"]
        .as_array()
        .ok_or("invalid task provenance completion gate")?
        .is_empty();
    match gate["gate_state"].as_str() {
        Some("passed") if empty => Ok("passed"),
        Some("blocked") if !empty => Ok("blocked"),
        _ => Err("invalid task provenance completion gate"),
    }
}

fn is_lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_hex(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn node(
    id: String,
    node_type: &str,
    label: &str,
    state: &str,
    source: &str,
    source_ref: String,
    metadata: Map<String, Value>,
) -> UrneNode {
    UrneNode {
        id,
        node_type: node_type.into(),
        label: label.into(),
        state: state.into(),
        source: source.into(),
        source_ref,
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        metadata,
        provenance: Map::from_iter([
            ("kind".into(), json!("source_subsystem")),
            ("name".into(), json!(source)),
        ]),
    }
}

fn prepare_node(
    graph: &UrneProjection,
    nodes: &BTreeMap<&str, usize>,
    new_nodes: &mut Vec<UrneNode>,
    node: UrneNode,
) -> Result<(), &'static str> {
    if let Some(&index) = nodes.get(node.id.as_str()) {
        let existing = &graph.nodes[index];
        if existing.node_type != node.node_type
            || existing.source != node.source
            || existing.source_ref != node.source_ref
            || existing.state != node.state
            || existing.metadata != node.metadata
        {
            return Err("memory URNE task-link identity conflicts with existing node");
        }
    } else {
        new_nodes.push(node);
    }
    Ok(())
}

fn reaches(outgoing: &[Vec<usize>], from: usize, to: usize) -> bool {
    let mut pending = vec![from];
    let mut seen = vec![false; outgoing.len()];
    seen[from] = true;
    while let Some(node) = pending.pop() {
        if node == to {
            return true;
        }
        for &next in &outgoing[node] {
            if !seen[next] {
                seen[next] = true;
                pending.push(next);
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory_urne;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_FIXTURE: AtomicUsize = AtomicUsize::new(0);
    const ID: &str = "fixture-task";

    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "memory-task-links-{}-{}",
                std::process::id(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            fs::create_dir_all(path.join(RECEIPT_DIR)).unwrap();
            Self(path)
        }

        fn ledger(&self, tasks: Vec<Value>) {
            fs::write(
                self.0.join(".doofus/task-ledger.json"),
                serde_json::to_vec(&json!({"schema_version":1,"revision":1,"tasks":tasks}))
                    .unwrap(),
            )
            .unwrap();
        }

        fn receipt(&self, bytes: &[u8]) -> (String, PathBuf) {
            let digest = format!("{:x}", Sha256::digest(bytes));
            let reference = format!("{RECEIPT_PREFIX}{digest}{RECEIPT_SUFFIX}");
            let path = self.0.join(RECEIPT_DIR).join(format!("{digest}.json"));
            fs::write(&path, bytes).unwrap();
            (reference, path)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn task(id: &str, refs: &[&str], children: Vec<Value>) -> Value {
        json!({
            "task_id": id, "state": "verified", "title": "PRIVATE-TASK-TITLE",
            "verification_evidence": refs, "children": children,
        })
    }

    fn record(id: &str, task: &str) -> MemoryRecord {
        MemoryRecord {
            checksum: String::new(),
            id: id.into(),
            record_type: "PRIVATE-TYPE".into(),
            class: "operational".into(),
            subject: "PRIVATE-SUBJECT".into(),
            content: "PRIVATE-RECORD".into(),
            status: "accepted".into(),
            scope: BTreeMap::from([("task".into(), Some(task.into()))]),
            authority_source: "project".into(),
            authority_strength: "verified".into(),
            validity_from: "2026-12-03T10:00:00Z".into(),
            validity_until: None,
            ttl: None,
            updated_at: "2026-12-03T10:00:00Z".into(),
            quarantined: false,
            edges: Vec::new(),
            record_version: 1,
            provenance_status: None,
        }
    }

    fn receipt() -> Value {
        json!({
            "schema_version": 1,
            "kind": "doofus_committed_provenance",
            "source_revision": "a".repeat(40),
            "base_revision": "b".repeat(40),
            "changed_paths": ["PRIVATE-PATH"],
            "reports": {"project:root": {"PRIVATE-REPORT": true}},
            "completion_gate": {"gate_state": "passed", "blockers": []},
        })
    }

    #[test]
    fn exact_task_and_receipt_are_deduplicated_linked_and_redacted() {
        let root = Temp::new();
        let (reference, _) = root.receipt(&serde_json::to_vec(&receipt()).unwrap());
        root.ledger(vec![task(
            "PRIVATE-PARENT",
            &[],
            vec![
                task(
                    ID,
                    &[
                        &reference,
                        "private/outside.json#completion_gate",
                        &reference,
                    ],
                    Vec::new(),
                ),
                task("PRIVATE-OTHER-TASK", &[], Vec::new()),
            ],
        )]);
        let in_scope = record("mem_visible", ID);
        let unrelated = record("mem_other", "PRIVATE-OTHER-TASK");
        let absent = record("mem_not_projected", ID);
        let mut graph = memory_urne::project(&[in_scope.clone(), unrelated.clone()]).unwrap();
        let visible = [in_scope, unrelated, absent];
        attach(&root.0, ID, &visible, &mut graph).unwrap();
        let again = graph.clone();
        attach(&root.0, ID, &visible, &mut graph).unwrap();
        assert_eq!(graph, again);
        assert_eq!(graph.nodes.len(), 4);
        assert_eq!(graph.edges.len(), 2);
        assert!(graph.edges.iter().any(|edge| {
            edge.source == "memory:mem_visible"
                && edge.target == "task:fixture-task"
                && edge.edge_type == "applies_to"
        }));
        assert!(graph.edges.iter().any(|edge| {
            edge.source == "task:fixture-task"
                && edge.target.starts_with("evidence:sha256:")
                && edge.edge_type == "supported_by"
        }));
        let evidence = graph
            .nodes
            .iter()
            .find(|node| node.node_type == "evidence")
            .unwrap();
        assert_eq!(evidence.metadata["gate_state"], "passed");
        assert_eq!(evidence.parent_ids, ["task:fixture-task"]);
        let serialized = serde_json::to_string(&graph).unwrap();
        for private in ["PRIVATE-", "private/outside", "mem_not_projected"] {
            assert!(!serialized.contains(private));
        }
    }

    #[test]
    fn no_present_task_scoped_memory_means_no_files_or_graph_changes() {
        let root = Temp::new();
        let mut graph = memory_urne::project(&[record("mem_other", "other")]).unwrap();
        let original = graph.clone();
        attach(&root.0, ID, &[record("mem_absent", ID)], &mut graph).unwrap();
        assert_eq!(graph, original);
        assert!(attach(&root.0, "../unsafe", &[], &mut graph).is_err());
        assert_eq!(graph, original);
    }

    #[test]
    fn bad_receipts_and_duplicate_tasks_fail_without_partial_graph_output() {
        let root = Temp::new();
        let good = serde_json::to_vec(&receipt()).unwrap();
        let (valid, _) = root.receipt(&good);
        let (tampered, path) =
            root.receipt(&serde_json::to_vec(&json!({"not":"receipt"})).unwrap());
        fs::write(path, &good).unwrap();
        let pretty = serde_json::to_vec_pretty(&receipt()).unwrap();
        let (noncompact, _) = root.receipt(&pretty);
        let (wrong_kind, _) = root.receipt(
            &serde_json::to_vec(&json!({"schema_version":1,"kind":"unexpected"})).unwrap(),
        );
        let missing = format!("{RECEIPT_PREFIX}{}{RECEIPT_SUFFIX}", "c".repeat(64));
        let traversal = format!("{RECEIPT_PREFIX}../outside{RECEIPT_SUFFIX}");
        let visible = [record("mem_visible", ID)];
        let original = memory_urne::project(&visible).unwrap();

        for bad in [&tampered, &noncompact, &wrong_kind, &missing, &traversal] {
            root.ledger(vec![task(ID, &[&valid, bad], Vec::new())]);
            let mut graph = original.clone();
            assert!(attach(&root.0, ID, &visible, &mut graph).is_err());
            assert_eq!(graph, original);
        }
        root.ledger(vec![task(ID, &[], vec![task(ID, &[&valid], Vec::new())])]);
        let mut graph = original.clone();
        assert_eq!(
            attach(&root.0, ID, &visible, &mut graph),
            Err("duplicate task ID in project task ledger")
        );
        assert_eq!(graph, original);
    }

    #[cfg(unix)]
    #[test]
    fn named_receipt_symlink_does_not_read_outside_project() {
        use std::os::unix::fs::symlink;
        let root = Temp::new();
        let outside = Temp::new();
        let (reference, outside_path) = outside.receipt(&serde_json::to_vec(&receipt()).unwrap());
        symlink(
            &outside_path,
            root.0
                .join(RECEIPT_DIR)
                .join(outside_path.file_name().unwrap()),
        )
        .unwrap();
        root.ledger(vec![task(ID, &[&reference], Vec::new())]);
        let visible = [record("mem_visible", ID)];
        let mut graph = memory_urne::project(&visible).unwrap();
        let original = graph.clone();
        assert!(attach(&root.0, ID, &visible, &mut graph).is_err());
        assert_eq!(graph, original);
    }
}
