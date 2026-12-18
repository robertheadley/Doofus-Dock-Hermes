use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};

const PRUNING_BASIS: &str = "canonical implementation completion or recorded not-required disposition; final audit remains separate";

fn rejected(reason: &str) -> Value {
    json!({"ok": false, "reason": reason, "order": [], "ready": []})
}

fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        _ => value.to_string(),
    }
}

fn find_cycle(successors: &[Vec<usize>], names: &[String]) -> Vec<String> {
    // Match the stable, insertion-ordered traversal of Python's TopologicalSorter.
    let mut seen = vec![false; names.len()];
    let mut active = vec![None; names.len()];
    for start in 0..names.len() {
        if seen[start] {
            continue;
        }
        let mut stack = vec![(start, 0)];
        seen[start] = true;
        active[start] = Some(0);
        while let Some((node, next)) = stack.last_mut() {
            if *next == successors[*node].len() {
                active[*node] = None;
                stack.pop();
                continue;
            }
            let child = successors[*node][*next];
            *next += 1;
            if let Some(index) = active[child] {
                return stack[index..]
                    .iter()
                    .map(|(i, _)| names[*i].clone())
                    .chain(std::iter::once(names[child].clone()))
                    .collect();
            }
            if !seen[child] {
                seen[child] = true;
                active[child] = Some(stack.len());
                stack.push((child, 0));
            }
        }
    }
    Vec::new()
}

/// Derive the stable execution order from the authoritative plan. This never
/// changes the plan or promotes implementation completion to final verification.
pub fn dependency_schedule(plan: &Value, completed: &Value) -> Value {
    let Some(steps) = plan.get("steps").and_then(Value::as_array) else {
        if plan
            .get("steps")
            .is_some_and(|v| !v.is_null() && v != &json!([]))
        {
            return rejected("plan step ids are missing or duplicated");
        }
        return schedule_empty(plan, completed);
    };
    if steps.len() > 4096 {
        return rejected("plan dependency graph exceeds4096 steps");
    }
    let mut ids = Vec::with_capacity(steps.len());
    let mut known = HashSet::new();
    let mut deps = Vec::with_capacity(steps.len());
    for step in steps {
        if !step
            .get("id")
            .and_then(Value::as_str)
            .is_some_and(|id| !id.is_empty())
            || step.get("depends_on").is_some_and(|value| {
                !value.is_array()
                    || value
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|dep| !dep.as_str().is_some_and(|s| !s.is_empty()))
            })
        {
            return rejected("plan step ids or dependencies are malformed");
        }
        let id = step.get("id").map(text).unwrap_or_default();
        if !step.is_object() || id.is_empty() || !known.insert(id.clone()) {
            return rejected("plan step ids are missing or duplicated");
        }
        ids.push(id);
        let mut unique = HashSet::new();
        let mut list = Vec::new();
        if let Some(values) = step.get("depends_on").and_then(Value::as_array) {
            for value in values {
                let dep = text(value);
                if unique.insert(dep.clone()) {
                    list.push(dep);
                }
            }
        }
        deps.push(list);
    }
    let done: HashSet<String> = completed
        .as_array()
        .into_iter()
        .flatten()
        .map(text)
        .collect();
    if !completed.is_array()
        || completed
            .as_array()
            .unwrap()
            .iter()
            .any(|id| !id.is_string())
    {
        return rejected("plan completion ids are malformed");
    }
    let mut unknown: Vec<String> = deps
        .iter()
        .flatten()
        .filter(|d| !known.contains(*d))
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    unknown.sort();
    if !unknown.is_empty() || done.iter().any(|d| !known.contains(d)) {
        return json!({"ok": false, "reason": "unknown plan dependency or completion id",
            "unknown": unknown, "order": [], "ready": []});
    }
    // TopologicalSorter inserts predecessors as they are encountered, even
    // when their own declarations occur later in the plan.
    let mut names = Vec::new();
    let mut indices = HashMap::new();
    for (id, predecessors) in ids.iter().zip(&deps) {
        for name in std::iter::once(id).chain(predecessors.iter()) {
            if !indices.contains_key(name) {
                indices.insert(name.clone(), names.len());
                names.push(name.clone());
            }
        }
    }
    let mut successors = vec![Vec::new(); names.len()];
    let mut degree = vec![0usize; names.len()];
    for (id, predecessors) in ids.iter().zip(&deps) {
        let index = indices[id];
        degree[index] = predecessors.len();
        for predecessor in predecessors {
            successors[indices[predecessor]].push(index);
        }
    }
    let mut ready: VecDeque<usize> = degree
        .iter()
        .enumerate()
        .filter_map(|(i, n)| (*n == 0).then_some(i))
        .collect();
    let mut order = Vec::with_capacity(names.len());
    // Python releases a whole batch at a time.
    while !ready.is_empty() {
        let batch: Vec<_> = ready.drain(..).collect();
        for index in &batch {
            order.push(names[*index].clone());
        }
        for index in batch {
            for child in &successors[index] {
                degree[*child] -= 1;
                if degree[*child] == 0 {
                    ready.push_back(*child);
                }
            }
        }
    }
    if order.len() != names.len() {
        let cycle = find_cycle(&successors, &names);
        return json!({"ok": false, "reason": "plan dependency cycle",
            "cycle": cycle, "order": [], "ready": []});
    }
    let mut pending = Vec::new();
    let mut ready_ids = Vec::new();
    let mut blocked = serde_json::Map::new();
    let mut pruned = Vec::new();
    let by_id: HashMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    for id in &order {
        if done.contains(id) {
            pruned.push(id.clone());
            continue;
        }
        pending.push(id.clone());
        let missing: Vec<_> = deps[by_id[id.as_str()]]
            .iter()
            .filter(|d| !done.contains(*d))
            .cloned()
            .collect();
        if missing.is_empty() {
            ready_ids.push(id.clone());
        } else {
            blocked.insert(id.clone(), json!(missing));
        }
    }
    json!({"ok": true, "all_order": order, "order": pending, "ready": ready_ids,
        "blocked": blocked, "pruned": pruned, "pruning_basis": PRUNING_BASIS,
        "plan_id": plan.get("plan_id").map(text).unwrap_or_default(),
        "revision": plan.get("revision").unwrap_or(&Value::Null)})
}

