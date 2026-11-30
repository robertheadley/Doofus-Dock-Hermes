//! Authoritative `ApplicationIR` unifying layout, semantics, typed application state,
//! finite state machines, commands, events, acyclic data-flow graphs, UI bindings,
//! permission manifests, and persisted state snapshots (P14-01..P14-14).

use crate::LayoutIr;
use doofus_ucm::{
    CapabilityResolutionPlan, ProvenanceRecord, SemanticApplicationSpec, SemanticUnit,
    SensitivityClass,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const APPLICATION_IR_SCHEMA_VERSION: u32 = 1;

/// Static type tag for a compiled application state field or data-flow port.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StateValueType {
    Bool,
    Int,
    Float,
    String,
    Enum { variants: Vec<String> },
    StringList,
    FloatSeries,
}

/// Runtime value stored in `StateFieldSpec` defaults and `AppStateSnapshot`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum StateValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    StringList(Vec<String>),
    FloatSeries(Vec<f32>),
}

impl StateValue {
    pub fn matches_type(&self, ty: &StateValueType) -> bool {
        match (self, ty) {
            (Self::Bool(_), StateValueType::Bool) => true,
            (Self::Int(_), StateValueType::Int) => true,
            (Self::Float(v), StateValueType::Float) => v.is_finite(),
            (Self::String(_), StateValueType::String) => true,
            (Self::String(s), StateValueType::Enum { variants }) => variants.iter().any(|v| v == s),
            (Self::StringList(_), StateValueType::StringList) => true,
            (Self::FloatSeries(xs), StateValueType::FloatSeries) => {
                xs.iter().all(|v| v.is_finite())
            }
            _ => false,
        }
    }

    pub fn as_numeric(&self) -> Option<f64> {
        match self {
            Self::Int(i) => Some(*i as f64),
            Self::Float(f) => Some(*f),
            _ => None,
        }
    }
}

/// Typed, bounded state slot owned by the compiled application store.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateFieldSpec {
    pub id: String,
    pub value_type: StateValueType,
    #[serde(default)]
    pub unit: SemanticUnit,
    pub default_value: StateValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(default)]
    pub persistent: bool,
    #[serde(default)]
    pub read_only: bool,
}

/// Deterministic state machine edge triggered by a typed command.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateTransitionSpec {
    pub from_state: String,
    pub on_command: String,
    pub to_state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guard: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emits_event: Option<String>,
}

/// Validated finite state machine compiled for workflows like media transport.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateMachineSpec {
    pub id: String,
    pub initial_state: String,
    pub states: Vec<String>,
    pub transitions: Vec<StateTransitionSpec>,
}

/// Capability failure handling contract (`P14-12`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "policy", rename_all = "snake_case")]
pub enum ErrorRecoveryPolicy {
    #[default]
    FailVisible,
    FallbackDegraded,
    RollbackState,
    RetryBounded {
        max_attempts: u8,
    },
}

/// Typed application command mapped from UI interactions or host triggers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandSpec {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_capability_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter_type: Option<StateValueType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_permission: Option<String>,
    #[serde(default)]
    pub async_execution: bool,
    #[serde(default)]
    pub cancellable: bool,
    #[serde(default)]
    pub error_recovery: ErrorRecoveryPolicy,
}

/// Domain or capability event updating typed state fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventSpec {
    pub id: String,
    pub payload_type: StateValueType,
    #[serde(default)]
    pub mutated_state_fields: Vec<String>,
}

/// Classification of one node in the typed execution data-flow graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataFlowNodeKind {
    Source,
    Transform,
    Sink,
    Capability,
    StateStore,
}

/// Node in the acyclic application data-flow graph.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowNodeSpec {
    pub id: String,
    pub kind: DataFlowNodeKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capability_id: Option<String>,
    #[serde(default)]
    pub streaming: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_buffer_frames: Option<usize>,
}

