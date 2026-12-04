//! Validate a proposed subtree without changing the task ledger or granting execution.

use super::{Requirement, requirement_id_valid, text_valid};
use doofusdock_core::{URNE_VERSION, UrneEdge, UrneNode, UrneProjection};
use serde::{Deserialize, Serialize};
use serde_json::{Map, json};
use std::collections::{BTreeMap, BTreeSet};

const MAX_STEPS: usize = 64;
const MAX_DEPENDENCIES: usize = 16;
const MAX_ASSIGNMENTS: usize = 16;
const MAX_DEPTH: usize = 16;
const SOURCE: &str = "Doofus prompt compiler: proposed plan (not persisted)";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProposedPlan {
    steps: Vec<Step>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Step {
    id: String,
    parent_id: Option<String>,
    objective: String,
    #[serde(default)]
    depends_on: Vec<String>,
    #[serde(default)]
    requirement_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    blocked_reason: Option<String>,
}

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd, Serialize)]
struct Blocker<'a> {
    code: &'static str,
    step_id: Option<&'a str>,
    requirement_id: Option<&'a str>,
    related_step_id: Option<&'a str>,
}

#[derive(Serialize)]
pub(super) struct ValidatedPlan {
    assessment: &'static str,
    steps: Vec<Step>,
    /// Gates whose prerequisites appear first; not a launch schedule.
    completion_order: Vec<String>,
    blockers: Vec<OwnedBlocker>,
}

impl ValidatedPlan {
    pub(super) fn is_blocked(&self) -> bool {
        !self.blockers.is_empty()
    }
}

// Owned IDs in the canonical result survive the request that produced it.
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd, Serialize)]
struct OwnedBlocker {
    code: &'static str,
    step_id: Option<String>,
    requirement_id: Option<String>,
    related_step_id: Option<String>,
}

impl Blocker<'_> {
    fn owned(self) -> OwnedBlocker {
        OwnedBlocker {
            code: self.code,
            step_id: self.step_id.map(str::to_owned),
            requirement_id: self.requirement_id.map(str::to_owned),
            related_step_id: self.related_step_id.map(str::to_owned),
        }
    }
}

fn order(prerequisites: &[BTreeSet<usize>]) -> Option<Vec<usize>> {
    let mut waits: Vec<_> = prerequisites.iter().map(BTreeSet::len).collect();
    let mut followers = vec![Vec::new(); waits.len()];
    for (step, needs) in prerequisites.iter().enumerate() {
        for &need in needs {
            followers[need].push(step);
        }
    }
    let mut ready: BTreeSet<_> = waits
        .iter()
        .enumerate()
        .filter_map(|(index, &count)| (count == 0).then_some(index))
        .collect();
    let mut order = Vec::with_capacity(waits.len());
    while let Some(index) = ready.pop_first() {
        order.push(index);
        for &step in &followers[index] {
            waits[step] -= 1;
            if waits[step] == 0 {
                ready.insert(step);
            }
        }
    }
    (order.len() == waits.len()).then_some(order)
}

