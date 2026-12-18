//! Test-only AUD-06 experiment against the pinned, vendored Dock UDE graph.
use doofusdock_core::{ProceduralDependencyGraph as Graph, ProceduralNodeKey as Key};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::hint::black_box;
use std::time::Instant;

// The candidate owns a second index to distinguish duplicates. Its memory
// and insertion costs are part of the experiment.
#[derive(Default)]
struct Indexed {
    graph: Graph,
    edges: BTreeSet<(Key, Key)>,
}
impl Indexed {
    fn add(&mut self, from: Key, to: Key) -> Result<(), String> {
        let pair = (from.clone(), to.clone());
        if self.edges.contains(&pair) {
            return Ok(());
        }
        self.edges
            .len()
            .checked_add(1)
            .ok_or("edge count overflow")?;
        self.graph
            .add_dependency(from, to)
            .map_err(|e| e.to_string())?;
        self.edges.insert(pair);
        Ok(())
    }
    fn count(&self) -> usize {
        self.edges.len()
    }
}

fn edges(n: usize) -> Vec<(Key, Key)> {
    let nodes: Vec<_> = (0..n)
        .map(|i| Key::Anatomy(format!("node-{i:05}")))
        .collect();
    let mut pairs = Vec::new();
    for i in 0..n - 1 {
        pairs.push((nodes[i].clone(), nodes[i + 1].clone()));
        if i + 2 < n {
            pairs.push((nodes[i].clone(), nodes[i + 2].clone()));
        }
        if i % 10 == 0 {
            pairs.push((nodes[i].clone(), nodes[i + 1].clone()));
        }
    }
    pairs
}
fn baseline(pairs: &[(Key, Key)]) -> Graph {
    let mut graph = Graph::new();
    for (a, b) in pairs {
        graph.add_dependency(a.clone(), b.clone()).unwrap();
    }
    graph
}
fn indexed(pairs: &[(Key, Key)]) -> Indexed {
    let mut graph = Indexed::default();
    for (a, b) in pairs {
        graph.add(a.clone(), b.clone()).unwrap();
    }
    graph
}
fn timed(mut work: impl FnMut()) -> f64 {
    let start = Instant::now();
    work();
    start.elapsed().as_secs_f64() * 1000.0
}
fn summary(mut times: Vec<f64>) -> Value {
    times.sort_by(f64::total_cmp);
    json!({"median_ms":times[times.len()/2],"samples_ms":times})
}
#[test]
fn indexed_count_preserves_graph_and_rejections() {
    let pairs = edges(32);
    let mut a = baseline(&pairs);
    let mut b = indexed(&pairs);
    assert_eq!(a, b.graph);
    assert_eq!(a.edge_count(), b.count());
    let first = Key::Anatomy("node-00000".into());
    let last = Key::Anatomy("node-00031".into());
    for (from, to) in [
        (last.clone(), first.clone()),
        (first.clone(), first.clone()),
    ] {
        let before_a = a.clone();
        let before_b = b.graph.clone();
        assert!(a.add_dependency(from.clone(), to.clone()).is_err());
        assert!(b.add(from, to).is_err());
        assert_eq!(a, before_a);
        assert_eq!(b.graph, before_b);
        assert_eq!(a.edge_count(), b.count());
    }
    assert_eq!(a.mark_dirty(&first), b.graph.mark_dirty(&first));
    assert_eq!(a, b.graph);
}

#[test]
#[ignore = "bounded synthetic benchmark; run explicitly"]
fn measure_ude_count_with_maintenance() {
    let mut cases = Vec::new();
    for size in [100, 1000, 5000] {
        let pairs = edges(size);
        let a = baseline(&pairs);
        let b = indexed(&pairs);
        assert_eq!(a, b.graph);
        assert_eq!(a.edge_count(), b.count());
        let mut build_a = Vec::new();
        let mut build_b = Vec::new();
        let mut read_a = Vec::new();
        let mut read_b = Vec::new();
        for round in 0..5 {
            let ba = || {
                timed(|| {
                    black_box(baseline(black_box(&pairs)));
                })
            };
            let bb = || {
                timed(|| {
                    black_box(indexed(black_box(&pairs)));
                })
            };
            let ra = || {
                timed(|| {
                    for _ in 0..1000 {
                        black_box(black_box(&a).edge_count());
                    }
                })
            };
            let rb = || {
                timed(|| {
                    for _ in 0..1000 {
                        black_box(black_box(&b).count());
                    }
                })
            };
            let (x, y, z, w) = if round % 2 == 0 {
                (ba(), bb(), ra(), rb())
            } else {
                let y = bb();
                let x = ba();
                let w = rb();
                let z = ra();
                (x, y, z, w)
            };
            build_a.push(x);
            build_b.push(y);
            read_a.push(z);
            read_b.push(w);
        }
        cases.push(json!({"nodes":size,"attempted_insertions":pairs.len(),
            "unique_edges":b.count(),"extra_index_entries":b.edges.len(),"count_calls":1000,
            "full_build":summary(build_a),"indexed_build":summary(build_b),
            "scan_count":summary(read_a),"indexed_count":summary(read_b)}));
    }
    println!(
        "AUDIT_UDE_BENCH={}",
        json!({"schema_version":1,"cases":cases,
        "method":"Pinned Dock graph, debug build, five alternating runs. Build includes duplicate and index maintenance; read times cover 1000 calls.",
        "limitations":["Synthetic DAGs. Extra index entries are counted; allocator bytes and OS memory are not measured.",
            "The test-only index changes storage and serialization requirements; no production speedup is claimed."]})
    );
}