fn schedule_empty(plan: &Value, completed: &Value) -> Value {
    dependency_schedule(
        &json!({"steps": [], "plan_id": plan.get("plan_id"),
        "revision": plan.get("revision")}),
        completed,
    )
}

pub fn fallback_plan(requirements: &Value) -> Value {
    let rows = requirements.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut steps = Vec::new();
    let mut ids = Vec::new();
    for (index, row) in rows.iter().take(12).enumerate() {
        let id = row.get("req_id").map(text).unwrap_or_default();
        let intent = row
            .get("text")
            .map(text)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| id.clone());
        let acceptance = row
            .get("acceptance")
            .filter(|v| v.is_array())
            .cloned()
            .unwrap_or_else(|| json!([]));
        let depends = if index > 0 {
            vec![format!("S{index}")]
        } else {
            vec![]
        };
        steps.push(json!({"id": format!("S{}", index + 1), "intent": intent,
            "requirements": [id], "expected_changes": [], "validation": [],
            "acceptance": acceptance, "depends_on": depends, "paths": []}));
        ids.push(id);
    }
    json!({"goal": "Satisfy the resolved requirements", "requirements": ids, "steps": steps,
        "risks": [], "assumptions": ["deterministic fallback plan (no planner model available)"],
        "completion_conditions": ["every requirement has verification evidence"],
        "scope": {"paths_include": [], "paths_exclude": [], "tools": []}, "permissions": [],
        "recovery": [{"condition":"validation_failure","action":"replan"},
            {"condition":"step_failed","action":"correct_and_revalidate"},
            {"condition":"requirements_changed","action":"replan"}], "source": "fallback"})
}