pub(super) fn validate(
    mut proposal: ProposedPlan,
    task_id: &str,
    requirements: &[Requirement],
) -> Result<(ValidatedPlan, UrneProjection), &'static str> {
    if !(1..=MAX_STEPS).contains(&proposal.steps.len()) {
        return Err("proposed plan step count must be between 1 and 64");
    }
    let mut ids = BTreeSet::new();
    for step in &proposal.steps {
        if !requirement_id_valid(&step.id)
            || step.id.eq_ignore_ascii_case(task_id)
            || !text_valid(&step.objective, 1024)
            || step
                .blocked_reason
                .as_ref()
                .is_some_and(|why| !text_valid(why, 512))
        {
            return Err("invalid proposed plan step ID, objective, or blocker");
        }
        if !ids.insert(step.id.to_ascii_lowercase()) {
            return Err("duplicate proposed plan step ID");
        }
        if step.depends_on.len() > MAX_DEPENDENCIES || step.requirement_ids.len() > MAX_ASSIGNMENTS
        {
            return Err("proposed plan step exceeds its dependency or requirement budget");
        }
    }
    proposal
        .steps
        .sort_unstable_by(|left, right| left.id.cmp(&right.id));
    for step in &mut proposal.steps {
        step.depends_on.sort_unstable();
        step.requirement_ids.sort_unstable();
        if step.depends_on.windows(2).any(|pair| pair[0] == pair[1])
            || step
                .requirement_ids
                .windows(2)
                .any(|pair| pair[0] == pair[1])
        {
            return Err("duplicate proposed step dependency or requirement link");
        }
    }
    let steps = &proposal.steps;
    let by_id: BTreeMap<_, _> = steps
        .iter()
        .enumerate()
        .map(|(i, step)| (step.id.as_str(), i))
        .collect();
    let by_requirement: BTreeMap<_, _> = requirements
        .iter()
        .map(|item| (item.id.as_str(), item))
        .collect();

    let mut parents = vec![None; steps.len()];
    let mut children = vec![Vec::new(); steps.len()];
    let mut dependencies = vec![BTreeSet::new(); steps.len()];
    for (i, step) in steps.iter().enumerate() {
        if let Some(parent) = &step.parent_id {
            let &parent = by_id
                .get(parent.as_str())
                .ok_or("unknown proposed plan parent")?;
            if i == parent {
                return Err("proposed plan step cannot parent itself");
            }
            parents[i] = Some(parent);
            children[parent].push(i);
        }
        for dependency in &step.depends_on {
            let &dependency = by_id
                .get(dependency.as_str())
                .ok_or("unknown proposed plan dependency")?;
            if i == dependency {
                return Err("proposed plan step cannot depend on itself");
            }
            dependencies[i].insert(dependency);
        }
    }
    for (i, _) in steps.iter().enumerate() {
        let mut seen = BTreeSet::from([i]);
        let mut current = i;
        while let Some(parent) = parents[current] {
            if !seen.insert(parent) {
                return Err("proposed plan parent containment contains a cycle");
            }
            if seen.len() > MAX_DEPTH {
                return Err("proposed plan hierarchy exceeds its depth budget");
            }
            current = parent;
        }
    }
    if order(&dependencies).is_none() {
        return Err("proposed plan dependencies contain a cycle");
    }
    let mut completion_needs = dependencies.clone();
    for (parent, children) in children.iter().enumerate() {
        completion_needs[parent].extend(children.iter().copied());
    }
    let completion =
        order(&completion_needs).ok_or("combined proposed plan URNE links contain a cycle")?;

    let mut assigned_from_leaf = BTreeSet::new();
    let mut blockers = BTreeSet::new();
    let mut blocked = vec![false; steps.len()];
    for &i in &completion {
        let step = &steps[i];
        let mut add = |code: &'static str, requirement_id, related_step_id| {
            blocked[i] = true;
            blockers.insert(Blocker {
                code,
                step_id: Some(step.id.as_str()),
                requirement_id,
                related_step_id,
            });
        };
        if step.blocked_reason.is_some() {
            add("explicit_step_blocker", None, None);
        }
        let is_leaf = children[i].is_empty();
        let mut has_mandatory_check = false;
        for requirement in &step.requirement_ids {
            let item = by_requirement
                .get(requirement.as_str())
                .ok_or("unknown proposed plan requirement")?;
            if is_leaf && item.mandatory {
                has_mandatory_check = true;
                assigned_from_leaf.insert(requirement.as_str());
            }
            if item.mandatory && item.blocked_reason.is_some() {
                add(
                    "mandatory_requirement_blocked",
                    Some(item.id.as_str()),
                    None,
                );
            }
        }
        if is_leaf && !has_mandatory_check {
            add("leaf_has_no_mandatory_check", None, None);
        }
        // Keep dependency and roll-up prerequisites distinct. Neither edge
        // authorizes executing the child or asserting completion.
        let upstream: Vec<_> = completion_needs[i]
            .iter()
            .copied()
            .filter(|&j| blocked[j])
            .collect();
        for j in upstream {
            blocked[i] = true;
            blockers.insert(Blocker {
                code: if dependencies[i].contains(&j) {
                    "dependency_blocked"
                } else {
                    "child_blocked"
                },
                step_id: Some(step.id.as_str()),
                requirement_id: None,
                related_step_id: Some(steps[j].id.as_str()),
            });
        }
    }
    for item in requirements.iter().filter(|item| item.mandatory) {
        if !assigned_from_leaf.contains(item.id.as_str()) {
            blockers.insert(Blocker {
                code: "mandatory_requirement_not_assigned_to_leaf",
                step_id: None,
                requirement_id: Some(item.id.as_str()),
                related_step_id: None,
            });
        }
    }
    let blockers: Vec<_> = blockers.into_iter().map(Blocker::owned).collect();
    let assessment = if blockers.is_empty() {
        "unverified"
    } else {
        "blocked"
    };
    let urne = graph(
        task_id,
        steps,
        &parents,
        &dependencies,
        &blocked,
        assessment,
    );
    let completion_order = completion
        .into_iter()
        .map(|i| steps[i].id.clone())
        .collect();
    Ok((
        ValidatedPlan {
            assessment,
            steps: proposal.steps,
            completion_order,
            blockers,
        },
        urne,
    ))
}