/// Typed, unit-checked directed edge connecting two data-flow nodes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowEdgeSpec {
    pub id: String,
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
    pub value_type: StateValueType,
    #[serde(default)]
    pub unit: SemanticUnit,
    #[serde(default)]
    pub target_unit: Option<SemanticUnit>,
}

/// Declarative binding tying a UI widget inside a panel to state & commands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlBindingSpec {
    pub control_id: String,
    pub panel_id: String,
    pub component_kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_field_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_trigger_command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_change_command: Option<String>,
    #[serde(default)]
    pub two_way: bool,
    #[serde(default = "default_loop_guard")]
    pub loop_guard_max_depth: u8,
}

fn default_loop_guard() -> u8 {
    4
}

/// Least-privilege permission authorization policy (never auto-grants capture/destructive).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionPolicy {
    GrantedByDefault,
    PromptRequired,
    Denied,
}

/// Permission entry attached to commands that read host resources or sensitive hardware.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermissionManifestEntry {
    pub permission_id: String,
    pub sensitivity: SensitivityClass,
    pub policy: PermissionPolicy,
    pub justification: String,
}

/// Versioned runtime persistence snapshot for compiled application state (`P14-11`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppStateSnapshot {
    pub schema_version: u32,
    pub app_id: String,
    pub values: BTreeMap<String, StateValue>,
    pub machine_states: BTreeMap<String, String>,
}

impl AppStateSnapshot {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        serde_json::from_str(raw).map_err(|e| e.to_string())
    }

    pub fn validate_against(&self, app: &ApplicationIr) -> Result<(), String> {
        if self.schema_version != APPLICATION_IR_SCHEMA_VERSION || self.app_id != app.app_id {
            return Err("AppStateSnapshot header does not match ApplicationIr.".into());
        }
        let fields: BTreeMap<&str, &StateFieldSpec> = app
            .state_fields
            .iter()
            .map(|f| (f.id.as_str(), f))
            .collect();
        for (k, val) in &self.values {
            let field = fields
                .get(k.as_str())
                .ok_or_else(|| format!("Snapshot references unknown state field '{k}'."))?;
            if !val.matches_type(&field.value_type) {
                return Err(format!("Snapshot value for '{k}' fails type check."));
            }
            if let Some(num) = val.as_numeric() {
                if let Some(min) = field.min_value
                    && num < min
                {
                    return Err(format!("Snapshot value for '{k}' below min {min}."));
                }
                if let Some(max) = field.max_value
                    && num > max
                {
                    return Err(format!("Snapshot value for '{k}' above max {max}."));
                }
            }
        }
        let machines: BTreeMap<&str, &StateMachineSpec> = app
            .state_machines
            .iter()
            .map(|m| (m.id.as_str(), m))
            .collect();
        for (mid, st) in &self.machine_states {
            let machine = machines
                .get(mid.as_str())
                .ok_or_else(|| format!("Snapshot references unknown state machine '{mid}'."))?;
            if !machine.states.iter().any(|s| s == st) {
                return Err(format!(
                    "Snapshot state '{st}' invalid for machine '{mid}'."
                ));
            }
        }
        Ok(())
    }
}

/// Complete compiled application unifying theme, layout, semantics, state, FSMs,
/// commands, events, data-flow graph, UI bindings, permissions, and provenance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationIr {
    pub schema_version: u32,
    pub app_id: String,
    pub name: String,
    pub version: String,
    pub theme_id: String,
    pub layout_ir: LayoutIr,
    pub semantic_spec: SemanticApplicationSpec,
    pub capability_plan: CapabilityResolutionPlan,
    #[serde(default)]
    pub state_fields: Vec<StateFieldSpec>,
    #[serde(default)]
    pub state_machines: Vec<StateMachineSpec>,
    #[serde(default)]
    pub commands: Vec<CommandSpec>,
    #[serde(default)]
    pub events: Vec<EventSpec>,
    #[serde(default)]
    pub data_flow_nodes: Vec<DataFlowNodeSpec>,
    #[serde(default)]
    pub data_flow_edges: Vec<DataFlowEdgeSpec>,
    #[serde(default)]
    pub bindings: Vec<ControlBindingSpec>,
    #[serde(default)]
    pub permissions: Vec<PermissionManifestEntry>,
    #[serde(default)]
    pub provenance: Vec<ProvenanceRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screenshot_ir: Option<crate::ScreenshotCompilerIr>,
}

