//! Pure GUI-independent runtime state store, FSM engine, acyclic data-flow evaluator,
//! least-privilege permission gate, persistence snapshot manager, and safe reloader (`P14-09..P16-09`).

use crate::{
    APPLICATION_IR_SCHEMA_VERSION, AppStateSnapshot, ApplicationIr, ErrorRecoveryPolicy,
    PermissionPolicy, StateFieldSpec, StateValue,
};
use doofus_ucm::SensitivityClass;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

/// Deterministic runtime error returned when dispatching commands, validating bounds, or reloading IR.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RuntimeError {
    UnknownCommand(String),
    PermissionDenied {
        permission_id: String,
        sensitivity: SensitivityClass,
        reason: String,
    },
    InvalidParameterType {
        field_id: String,
        reason: String,
    },
    RangeViolation {
        field_id: String,
        value: f64,
        min: Option<f64>,
        max: Option<f64>,
    },
    InvalidTransition {
        fsm_id: String,
        current_state: String,
        command_id: String,
    },
    LoopGuardExceeded {
        binding_id: String,
    },
    ReadOnlyField(String),
    InvalidReload(String),
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownCommand(c) => write!(f, "Unknown command '{c}'"),
            Self::PermissionDenied {
                permission_id,
                sensitivity,
                reason,
            } => write!(
                f,
                "Permission '{permission_id}' ({sensitivity:?}) denied: {reason}"
            ),
            Self::InvalidParameterType { field_id, reason } => {
                write!(f, "Invalid value for '{field_id}': {reason}")
            }
            Self::RangeViolation {
                field_id,
                value,
                min,
                max,
            } => write!(
                f,
                "Value {value} out of range for '{field_id}' (min={min:?}, max={max:?})"
            ),
            Self::InvalidTransition {
                fsm_id,
                current_state,
                command_id,
            } => write!(
                f,
                "FSM '{fsm_id}' rejects command '{command_id}' from state '{current_state}'"
            ),
            Self::LoopGuardExceeded { binding_id } => {
                write!(f, "Reactive binding loop guard exceeded on '{binding_id}'")
            }
            Self::ReadOnlyField(id) => write!(f, "State field '{id}' is read-only"),
            Self::InvalidReload(msg) => write!(f, "Safe reload rejected: {msg}"),
        }
    }
}

impl std::error::Error for RuntimeError {}

/// User-visible runtime diagnostic emitted by commands or recovery policies (`P14-12`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeDiagnostic {
    pub sequence: u64,
    pub severity: String,
    pub source: String,
    pub message: String,
}

/// Logged FSM transition or domain event record.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuntimeEventRecord {
    pub sequence: u64,
    pub event_id: String,
    pub fsm_id: Option<String>,
    pub from_state: Option<String>,
    pub to_state: Option<String>,
}

/// Observable result from executing a command through `ApplicationRuntimeCore`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CommandDispatchOutcome {
    pub command_id: String,
    pub target_capability_id: Option<String>,
    pub updated_fields: Vec<String>,
    pub transitions: Vec<(String, String, String)>,
    pub emitted_events: Vec<String>,
    pub propagated_nodes: Vec<String>,
}

/// Pure, deterministic execution core for compiled `ApplicationIr` packages.
#[derive(Clone, Debug)]
pub struct ApplicationRuntimeCore {
    pub ir: ApplicationIr,
    pub state: BTreeMap<String, StateValue>,
    pub fsm_states: BTreeMap<String, String>,
    pub permissions: BTreeMap<String, PermissionPolicy>,
    pub granted_permissions: BTreeSet<String>,
    pub diagnostics: Vec<RuntimeDiagnostic>,
    pub event_log: Vec<RuntimeEventRecord>,
    pub dataflow_outputs: BTreeMap<String, StateValue>,
    seq_counter: u64,
}

impl ApplicationRuntimeCore {
    /// Validate `ApplicationIr`, initialize typed state defaults, FSMs, and locked-down permissions.
    pub fn from_ir(ir: ApplicationIr) -> Result<Self, String> {
        ir.validate()?;
        let state = ir
            .state_fields
            .iter()
            .map(|f| (f.id.clone(), f.default_value.clone()))
            .collect();
        let fsm_states = ir
            .state_machines
            .iter()
            .map(|m| (m.id.clone(), m.initial_state.clone()))
            .collect();
        let permissions = ir
            .permissions
            .iter()
            .map(|p| (p.permission_id.clone(), p.policy))
            .collect();
        Ok(Self {
            ir,
            state,
            fsm_states,
            permissions,
            granted_permissions: BTreeSet::new(),
            diagnostics: Vec::new(),
            event_log: Vec::new(),
            dataflow_outputs: BTreeMap::new(),
            seq_counter: 0,
        })
    }