fn graph(
    task_id: &str,
    steps: &[Step],
    parents: &[Option<usize>],
    dependencies: &[BTreeSet<usize>],
    blocked: &[bool],
    assessment: &str,
) -> UrneProjection {
    let root_id = format!("task:{task_id}");
    let mut nodes = vec![node(
        root_id.clone(),
        "task",
        task_id,
        assessment,
        ".doofus/task-ledger.json",
    )];
    for (i, step) in steps.iter().enumerate() {
        let state = if blocked[i] { "blocked" } else { "unverified" };
        let mut node = node(
            format!("step:{task_id}:{}", step.id),
            "step",
            &step.id,
            state,
            "",
        );
        node.metadata
            .insert("requirement_ids".into(), json!(step.requirement_ids));
        nodes.push(node);
    }
    let mut edges = Vec::new();
    for (i, parent) in parents.iter().enumerate() {
        link(
            &mut nodes,
            &mut edges,
            parent.map_or(0, |j| j + 1),
            i + 1,
            "contains",
        );
    }
    for (i, needs) in dependencies.iter().enumerate() {
        for &need in needs {
            link(&mut nodes, &mut edges, i + 1, need + 1, "depends_on");
        }
    }
    for node in &mut nodes {
        node.parent_ids.sort_unstable();
        node.parent_ids.dedup();
        node.child_ids.sort_unstable();
        node.child_ids.dedup();
    }
    nodes.sort_by(|a, b| (&a.node_type, &a.id).cmp(&(&b.node_type, &b.id)));
    edges.sort_by(|a, b| {
        (&a.edge_type, &a.source, &a.target).cmp(&(&b.edge_type, &b.source, &b.target))
    });
    UrneProjection {
        version: URNE_VERSION,
        nodes,
        edges,
        diagnostics: Vec::new(),
        sources: BTreeMap::from([("proposed_plan".into(), SOURCE.into())]),
    }
}

fn node(id: String, kind: &str, label: &str, state: &str, source_ref: &str) -> UrneNode {
    UrneNode {
        id,
        node_type: kind.into(),
        label: label.into(),
        state: state.into(),
        source: SOURCE.into(),
        source_ref: source_ref.into(),
        parent_ids: Vec::new(),
        child_ids: Vec::new(),
        metadata: Map::from_iter([("preview_only".into(), json!(true))]),
        provenance: Map::new(),
    }
}