impl ApplicationIr {
    /// Enforce all static invariants: layout/semantic validity, state ranges, FSM reachability,
    /// data-flow acyclicity, unit compatibility, control bindings, and least-privilege permissions.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != APPLICATION_IR_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported ApplicationIr schema_version {}; expected {APPLICATION_IR_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.app_id.trim().is_empty()
            || self.name.trim().is_empty()
            || self.theme_id.trim().is_empty()
        {
            return Err("ApplicationIr requires non-empty app_id, name, and theme_id.".into());
        }
        self.layout_ir.validate()?;
        self.semantic_spec.validate()?;

        let mut field_ids = BTreeSet::new();
        for f in &self.state_fields {
            if f.id.trim().is_empty() || !field_ids.insert(f.id.as_str()) {
                return Err(format!("Invalid or duplicate state field '{}'.", f.id));
            }
            if !f.default_value.matches_type(&f.value_type) {
                return Err(format!(
                    "State field '{}' default does not match {:?}.",
                    f.id, f.value_type
                ));
            }
            if let (Some(min), Some(max)) = (f.min_value, f.max_value)
                && (!min.is_finite() || !max.is_finite() || min > max)
            {
                return Err(format!("State field '{}' has invalid [min, max].", f.id));
            }
            if let Some(num) = f.default_value.as_numeric() {
                if let Some(min) = f.min_value
                    && num < min
                {
                    return Err(format!("State field '{}' default {num} < min {min}.", f.id));
                }
                if let Some(max) = f.max_value
                    && num > max
                {
                    return Err(format!("State field '{}' default {num} > max {max}.", f.id));
                }
            }
        }

        let mut perm_ids = BTreeSet::new();
        for p in &self.permissions {
            if p.permission_id.trim().is_empty() || !perm_ids.insert(p.permission_id.as_str()) {
                return Err(format!(
                    "Invalid or duplicate permission '{}'.",
                    p.permission_id
                ));
            }
            if matches!(
                p.sensitivity,
                SensitivityClass::HardwareCapture | SensitivityClass::Destructive
            ) && p.policy == PermissionPolicy::GrantedByDefault
            {
                return Err(format!(
                    "Permission '{}' ({:?}) cannot be GrantedByDefault under least-privilege policy.",
                    p.permission_id, p.sensitivity
                ));
            }
        }

        let mut cmd_ids = BTreeSet::new();
        for cmd in &self.commands {
            if cmd.id.trim().is_empty() || !cmd_ids.insert(cmd.id.as_str()) {
                return Err(format!("Invalid or duplicate command '{}'.", cmd.id));
            }
            if let Some(perm) = &cmd.required_permission
                && !perm_ids.contains(perm.as_str())
            {
                return Err(format!(
                    "Command '{}' references undeclared permission '{perm}'.",
                    cmd.id
                ));
            }
        }

        let mut event_ids = BTreeSet::new();
        for ev in &self.events {
            if ev.id.trim().is_empty() || !event_ids.insert(ev.id.as_str()) {
                return Err(format!("Invalid or duplicate event '{}'.", ev.id));
            }
            for fid in &ev.mutated_state_fields {
                if !field_ids.contains(fid.as_str()) {
                    return Err(format!(
                        "Event '{}' mutates unknown state field '{fid}'.",
                        ev.id
                    ));
                }
            }
        }

