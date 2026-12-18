//! Measure graph counting and sparse invalidation on the actual UDE graph.
//! Run with cargo run --locked --release -p doofusdock-core --example architecture_graph_bench.
use doofusdock_core::{ProceduralDependencyGraph, ProceduralNodeKey};
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let mut cases = Vec::new();
    for size in [100usize, 1000, 5000] {
        let mut graph = ProceduralDependencyGraph::new();
        let nodes: Vec<_> = (0..size)
            .map(|i| ProceduralNodeKey::Anatomy(format!("node-{i}")))
            .collect();
        for pair in nodes.windows(2) {
            graph
                .add_dependency(pair[0].clone(), pair[1].clone())
                .expect("chain");
        }
        let cached_count = graph.edge_count();
        assert_eq!(cached_count, size - 1);
        let mut scan_ns = Vec::new();
        let mut cached_ns = Vec::new();
        let mut sparse_ns = Vec::new();
        let mut broad_ns = Vec::new();
        for _ in 0..5 {
            let start = Instant::now();
            for _ in 0..1000 {
                assert_eq!(black_box(&graph).edge_count(), cached_count);
            }
            scan_ns.push(start.elapsed().as_nanos());
            let start = Instant::now();
            for _ in 0..1000 {
                assert_eq!(black_box(cached_count), size - 1);
            }
            cached_ns.push(start.elapsed().as_nanos());
            let start = Instant::now();
            for _ in 0..20 {
                assert_eq!(graph.mark_dirty(&nodes[size - 1]).len(), 1);
            }
            sparse_ns.push(start.elapsed().as_nanos());
            let start = Instant::now();
            for _ in 0..20 {
                assert_eq!(graph.mark_dirty(&nodes[0]).len(), size);
            }
            broad_ns.push(start.elapsed().as_nanos());
        }
        cases.push(serde_json::json!({
            "nodes": size, "edges": cached_count, "count_iterations": 1000,
            "invalidation_iterations": 20, "scan_ns": scan_ns, "cached_read_ns": cached_ns,
            "sparse_invalidation_ns": sparse_ns, "broad_invalidation_ns": broad_ns
        }));
    }
    println!(
        "{}",
        serde_json::json!({
            "schema": 1, "debug_assertions": cfg!(debug_assertions),
            "method": "Actual UDE graph; cached read excludes maintenance cost. No production speedup inferred.",
            "cases": cases
        })
    );
}
