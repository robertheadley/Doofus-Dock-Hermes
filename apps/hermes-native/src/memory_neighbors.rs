//! Bounded, read-only neighborhood of an already scoped memory projection.

use crate::memory_urne::relation;
use doofusdock_core::UrneProjection;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_HOPS: u8 = 3;
const MAX_NEIGHBORS: usize = 64;
const MAX_GRAPH_NODES: usize = 4096;
const MAX_GRAPH_EDGES: usize = MAX_GRAPH_NODES * 2;
const UNAVAILABLE: &str = "memory record is not available in this scope";

fn visible_id(id: &str) -> Option<&str> {
    let id = id.strip_prefix("memory:")?;
    ((3..=128).contains(&id.len())
        && id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(&byte)
        }))
    .then_some(id)
}

/// Return shortest-hop neighbors in either direction of the visible graph.
/// Endpoint identifiers in the returned trace are bare memory record IDs.
/// Returned relationships retain their stored direction; only links between
/// selected records or the anchor are returned. Depth is a query boundary,
/// not truncation. The caller must scope the projection before invoking this.
pub fn neighbors(
    graph: &UrneProjection,
    record_id: &str,
    max_hops: u8,
) -> Result<Value, &'static str> {
    if !(1..=MAX_HOPS).contains(&max_hops) {
        return Err("memory neighbor depth must be between 1 and 3");
    }
    if graph.nodes.len() > MAX_GRAPH_NODES || graph.edges.len() > MAX_GRAPH_EDGES {
        return Err("memory neighbor projection exceeds its graph budget");
    }

    let ids: Vec<_> = graph
        .nodes
        .iter()
        .filter(|node| node.node_type == "memory")
        .filter_map(|node| visible_id(&node.id).filter(|id| *id == node.source_ref))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let indexes: BTreeMap<_, _> = ids.iter().copied().zip(0..).collect();
    let &anchor = indexes.get(record_id).ok_or(UNAVAILABLE)?;

    let mut linked = vec![BTreeSet::new(); ids.len()];
    let mut links = BTreeSet::new();
    for edge in &graph.edges {
        let (Some(source), Some(target)) = (
            visible_id(&edge.source)
                .and_then(|id| indexes.get(id))
                .copied(),
            visible_id(&edge.target)
                .and_then(|id| indexes.get(id))
                .copied(),
        ) else {
            continue;
        };
        if source == target || relation(&edge.edge_type) != Some(edge.edge_type.as_str()) {
            continue;
        }
        linked[source].insert(target);
        linked[target].insert(source);
        links.insert((source, target, edge.edge_type.as_str()));
    }

    let mut distance = vec![None; ids.len()];
    let mut pending = VecDeque::from([(anchor, 0_u8)]);
    distance[anchor] = Some(0);
    while let Some((current, hops)) = pending.pop_front() {
        if hops == max_hops {
            continue;
        }
        for &adjacent in &linked[current] {
            if distance[adjacent].is_none() {
                distance[adjacent] = Some(hops + 1);
                pending.push_back((adjacent, hops + 1));
            }
        }
    }

    let mut reached: Vec<_> = distance
        .into_iter()
        .enumerate()
        .filter_map(|(index, hops)| hops.filter(|hops| *hops > 0).map(|hops| (hops, index)))
        .collect();
    reached.sort_unstable(); // IDs were indexed in lexical order.
    let truncated = reached.len() > MAX_NEIGHBORS;
    reached.truncate(MAX_NEIGHBORS);

    let mut selected = vec![false; ids.len()];
    selected[anchor] = true;
    let neighbors: Vec<_> = reached
        .into_iter()
        .map(|(distance, index)| {
            selected[index] = true;
            json!({"record_id": ids[index], "distance": distance})
        })
        .collect();

    let edges: Vec<_> = links
        .into_iter()
        .filter(|&(source, target, _)| selected[source] && selected[target])
        .map(|(source, target, kind)| {
            json!({"source": ids[source], "target": ids[target], "type": kind})
        })
        .collect();

    Ok(json!({
        "record_id": ids[anchor],
        "neighbors": neighbors,
        "edges": edges,
        "truncated": truncated,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::{URNE_VERSION, UrneEdge, UrneNode};

    fn graph(records: &[&str], edges: &[(&str, &str, &str)]) -> UrneProjection {
        UrneProjection {
            version: URNE_VERSION,
            nodes: records
                .iter()
                .map(|id| UrneNode {
                    id: format!("memory:{id}"),
                    node_type: "memory".into(),
                    label: "never-copy-graph-text".into(),
                    state: "unknown".into(),
                    source: "memory".into(),
                    source_ref: (*id).into(),
                    parent_ids: vec![],
                    child_ids: vec![],
                    metadata: Default::default(),
                    provenance: Default::default(),
                })
                .collect(),
            edges: edges
                .iter()
                .map(|(source, target, kind)| UrneEdge {
                    source: format!("memory:{source}"),
                    target: format!("memory:{target}"),
                    edge_type: (*kind).into(),
                    metadata: Default::default(),
                    provenance: Default::default(),
                })
                .collect(),
            diagnostics: vec![],
            sources: Default::default(),
        }
    }

    #[test]
    fn traverses_both_directions_without_reversing_actual_edges() {
        let graph = graph(
            &["mem_z", "mem_b", "mem_x", "mem_a", "mem_0"],
            &[
                ("mem_b", "mem_a", "references"),
                ("mem_a", "mem_0", "supported_by"),
                ("mem_z", "mem_b", "references"),
                ("mem_x", "mem_z", "references"),
            ],
        );
        let direct = neighbors(&graph, "mem_a", 1).unwrap();
        assert_eq!(
            direct["neighbors"],
            json!([{"record_id":"mem_0","distance":1},{"record_id":"mem_b","distance":1}])
        );
        assert_eq!(
            direct["edges"],
            json!([
                {"source":"mem_a","target":"mem_0","type":"supported_by"},
                {"source":"mem_b","target":"mem_a","type":"references"}
            ])
        );
        assert_eq!(direct["truncated"], false);
        let deep = neighbors(&graph, "mem_a", 3).unwrap();
        assert_eq!(
            deep["neighbors"][2],
            json!({"record_id":"mem_z","distance":2})
        );
        assert_eq!(
            deep["neighbors"][3],
            json!({"record_id":"mem_x","distance":3})
        );
        assert_eq!(deep["truncated"], false);
    }

    #[test]
    fn hides_missing_and_non_memory_endpoints_before_traversal() {
        let mut graph = graph(
            &["mem_anchor", "mem_known", "mem_task", "mem_fake"],
            &[
                ("mem_task", "mem_anchor", "references"),
                ("mem_anchor", "mem_hidden", "references"),
                ("mem_hidden", "mem_known", "references"),
                ("mem_fake", "mem_anchor", "references"),
                ("mem_anchor", "mem_known", "unsupported_private_text"),
            ],
        );
        graph.nodes[2].node_type = "task".into();
        graph.nodes[3].source_ref = "private_metadata".into();
        let safe = neighbors(&graph, "mem_anchor", 3).unwrap();
        assert_eq!(safe["neighbors"], json!([]));
        assert_eq!(safe["edges"], json!([]));
        assert_eq!(neighbors(&graph, "mem_task", 1), Err(UNAVAILABLE));
        assert_eq!(neighbors(&graph, "mem_hidden", 1), Err(UNAVAILABLE));
        for secret in ["private", "mem_hidden", "mem_task", "never-copy"] {
            assert!(!safe.to_string().contains(secret));
        }
        assert!(neighbors(&graph, "mem_anchor", 0).is_err());
        assert!(neighbors(&graph, "mem_anchor", 4).is_err());
    }

    #[test]
    fn selects_shortest_paths_and_deduplicates_by_directed_edge_identity() {
        let mut graph = graph(
            &["mem_root", "mem_far", "mem_mid", "mem_near"],
            &[
                ("mem_mid", "mem_root", "depends_on"),
                ("mem_mid", "mem_near", "references"),
                ("mem_near", "mem_root", "references"),
                ("mem_near", "mem_far", "references"),
                ("mem_near", "mem_far", "references"),
            ],
        );
        let original = neighbors(&graph, "mem_root", 3).unwrap();
        graph.nodes.reverse();
        graph.edges.reverse();
        assert_eq!(original, neighbors(&graph, "mem_root", 3).unwrap());
        assert_eq!(
            original["neighbors"],
            json!([
                {"record_id":"mem_mid","distance":1},
                {"record_id":"mem_near","distance":1},
                {"record_id":"mem_far","distance":2}
            ])
        );
        assert_eq!(original["edges"].as_array().unwrap().len(), 4);
    }

    #[test]
    fn truncates_only_reachable_neighbors_beyond_the_count_budget() {
        let turns: Vec<_> = (0..66).map(|i| format!("mem_{i:02}")).collect();
        let ids: Vec<_> = std::iter::once("mem_root")
            .chain(turns.iter().map(String::as_str))
            .collect();
        let links: Vec<_> = turns
            .iter()
            .map(|id| (id.as_str(), "mem_root", "references"))
            .collect();
        let graph = graph(&ids, &links);
        let limited = neighbors(&graph, "mem_root", 1).unwrap();
        assert_eq!(
            limited["neighbors"].as_array().unwrap().len(),
            MAX_NEIGHBORS
        );
        assert_eq!(limited["edges"].as_array().unwrap().len(), MAX_NEIGHBORS);
        assert_eq!(limited["neighbors"][63]["record_id"], "mem_63");
        assert_eq!(limited["truncated"], true);
        assert!(!limited.to_string().contains("mem_64"));
    }
}