        for fsm in &self.state_machines {
            validate_state_machine(fsm, &cmd_ids, &event_ids)?;
        }

        validate_data_flow_graph(&self.data_flow_nodes, &self.data_flow_edges)?;

        for b in &self.bindings {
            if b.control_id.trim().is_empty() || b.loop_guard_max_depth == 0 {
                return Err(format!("Invalid control binding '{}'.", b.control_id));
            }
            if let Some(fid) = &b.state_field_id
                && !field_ids.contains(fid.as_str())
            {
                return Err(format!(
                    "Control binding '{}' references unknown state field '{fid}'.",
                    b.control_id
                ));
            }
            if let Some(cid) = &b.on_trigger_command
                && !cmd_ids.contains(cid.as_str())
            {
                return Err(format!(
                    "Control binding '{}' references unknown trigger command '{cid}'.",
                    b.control_id
                ));
            }
            if let Some(cid) = &b.on_change_command
                && !cmd_ids.contains(cid.as_str())
            {
                return Err(format!(
                    "Control binding '{}' references unknown change command '{cid}'.",
                    b.control_id
                ));
            }
        }

        for prov in &self.provenance {
            prov.validate()?;
        }
        if let Some(ref sir) = self.screenshot_ir {
            sir.validate()?;
        }
        Ok(())
    }

    /// Create an initial `AppStateSnapshot` from declared field defaults and FSM initial states.
    pub fn initial_state_snapshot(&self) -> AppStateSnapshot {
        AppStateSnapshot {
            schema_version: APPLICATION_IR_SCHEMA_VERSION,
            app_id: self.app_id.clone(),
            values: self
                .state_fields
                .iter()
                .map(|f| (f.id.clone(), f.default_value.clone()))
                .collect(),
            machine_states: self
                .state_machines
                .iter()
                .map(|m| (m.id.clone(), m.initial_state.clone()))
                .collect(),
        }
    }
}

fn validate_state_machine(
    fsm: &StateMachineSpec,
    cmd_ids: &BTreeSet<&str>,
    event_ids: &BTreeSet<&str>,
) -> Result<(), String> {
    if fsm.id.trim().is_empty() || fsm.states.is_empty() {
        return Err(format!("State machine '{}' requires states.", fsm.id));
    }
    let state_set: BTreeSet<&str> = fsm.states.iter().map(String::as_str).collect();
    if !state_set.contains(fsm.initial_state.as_str()) {
        return Err(format!(
            "State machine '{}' initial_state '{}' not in states.",
            fsm.id, fsm.initial_state
        ));
    }
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for tr in &fsm.transitions {
        if !state_set.contains(tr.from_state.as_str()) || !state_set.contains(tr.to_state.as_str())
        {
            return Err(format!(
                "State machine '{}' transition ({} -> {}) references unknown state.",
                fsm.id, tr.from_state, tr.to_state
            ));
        }
        if !cmd_ids.contains(tr.on_command.as_str()) {
            return Err(format!(
                "State machine '{}' transition uses unknown command '{}'.",
                fsm.id, tr.on_command
            ));
        }
        if let Some(ev) = &tr.emits_event
            && !event_ids.contains(ev.as_str())
        {
            return Err(format!(
                "State machine '{}' emits unknown event '{ev}'.",
                fsm.id
            ));
        }
        adj.entry(tr.from_state.as_str())
            .or_default()
            .push(tr.to_state.as_str());
    }
    // BFS reachability check from initial_state.
    let mut visited: BTreeSet<&str> = BTreeSet::from([fsm.initial_state.as_str()]);
    let mut queue = VecDeque::from([fsm.initial_state.as_str()]);
    while let Some(cur) = queue.pop_front() {
        if let Some(nexts) = adj.get(cur) {
            for &nxt in nexts {
                if visited.insert(nxt) {
                    queue.push_back(nxt);
                }
            }
        }
    }
    if visited.len() != state_set.len() {
        let unreachable: Vec<&str> = state_set.difference(&visited).copied().collect();
        return Err(format!(
            "State machine '{}' has unreachable states: {unreachable:?}.",
            fsm.id
        ));
    }
    Ok(())
}