fn link(nodes: &mut [UrneNode], edges: &mut Vec<UrneEdge>, from: usize, to: usize, kind: &str) {
    let source = nodes[from].id.clone();
    let target = nodes[to].id.clone();
    nodes[from].child_ids.push(target.clone());
    nodes[to].parent_ids.push(source.clone());
    edges.push(UrneEdge {
        source,
        target,
        edge_type: kind.into(),
        metadata: Map::new(),
        provenance: Map::new(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn check(id: &str, blocked: Option<&str>) -> Requirement {
        Requirement {
            id: id.into(),
            text: "Verify exact output".into(),
            verification_method: "cargo test".into(),
            mandatory: true,
            blocked_reason: blocked.map(str::to_owned),
        }
    }

    fn step(id: &str, parent: Option<&str>, deps: &[&str], reqs: &[&str]) -> Value {
        json!({"id":id,"parent_id":parent,"objective":"Test planned behavior","depends_on":deps,"requirement_ids":reqs})
    }

    fn preview(
        steps: Vec<Value>,
        checks: &[Requirement],
    ) -> Result<(Value, UrneProjection), &'static str> {
        let proposal = serde_json::from_value(json!({"steps": steps})).unwrap();
        let (validated, urne) = validate(proposal, "task-root", checks)?;
        Ok((serde_json::to_value(validated).unwrap(), urne))
    }

    #[test]
    fn normalizes_order_without_claiming_execution_or_feasibility() {
        let parent = step("group", None, &[], &[]);
        let a = step("a", Some("group"), &[], &["R1"]);
        let b = step("b", Some("group"), &["a"], &["R2"]);
        let checks = [check("R1", None), check("R2", None)];
        let (first, urne) = preview(vec![parent.clone(), b.clone(), a.clone()], &checks).unwrap();
        let (second, remixed) = preview(vec![a, parent, b], &checks).unwrap();
        assert_eq!(first, second);
        assert_eq!(urne, remixed);
        assert_eq!(first["assessment"], "unverified");
        assert_eq!(first["completion_order"], json!(["a", "b", "group"]));
        assert_eq!(first["blockers"], json!([]));
        assert_eq!(urne.version, URNE_VERSION);
        assert!(
            urne.edges
                .iter()
                .any(|edge| edge.source == "step:task-root:b"
                    && edge.target == "step:task-root:a"
                    && edge.edge_type == "depends_on")
        );
        assert!(urne.edges.iter().any(|edge| edge.source == "task:task-root"
            && edge.target == "step:task-root:group"
            && edge.edge_type == "contains"));
        assert!(
            urne.nodes
                .iter()
                .all(|node| node.metadata["preview_only"] == true)
        );
    }

    #[test]
    fn rejects_ambiguous_or_cyclic_proposals() {
        let checks = [check("R1", None)];
        for (rows, expected) in [
            (
                vec![step("A", None, &[], &[]), step("a", None, &[], &[])],
                "duplicate proposed plan step ID",
            ),
            (
                vec![step("a", Some("missing"), &[], &[])],
                "unknown proposed plan parent",
            ),
            (
                vec![step("a", None, &["missing"], &[])],
                "unknown proposed plan dependency",
            ),
            (
                vec![step("a", None, &[], &["R0"])],
                "unknown proposed plan requirement",
            ),
            (
                vec![
                    step("a", Some("b"), &[], &[]),
                    step("b", Some("a"), &[], &[]),
                ],
                "proposed plan parent containment contains a cycle",
            ),
            (
                vec![step("a", None, &["b"], &[]), step("b", None, &["a"], &[])],
                "proposed plan dependencies contain a cycle",
            ),
            (
                vec![step("a", None, &[], &[]), step("b", Some("a"), &["a"], &[])],
                "combined proposed plan URNE links contain a cycle",
            ),
            (
                vec![step("a", None, &["a"], &[])],
                "proposed plan step cannot depend on itself",
            ),
        ] {
            assert_eq!(preview(rows, &checks).unwrap_err(), expected);
        }
    }

    #[test]
    fn an_optional_check_cannot_make_a_leaf_runnable() {
        let mut optional = check("OPT-1", None);
        optional.mandatory = false;
        let (plan, _) = preview(vec![step("work", None, &[], &["OPT-1"])], &[optional]).unwrap();
        assert_eq!(plan["assessment"], "blocked");
        assert_eq!(plan["blockers"][0]["code"], "leaf_has_no_mandatory_check");
    }

    #[test]
    fn blocked_checks_and_executable_leaves_feed_scoped_blockers() {
        let checks = [
            check("R1", Some("Missing Windows runner")),
            check("R2", None),
        ];
        let mut a = step("a", Some("group"), &[], &["R1"]);
        a["blocked_reason"] = json!("Missing setup");
        let (first, graph) = preview(
            vec![
                step("group", None, &[], &["R2"]),
                step("b", Some("group"), &["a"], &[]),
                a,
            ],
            &checks,
        )
        .unwrap();
        assert_eq!(first["assessment"], "blocked");
        for code in [
            "explicit_step_blocker",
            "mandatory_requirement_blocked",
            "leaf_has_no_mandatory_check",
            "dependency_blocked",
            "child_blocked",
            "mandatory_requirement_not_assigned_to_leaf",
        ] {
            assert!(
                first["blockers"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|item| item["code"] == code),
                "{code}"
            );
        }
        assert!(graph.nodes.iter().all(|node| node.state == "blocked"));
    }
}