/// Fill only the structural fields supplied by the existing planner contract.
pub fn complete_structure(steps: &Value) -> Value {
    let mut steps = steps.as_array().cloned().unwrap_or_default();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for (index, step) in steps.iter_mut().enumerate() {
        if !step.is_object() {
            continue;
        }
        let base = step
            .get("id")
            .map(text)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("S{}", index + 1));
        let count = seen.entry(base.clone()).or_default();
        *count += 1;
        if *count > 1 {
            step["id"] = json!(format!("{base}-{count}"));
        }
    }
    for index in 0..steps.len() {
        if !steps[index].is_object() {
            continue;
        }
        let previous = if index > 0 {
            steps[index - 1].get("id").map(text).unwrap_or_default()
        } else {
            String::new()
        };
        let step = &mut steps[index];
        let omitted = step
            .as_object_mut()
            .unwrap()
            .remove("_dependencies_omitted")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let mut deps = step
            .get("depends_on")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if deps.is_empty() && index > 0 && omitted {
            deps.push(json!(previous));
        }
        step["depends_on"] = json!(deps);
        if step
            .get("acceptance")
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty)
        {
            step["acceptance"] = step.get("validation").cloned().unwrap_or_else(|| json!([]));
        }
    }
    json!(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_dependencies_and_prunes_only_recorded_completions() {
        let plan = json!({"plan_id":"p", "revision":2, "steps":[
            {"id":"C", "depends_on":["A", "B"]},
            {"id":"A", "depends_on":[]}, {"id":"B", "depends_on":["A"]}
        ]});
        let first = dependency_schedule(&plan, &json!([]));
        assert_eq!(first["all_order"], json!(["A", "B", "C"]));
        assert_eq!(first["ready"], json!(["A"]));
        let next = dependency_schedule(&plan, &json!(["A"]));
        assert_eq!(next["pruned"], json!(["A"]));
        assert_eq!(next["ready"], json!(["B"]));
        assert_eq!(next["blocked"]["C"], json!(["B"]));
    }

    #[test]
    fn rejects_cycles_unknown_and_malformed_inputs() {
        let cycle = json!({"steps":[{"id":"A","depends_on":["B"]},{"id":"B","depends_on":["A"]}]});
        assert_eq!(
            dependency_schedule(&cycle, &json!([]))["cycle"],
            json!(["A", "B", "A"])
        );
        for plan in [
            json!({"steps":[{"id":"A","depends_on":["X"]}]}),
            json!({"steps":[{"id":"A"},{"id":"A"}]}),
            json!({"steps":[{"id":"A","depends_on":"B"}]}),
            json!({"steps":[null]}),
        ] {
            assert_eq!(dependency_schedule(&plan, &json!([]))["ok"], false);
        }
        assert_eq!(
            dependency_schedule(&json!({"steps":[]}), &json!(["X"]))["ok"],
            false
        );
        assert_eq!(
            dependency_schedule(&json!({"steps":[]}), &Value::Null)["ok"],
            false
        );
    }

    #[test]
    fn fallback_and_structure_preserve_explicit_dependencies() {
        let fallback = fallback_plan(
            &json!([{"req_id":"R1","text":"First","acceptance":["test"]},
            {"req_id":"R2","text":"Second"}]),
        );
        assert_eq!(fallback["steps"][1]["depends_on"], json!(["S1"]));
        assert_eq!(
            dependency_schedule(&fallback, &json!([]))["ready"],
            json!(["S1"])
        );
        let steps = complete_structure(&json!([{"id":"A"},
            {"id":"B", "depends_on":[], "_dependencies_omitted":false, "validation":["test"]}]));
        assert_eq!(steps[1]["depends_on"], json!([]));
        assert_eq!(steps[1]["acceptance"], json!(["test"]));
    }
}
