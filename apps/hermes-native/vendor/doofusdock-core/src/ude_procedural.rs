//! Reactive Dependency Graph for Universal Dependency Engine (UDE) integration across
//! procedural SDF geometry, lighting environments, materials, and composable widget anatomies.
//!
//! Pure graph model with cycle rejection, topological invalidation propagation, generation
//! stamps, and Debug Bridge diagnostics.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Stable reactive node identity inside the procedural rendering dependency graph.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum ProceduralNodeKey {
    GlobalLight,
    EnvironmentLight,
    PanelLight(String),
    SdfDef(String),
    Material(String),
    HeightMap(String),
    ReflectionSource(String),
    OpticalBackdrop(String),
    Anatomy(String),
    ControlState(String),
}

/// Fault emitted when an edge would introduce a cycle into the UDE dependency graph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProceduralCycleError {
    pub from: ProceduralNodeKey,
    pub to: ProceduralNodeKey,
    pub detail: String,
}

impl std::fmt::Display for ProceduralCycleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.detail)
    }
}

impl std::error::Error for ProceduralCycleError {}

/// Directed acyclic reactive graph propagating minimal downstream invalidations.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProceduralDependencyGraph {
    nodes: BTreeSet<ProceduralNodeKey>,
    edges: BTreeMap<ProceduralNodeKey, BTreeSet<ProceduralNodeKey>>,
    generations: BTreeMap<ProceduralNodeKey, u64>,
    last_invalidation: Vec<ProceduralNodeKey>,
}

impl ProceduralDependencyGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ensure_node(&mut self, key: ProceduralNodeKey) {
        self.generations.entry(key.clone()).or_insert(1);
        self.nodes.insert(key);
    }

    /// Add directed dependency `from -> to` (`from` updates `to`), failing fast on cycles.
    pub fn add_dependency(
        &mut self,
        from: ProceduralNodeKey,
        to: ProceduralNodeKey,
    ) -> Result<(), ProceduralCycleError> {
        if from == to {
            return Err(ProceduralCycleError {
                from,
                to,
                detail: "Self-referential procedural dependency edge is forbidden".into(),
            });
        }
        if self.can_reach(&to, &from) {
            return Err(ProceduralCycleError {
                from,
                to,
                detail: "Adding procedural dependency edge would create a cycle".into(),
            });
        }
        self.ensure_node(from.clone());
        self.ensure_node(to.clone());
        self.edges.entry(from).or_default().insert(to);
        Ok(())
    }

    fn can_reach(&self, start: &ProceduralNodeKey, target: &ProceduralNodeKey) -> bool {
        let mut stack = vec![start];
        let mut visited = BTreeSet::new();
        while let Some(cur) = stack.pop() {
            if cur == target {
                return true;
            }
            if !visited.insert(cur) {
                continue;
            }
            if let Some(nexts) = self.edges.get(cur) {
                for nxt in nexts {
                    stack.push(nxt);
                }
            }
        }
        false
    }

    /// Invalidate `root` and return all affected nodes in deterministic topological order.
    pub fn mark_dirty(&mut self, root: &ProceduralNodeKey) -> Vec<ProceduralNodeKey> {
        self.ensure_node(root.clone());
        let mut reachable = BTreeSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(root.clone());
        while let Some(cur) = queue.pop_front() {
            if !reachable.insert(cur.clone()) {
                continue;
            }
            if let Some(children) = self.edges.get(&cur) {
                for child in children {
                    queue.push_back(child.clone());
                }
            }
        }

        let mut indegree: BTreeMap<ProceduralNodeKey, usize> =
            reachable.iter().map(|k| (k.clone(), 0)).collect();
        for src in &reachable {
            if let Some(children) = self.edges.get(src) {
                for dst in children {
                    if let Some(cnt) = indegree.get_mut(dst) {
                        *cnt += 1;
                    }
                }
            }
        }

        let mut ready: VecDeque<ProceduralNodeKey> = indegree
            .iter()
            .filter_map(|(k, &deg)| if deg == 0 { Some(k.clone()) } else { None })
            .collect();
        let mut ordered = Vec::with_capacity(reachable.len());
        while let Some(cur) = ready.pop_front() {
            let epoch = self.generations.entry(cur.clone()).or_insert(1);
            *epoch = epoch.saturating_add(1);
            ordered.push(cur.clone());
            if let Some(children) = self.edges.get(&cur) {
                for dst in children {
                    if let Some(cnt) = indegree.get_mut(dst) {
                        *cnt = cnt.saturating_sub(1);
                        if *cnt == 0 {
                            ready.push_back(dst.clone());
                        }
                    }
                }
            }
        }
        self.last_invalidation = ordered.clone();
        ordered
    }

    pub fn generation_of(&self, key: &ProceduralNodeKey) -> u64 {
        self.generations.get(key).copied().unwrap_or(0)
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.values().map(BTreeSet::len).sum()
    }

    pub fn last_invalidation(&self) -> &[ProceduralNodeKey] {
        &self.last_invalidation
    }

    pub fn edges_snapshot(&self) -> Vec<(ProceduralNodeKey, ProceduralNodeKey)> {
        let mut out = Vec::new();
        for (src, dsts) in &self.edges {
            for dst in dsts {
                out.push((src.clone(), dst.clone()));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_propagation_is_minimal_topological_and_cycle_safe() {
        let mut g = ProceduralDependencyGraph::new();
        g.add_dependency(
            ProceduralNodeKey::GlobalLight,
            ProceduralNodeKey::PanelLight("fx".into()),
        )
        .unwrap();
        g.add_dependency(
            ProceduralNodeKey::PanelLight("fx".into()),
            ProceduralNodeKey::Anatomy("synth_knob".into()),
        )
        .unwrap();
        g.add_dependency(
            ProceduralNodeKey::Material("brushed_brass".into()),
            ProceduralNodeKey::Anatomy("tactile_button".into()),
        )
        .unwrap();

        // Cycle must fail fast
        assert!(
            g.add_dependency(
                ProceduralNodeKey::Anatomy("synth_knob".into()),
                ProceduralNodeKey::GlobalLight,
            )
            .is_err()
        );

        let before_btn = g.generation_of(&ProceduralNodeKey::Anatomy("tactile_button".into()));
        let dirty = g.mark_dirty(&ProceduralNodeKey::GlobalLight);
        assert_eq!(
            dirty,
            vec![
                ProceduralNodeKey::GlobalLight,
                ProceduralNodeKey::PanelLight("fx".into()),
                ProceduralNodeKey::Anatomy("synth_knob".into()),
            ]
        );
        // Unrelated control branch stays clean
        assert_eq!(
            g.generation_of(&ProceduralNodeKey::Anatomy("tactile_button".into())),
            before_btn
        );
    }
}