fn validate_data_flow_graph(
    nodes: &[DataFlowNodeSpec],
    edges: &[DataFlowEdgeSpec],
) -> Result<(), String> {
    let mut node_ids = BTreeSet::new();
    let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();
    let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for n in nodes {
        if n.id.trim().is_empty() || !node_ids.insert(n.id.as_str()) {
            return Err(format!("Invalid or duplicate data-flow node '{}'.", n.id));
        }
        in_degree.insert(n.id.as_str(), 0);
    }
    for e in edges {
        if !node_ids.contains(e.from_node.as_str()) || !node_ids.contains(e.to_node.as_str()) {
            return Err(format!(
                "Data-flow edge '{}' connects unknown node ({} -> {}).",
                e.id, e.from_node, e.to_node
            ));
        }
        if let Some(target_unit) = e.target_unit
            && !e.unit.is_compatible_with(target_unit)
        {
            return Err(format!(
                "Data-flow edge '{}' unit mismatch: {:?} -> {:?}.",
                e.id, e.unit, target_unit
            ));
        }
        *in_degree.entry(e.to_node.as_str()).or_insert(0) += 1;
        adj.entry(e.from_node.as_str())
            .or_default()
            .push(e.to_node.as_str());
    }
    let mut queue: VecDeque<&str> = in_degree
        .iter()
        .filter(|&(_, d)| *d == 0)
        .map(|(k, _)| *k)
        .collect();
    let mut visited = 0usize;
    while let Some(u) = queue.pop_front() {
        visited += 1;
        if let Some(nexts) = adj.get(u) {
            for &v in nexts {
                if let Some(d) = in_degree.get_mut(v) {
                    *d = d.saturating_sub(1);
                    if *d == 0 {
                        queue.push_back(v);
                    }
                }
            }
        }
    }
    if visited != nodes.len() {
        return Err("Cyclic data-flow edge detected in ApplicationIr.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LayoutNodeSpec, LayoutSlotKind, ResponsivePolicy};
    use doofus_ucm::{ApplicationDomain, EvidenceLedger};

    fn minimal_app() -> ApplicationIr {
        ApplicationIr {
            schema_version: APPLICATION_IR_SCHEMA_VERSION,
            app_id: "test-app".into(),
            name: "Test App".into(),
            version: "1.0.0".into(),
            theme_id: "doofusdock-copper-deck".into(),
            layout_ir: LayoutIr {
                schema_version: 1,
                layout_id: "test-layout".into(),
                workspace_title: "Test".into(),
                reference_dimensions: [640, 480],
                source_sha256: String::new(),
                evidence: vec![],
                root: LayoutNodeSpec {
                    id: "main".into(),
                    kind: LayoutSlotKind::Panel,
                    orientation: None,
                    weights: vec![],
                    title: Some("Main".into()),
                    panel_id: Some("main".into()),
                    semantic_region_id: None,
                    responsive: ResponsivePolicy::default(),
                    children: vec![],
                },
            },
            semantic_spec: SemanticApplicationSpec {
                schema_version: 1,
                app_id: "test-app".into(),
                inferred_domain: ApplicationDomain::Audio,
                secondary_domains: vec![],
                domain_confidence: 0.9,
                purpose: "Test audio player".into(),
                regions: vec![],
                components: vec![],
                actions: vec![],
                workflows: vec![],
                ambiguities: vec![],
                evidence_ledger: EvidenceLedger::default(),
            },
            capability_plan: CapabilityResolutionPlan {
                app_id: "test-app".into(),
                target_toolkit: "egui".into(),
                resolutions: vec![],
                ordered_steps: vec![],
                unresolved_gaps: vec![],
                restricted_requirements: vec![],
            },
            state_fields: vec![StateFieldSpec {
                id: "gain_db".into(),
                value_type: StateValueType::Float,
                unit: SemanticUnit::Decibel,
                default_value: StateValue::Float(0.0),
                min_value: Some(-24.0),
                max_value: Some(12.0),
                persistent: true,
                read_only: false,
            }],
            state_machines: vec![StateMachineSpec {
                id: "transport".into(),
                initial_state: "stopped".into(),
                states: vec!["stopped".into(), "playing".into()],
                transitions: vec![StateTransitionSpec {
                    from_state: "stopped".into(),
                    on_command: "cmd.play".into(),
                    to_state: "playing".into(),
                    guard: None,
                    emits_event: None,
                }],
            }],
            commands: vec![CommandSpec {
                id: "cmd.play".into(),
                target_capability_id: Some("audio.playback.engine".into()),
                parameter_type: None,
                required_permission: None,
                async_execution: false,
                cancellable: false,
                error_recovery: ErrorRecoveryPolicy::FailVisible,
            }],
            events: vec![],
            data_flow_nodes: vec![
                DataFlowNodeSpec {
                    id: "src".into(),
                    kind: DataFlowNodeKind::Source,
                    capability_id: None,
                    streaming: true,
                    max_buffer_frames: Some(1024),
                },
                DataFlowNodeSpec {
                    id: "sink".into(),
                    kind: DataFlowNodeKind::Sink,
                    capability_id: None,
                    streaming: true,
                    max_buffer_frames: Some(1024),
                },
            ],
            data_flow_edges: vec![DataFlowEdgeSpec {
                id: "e1".into(),
                from_node: "src".into(),
                from_port: "pcm".into(),
                to_node: "sink".into(),
                to_port: "spectrum".into(),
                value_type: StateValueType::FloatSeries,
                unit: SemanticUnit::Decibel,
                target_unit: Some(SemanticUnit::Decibel),
            }],
            bindings: vec![ControlBindingSpec {
                control_id: "play_btn".into(),
                panel_id: "main".into(),
                component_kind: "button".into(),
                label: "Play".into(),
                state_field_id: None,
                on_trigger_command: Some("cmd.play".into()),
                on_change_command: None,
                two_way: false,
                loop_guard_max_depth: 4,
            }],
            permissions: vec![],
            provenance: vec![],
            screenshot_ir: None,
        }
    }

    #[test]
    fn application_ir_rejects_cycles_bad_units_bounds_and_permits_roundtrip() {
        let valid = minimal_app();
        valid.validate().expect("valid application IR");
        let snap = valid.initial_state_snapshot();
        let json = snap.to_json().unwrap();
        let decoded = AppStateSnapshot::from_json(&json).unwrap();
        decoded.validate_against(&valid).unwrap();

        let mut cyclic = valid.clone();
        cyclic.data_flow_edges.push(DataFlowEdgeSpec {
            id: "back".into(),
            from_node: "sink".into(),
            from_port: "out".into(),
            to_node: "src".into(),
            to_port: "in".into(),
            value_type: StateValueType::FloatSeries,
            unit: SemanticUnit::Decibel,
            target_unit: None,
        });
        assert!(cyclic.validate().unwrap_err().contains("Cyclic"));

        let mut bad_unit = valid.clone();
        bad_unit.data_flow_edges[0].target_unit = Some(SemanticUnit::Seconds);
        assert!(bad_unit.validate().unwrap_err().contains("unit mismatch"));

        let mut bad_perm = valid;
        bad_perm.permissions.push(PermissionManifestEntry {
            permission_id: "mic".into(),
            sensitivity: SensitivityClass::HardwareCapture,
            policy: PermissionPolicy::GrantedByDefault,
            justification: "Bad".into(),
        });
        assert!(
            bad_perm
                .validate()
                .unwrap_err()
                .contains("GrantedByDefault")
        );
    }
}