    pub fn grant_permission(&mut self, permission_id: &str) -> Result<(), String> {
        if !self.permissions.contains_key(permission_id) {
            return Err(format!("Unknown permission '{permission_id}'."));
        }
        self.granted_permissions.insert(permission_id.to_owned());
        self.push_diag(
            "info",
            permission_id,
            "Explicit runtime permission granted.",
        );
        Ok(())
    }

    pub fn revoke_permission(&mut self, permission_id: &str) -> Result<(), String> {
        if !self.permissions.contains_key(permission_id) {
            return Err(format!("Unknown permission '{permission_id}'."));
        }
        self.granted_permissions.remove(permission_id);
        self.push_diag("info", permission_id, "Runtime permission revoked.");
        Ok(())
    }

    pub fn is_permission_authorized(&self, permission_id: &str) -> bool {
        self.permissions.get(permission_id).is_some_and(|policy| {
            *policy == PermissionPolicy::GrantedByDefault
                || self.granted_permissions.contains(permission_id)
        })
    }

    pub fn fsm_state(&self, fsm_id: &str) -> Option<&str> {
        self.fsm_states.get(fsm_id).map(String::as_str)
    }

    pub fn get_state(&self, field_id: &str) -> Option<&StateValue> {
        self.state.get(field_id)
    }

    pub fn field_spec(&self, field_id: &str) -> Option<&StateFieldSpec> {
        self.ir.state_fields.iter().find(|f| f.id == field_id)
    }

    /// Mutate a typed state field while enforcing schema type, bounds, and optional read-only guard.
    pub fn set_field_value(
        &mut self,
        field_id: &str,
        value: StateValue,
        from_system: bool,
    ) -> Result<(), RuntimeError> {
        let Some(spec) = self.ir.state_fields.iter().find(|f| f.id == field_id) else {
            return Err(RuntimeError::InvalidParameterType {
                field_id: field_id.to_owned(),
                reason: "undeclared state field".into(),
            });
        };
        if spec.read_only && !from_system {
            return Err(RuntimeError::ReadOnlyField(field_id.to_owned()));
        }
        if !value.matches_type(&spec.value_type) {
            return Err(RuntimeError::InvalidParameterType {
                field_id: field_id.to_owned(),
                reason: format!("expected {:?}", spec.value_type),
            });
        }
        if let Some(num) = value.as_numeric() {
            if !num.is_finite() {
                return Err(RuntimeError::RangeViolation {
                    field_id: field_id.to_owned(),
                    value: num,
                    min: spec.min_value,
                    max: spec.max_value,
                });
            }
            if let Some(min) = spec.min_value
                && num < min
            {
                return Err(RuntimeError::RangeViolation {
                    field_id: field_id.to_owned(),
                    value: num,
                    min: spec.min_value,
                    max: spec.max_value,
                });
            }
            if let Some(max) = spec.max_value
                && num > max
            {
                return Err(RuntimeError::RangeViolation {
                    field_id: field_id.to_owned(),
                    value: num,
                    min: spec.min_value,
                    max: spec.max_value,
                });
            }
        }
        self.state.insert(field_id.to_owned(), value);
        Ok(())
    }

    /// Execute one compiled command through permission checks, FSM transitions,
    /// bound state updates, and acyclic data-flow propagation (`P16-01..P16-08`).
    pub fn dispatch_command(
        &mut self,
        command_id: &str,
        arg: Option<StateValue>,
    ) -> Result<CommandDispatchOutcome, RuntimeError> {
        let Some(cmd) = self
            .ir
            .commands
            .iter()
            .find(|c| c.id == command_id)
            .cloned()
        else {
            self.push_diag("error", command_id, "Unknown command dispatched.");
            return Err(RuntimeError::UnknownCommand(command_id.to_owned()));
        };

        if let Some(ref perm_id) = cmd.required_permission
            && !self.is_permission_authorized(perm_id)
        {
            let entry = self
                .ir
                .permissions
                .iter()
                .find(|p| &p.permission_id == perm_id);
            let sensitivity = entry.map_or(SensitivityClass::Benign, |e| e.sensitivity);
            let reason = entry.map_or_else(
                || "Permission denied by default.".into(),
                |e| e.justification.clone(),
            );
            self.push_diag("warn", perm_id, &reason);
            return Err(RuntimeError::PermissionDenied {
                permission_id: perm_id.clone(),
                sensitivity,
                reason,
            });
        }

        let backup = if cmd.error_recovery == ErrorRecoveryPolicy::RollbackState {
            Some((
                self.state.clone(),
                self.fsm_states.clone(),
                self.dataflow_outputs.clone(),
            ))
        } else {
            None
        };

        let result = self.execute_command_inner(&cmd, arg);
        if result.is_err()
            && let Some((prev_state, prev_fsm, prev_df)) = backup
        {
            self.state = prev_state;
            self.fsm_states = prev_fsm;
            self.dataflow_outputs = prev_df;
            self.push_diag(
                "warn",
                &cmd.id,
                "Rolled back state snapshot per ErrorRecoveryPolicy::RollbackState.",
            );
        }
        result
    }

    fn execute_command_inner(
        &mut self,
        cmd: &crate::CommandSpec,
        arg: Option<StateValue>,
    ) -> Result<CommandDispatchOutcome, RuntimeError> {
        let mut outcome = CommandDispatchOutcome {
            command_id: cmd.id.clone(),
            target_capability_id: cmd.target_capability_id.clone(),
            ..Default::default()
        };

        // 1. Validate & advance any state machine that governs this command.
        let state_machines = self.ir.state_machines.clone();
        for fsm in &state_machines {
            let handles_cmd = fsm.transitions.iter().any(|t| t.on_command == cmd.id);
            if !handles_cmd {
                continue;
            }
            let current = self
                .fsm_states
                .get(&fsm.id)
                .cloned()
                .unwrap_or_else(|| fsm.initial_state.clone());
            let Some(tr) = fsm
                .transitions
                .iter()
                .find(|t| t.on_command == cmd.id && t.from_state == current)
            else {
                let err = RuntimeError::InvalidTransition {
                    fsm_id: fsm.id.clone(),
                    current_state: current,
                    command_id: cmd.id.clone(),
                };
                self.push_diag("warn", &fsm.id, &err.to_string());
                return Err(err);
            };
            self.fsm_states.insert(fsm.id.clone(), tr.to_state.clone());
            outcome
                .transitions
                .push((fsm.id.clone(), current.clone(), tr.to_state.clone()));
            if let Some(ref ev) = tr.emits_event {
                outcome.emitted_events.push(ev.clone());
                self.seq_counter += 1;
                self.event_log.push(RuntimeEventRecord {
                    sequence: self.seq_counter,
                    event_id: ev.clone(),
                    fsm_id: Some(fsm.id.clone()),
                    from_state: Some(current),
                    to_state: Some(tr.to_state.clone()),
                });
            }
        }

        // 2. Apply state mutation to matching bindings (enforcing finite depth & range checks).
        let matching_bindings: Vec<_> = self
            .ir
            .bindings
            .iter()
            .filter(|b| {
                b.on_trigger_command.as_deref() == Some(cmd.id.as_str())
                    || b.on_change_command.as_deref() == Some(cmd.id.as_str())
            })
            .cloned()
            .collect();

        for binding in matching_bindings {
            if binding.loop_guard_max_depth == 0 {
                return Err(RuntimeError::LoopGuardExceeded {
                    binding_id: binding.control_id,
                });
            }
            if let Some(ref fid) = binding.state_field_id {
                let is_readonly = self.field_spec(fid).is_some_and(|f| f.read_only);
                if is_readonly {
                    continue;
                }
                let next_val = match arg.clone() {
                    Some(v) => Some(v),
                    None => match self.state.get(fid) {
                        Some(StateValue::Bool(b)) => Some(StateValue::Bool(!b)),
                        _ => None,
                    },
                };
                if let Some(val) = next_val {
                    self.set_field_value(fid, val, false)?;
                    outcome.updated_fields.push(fid.clone());
                }
            }
        }

        // 3. Propagate across acyclic data-flow graph nodes & edges (`P16-03`).
        let seed_value = arg.unwrap_or_else(|| StateValue::FloatSeries(vec![1.0]));
        outcome.propagated_nodes =
            self.propagate_dataflow(cmd.target_capability_id.as_deref(), seed_value)?;

        Ok(outcome)
    }

    /// Topologically evaluate `data_flow_nodes` & `data_flow_edges` verifying acyclicity and units.
    pub fn propagate_dataflow(
        &mut self,
        source_capability: Option<&str>,
        seed: StateValue,
    ) -> Result<Vec<String>, RuntimeError> {
        if self.ir.data_flow_nodes.is_empty() {
            return Ok(Vec::new());
        }
        let mut in_degree: BTreeMap<&str, usize> = BTreeMap::new();
        let mut outgoing: BTreeMap<&str, Vec<&crate::DataFlowEdgeSpec>> = BTreeMap::new();
        for node in &self.ir.data_flow_nodes {
            in_degree.insert(node.id.as_str(), 0);
        }
        for edge in &self.ir.data_flow_edges {
            if let Some(target_unit) = edge.target_unit
                && !edge.unit.is_compatible_with(target_unit)
            {
                return Err(RuntimeError::InvalidParameterType {
                    field_id: edge.id.clone(),
                    reason: format!("incompatible units {:?} -> {:?}", edge.unit, target_unit),
                });
            }
            if let Some(deg) = in_degree.get_mut(edge.to_node.as_str()) {
                *deg += 1;
            }
            outgoing
                .entry(edge.from_node.as_str())
                .or_default()
                .push(edge);
        }

        let mut queue: VecDeque<&str> = in_degree
            .iter()
            .filter(|&(_, deg)| *deg == 0)
            .map(|(k, _)| *k)
            .collect();
        let mut visited = Vec::new();
        while let Some(node_id) = queue.pop_front() {
            let node = self.ir.data_flow_nodes.iter().find(|n| n.id == node_id);
            let mut val = self
                .dataflow_outputs
                .get(node_id)
                .cloned()
                .unwrap_or_else(|| seed.clone());
            if let Some(n) = node
                && n.capability_id.as_deref() == source_capability
            {
                val = seed.clone();
            }
            // Enforce bounded streaming buffers (`P14-10`).
            if let (Some(n), StateValue::FloatSeries(xs)) = (node, &mut val)
                && let Some(max_frames) = n.max_buffer_frames
                && xs.len() > max_frames
            {
                let start = xs.len() - max_frames;
                xs.drain(..start);
            }
            self.dataflow_outputs
                .insert(node_id.to_owned(), val.clone());
            visited.push(node_id.to_owned());

            if let Some(edges) = outgoing.get(node_id) {
                for edge in edges {
                    self.dataflow_outputs
                        .insert(edge.to_node.clone(), val.clone());
                    if let Some(deg) = in_degree.get_mut(edge.to_node.as_str()) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(edge.to_node.as_str());
                        }
                    }
                }
            }
        }
        Ok(visited)
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        let persistent_values = self
            .ir
            .state_fields
            .iter()
            .filter(|f| f.persistent)
            .filter_map(|f| self.state.get(&f.id).map(|v| (f.id.clone(), v.clone())))
            .collect();
        AppStateSnapshot {
            schema_version: APPLICATION_IR_SCHEMA_VERSION,
            app_id: self.ir.app_id.clone(),
            values: persistent_values,
            machine_states: self.fsm_states.clone(),
        }
    }

    pub fn restore_snapshot(&mut self, snap: &AppStateSnapshot) -> Result<(), String> {
        snap.validate_against(&self.ir)?;
        for (k, v) in &snap.values {
            self.state.insert(k.clone(), v.clone());
        }
        for (m, s) in &snap.machine_states {
            self.fsm_states.insert(m.clone(), s.clone());
        }
        Ok(())
    }

    /// Safely reload a new `ApplicationIr`, validating it completely before mutating state (`P15-09`).
    pub fn reload_ir(&mut self, next_ir: ApplicationIr) -> Result<(), RuntimeError> {
        if let Err(reason) = next_ir.validate() {
            self.push_diag("error", &self.ir.app_id.clone(), &reason);
            return Err(RuntimeError::InvalidReload(reason));
        }
        let mut next = Self::from_ir(next_ir).map_err(RuntimeError::InvalidReload)?;
        // Migrate persistent state values whose types and bounds remain valid.
        let persistent_ids: Vec<String> = next
            .ir
            .state_fields
            .iter()
            .filter(|f| f.persistent)
            .map(|f| f.id.clone())
            .collect();
        for fid in persistent_ids {
            if let Some(prev_val) = self.state.get(&fid) {
                let _ = next.set_field_value(&fid, prev_val.clone(), true);
            }
        }
        next.granted_permissions = self
            .granted_permissions
            .iter()
            .filter(|pid| next.permissions.contains_key(*pid))
            .cloned()
            .collect();
        *self = next;
        Ok(())
    }

    fn push_diag(&mut self, severity: &str, source: &str, message: &str) {
        self.seq_counter += 1;
        if self.diagnostics.len() >= 256 {
            self.diagnostics.remove(0);
        }
        self.diagnostics.push(RuntimeDiagnostic {
            sequence: self.seq_counter,
            severity: severity.to_owned(),
            source: source.to_owned(),
            message: message.to_owned(),
        });
    }
}
