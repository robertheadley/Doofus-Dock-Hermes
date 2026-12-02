//! Pure GUI-independent runtime state store, FSM engine, acyclic data-flow evaluator,
//! least-privilege permission gate, persistence snapshot manager, and safe reloader (`P14-09..P16-09`).

use crate::{
    APPLICATION_IR_SCHEMA_VERSION, AppStateSnapshot, ApplicationIr, DataFlowNumericAdapterSpec,
    ErrorRecoveryPolicy, NumericAutomationLane, NumericControlAuthorizationSpec,
    NumericControlMappingSpec, PermissionPolicy, StateFieldSpec, StateValue, StateValueType,
    StreamClock,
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

    /// Apply a typed-clock automation batch atomically to app state.
    ///
    /// Only state-only numeric bindings are accepted; command-bound lanes remain on command
    /// dispatch. This clones and validates the candidate state, so it is not a real-time callback
    /// API. Hosts own scheduling and any permission policy beyond the `from_system` read-only gate.
    pub fn apply_numeric_automation(
        &mut self,
        mappings: &[NumericControlMappingSpec],
        lanes: &[NumericAutomationLane],
        clock: StreamClock,
        from_system: bool,
    ) -> Result<Vec<String>, RuntimeError> {
        let updates = crate::evaluate_automation_state_updates(&self.ir, mappings, lanes, clock)
            .map_err(|reason| RuntimeError::InvalidParameterType {
                field_id: "automation".into(),
                reason,
            })?;
        let mut candidate = self.clone();
        let mut changed_fields = Vec::new();
        for update in updates {
            if candidate.state.get(&update.field_id) != Some(&update.value) {
                changed_fields.push(update.field_id.clone());
            }
            candidate.set_field_value(&update.field_id, update.value, from_system)?;
        }
        self.state = candidate.state;
        Ok(changed_fields)
    }

    /// Apply automation only when every targeted control has a declared, currently granted
    /// permission binding. This is an opt-in policy layer; the legacy API remains unchanged.
    pub fn apply_authorized_numeric_automation(
        &mut self,
        mappings: &[NumericControlMappingSpec],
        authorizations: &[NumericControlAuthorizationSpec],
        lanes: &[NumericAutomationLane],
        clock: StreamClock,
        from_system: bool,
    ) -> Result<Vec<String>, RuntimeError> {
        self.authorize_numeric_automation_lanes(authorizations, lanes)?;
        self.apply_numeric_automation(mappings, lanes, clock, from_system)
    }

    /// Apply automation with bounded oscillator overlays after checking live property grants.
    /// The overlays alter normalized lane values before the existing unit-aware mapping.
    pub fn apply_authorized_numeric_modulation(
        &mut self,
        mappings: &[NumericControlMappingSpec],
        authorizations: &[NumericControlAuthorizationSpec],
        lanes: &[NumericAutomationLane],
        overlays: &[crate::NumericModulationOverlay],
        clock: StreamClock,
        from_system: bool,
    ) -> Result<Vec<String>, RuntimeError> {
        self.authorize_numeric_automation_lanes(authorizations, lanes)?;
        let updates = crate::evaluate_automation_with_modulation_state_updates(
            &self.ir, mappings, lanes, overlays, clock,
        )
        .map_err(|reason| RuntimeError::InvalidParameterType {
            field_id: "automation.modulation".into(),
            reason,
        })?;
        let mut candidate = self.clone();
        let mut changed_fields = Vec::new();
        for update in updates {
            if candidate.state.get(&update.field_id) != Some(&update.value) {
                changed_fields.push(update.field_id.clone());
            }
            candidate.set_field_value(&update.field_id, update.value, from_system)?;
        }
        self.state = candidate.state;
        Ok(changed_fields)
    }

    fn authorize_numeric_automation_lanes(
        &self,
        authorizations: &[NumericControlAuthorizationSpec],
        lanes: &[NumericAutomationLane],
    ) -> Result<(), RuntimeError> {
        self.ir
            .validate_numeric_control_authorizations(authorizations)
            .map_err(|reason| RuntimeError::InvalidParameterType {
                field_id: "automation.authorization".into(),
                reason,
            })?;
        for lane in lanes {
            let Some(authorization) = authorizations
                .iter()
                .find(|entry| entry.control_id == lane.control_id)
            else {
                return Err(RuntimeError::InvalidParameterType {
                    field_id: lane.control_id.clone(),
                    reason:
                        "no numeric control authorization is declared for this automation lane."
                            .into(),
                });
            };
            if !self.is_permission_authorized(&authorization.required_permission) {
                let sensitivity = self
                    .ir
                    .permissions
                    .iter()
                    .find(|permission| {
                        permission.permission_id == authorization.required_permission
                    })
                    .map(|permission| permission.sensitivity)
                    .expect("authorization validation requires a declared permission");
                return Err(RuntimeError::PermissionDenied {
                    permission_id: authorization.required_permission.clone(),
                    sensitivity,
                    reason: format!(
                        "Automation for control '{}' requires this permission.",
                        lane.control_id
                    ),
                });
            }
        }
        Ok(())
    }

    /// Convert and apply a normalized UI value through an existing control binding. If the
    /// binding declares an on-change command, dispatch it through normal permission/FSM/dataflow
    /// checks; otherwise update the bound state field directly.
    pub fn apply_normalized_control_value(
        &mut self,
        entry: &NumericControlMappingSpec,
        normalized: f64,
        from_system: bool,
    ) -> Result<Option<CommandDispatchOutcome>, RuntimeError> {
        self.ir
            .validate_numeric_control_mappings(std::slice::from_ref(entry))
            .map_err(|reason| RuntimeError::InvalidParameterType {
                field_id: entry.control_id.clone(),
                reason,
            })?;
        let binding = self
            .ir
            .bindings
            .iter()
            .find(|binding| binding.control_id == entry.control_id)
            .expect("mapping validation requires the binding to exist")
            .clone();
        let field_id = binding
            .state_field_id
            .as_deref()
            .expect("mapping validation requires a state field")
            .to_owned();
        let field = self
            .field_spec(&field_id)
            .expect("mapping validation requires the state field to exist");
        let numeric = entry
            .mapping
            .normalized_to_value(normalized)
            .map_err(|reason| RuntimeError::InvalidParameterType {
                field_id: field_id.clone(),
                reason,
            })?;
        let value = match field.value_type {
            StateValueType::Float => StateValue::Float(numeric),
            StateValueType::Int if numeric >= i64::MIN as f64 && numeric <= i64::MAX as f64 => {
                StateValue::Int(numeric.round() as i64)
            }
            StateValueType::Int => {
                return Err(RuntimeError::InvalidParameterType {
                    field_id,
                    reason: "mapped value exceeds the integer state range".into(),
                });
            }
            _ => unreachable!("mapping validation requires numeric state"),
        };
        if let Some(command_id) = binding.on_change_command.as_deref() {
            self.dispatch_command(command_id, Some(value)).map(Some)
        } else {
            self.set_field_value(&field_id, value, from_system)?;
            Ok(None)
        }
    }

    /// Apply a normalized delta to the current numeric state, optionally using fine adjustment,
    /// then route the resulting value through `apply_normalized_control_value`.
    pub fn adjust_normalized_control_value(
        &mut self,
        entry: &NumericControlMappingSpec,
        delta: f64,
        fine_adjustment_scale: Option<f64>,
        from_system: bool,
    ) -> Result<Option<CommandDispatchOutcome>, RuntimeError> {
        self.ir
            .validate_numeric_control_mappings(std::slice::from_ref(entry))
            .map_err(|reason| RuntimeError::InvalidParameterType {
                field_id: entry.control_id.clone(),
                reason,
            })?;
        let binding = self
            .ir
            .bindings
            .iter()
            .find(|binding| binding.control_id == entry.control_id)
            .expect("mapping validation requires the binding to exist");
        let field_id = binding
            .state_field_id
            .as_deref()
            .expect("mapping validation requires a state field");
        let value = self
            .state
            .get(field_id)
            .ok_or_else(|| RuntimeError::InvalidParameterType {
                field_id: field_id.to_owned(),
                reason: "bound state value is missing".into(),
            })?;
        let current = value
            .as_numeric()
            .ok_or_else(|| RuntimeError::InvalidParameterType {
                field_id: field_id.to_owned(),
                reason: "bound state value is not numeric".into(),
            })?;
        let normalized = entry
            .mapping
            .value_to_normalized(current)
            .and_then(|current| {
                entry
                    .mapping
                    .adjust_normalized(current, delta, fine_adjustment_scale)
            })
            .map_err(|reason| RuntimeError::InvalidParameterType {
                field_id: field_id.to_owned(),
                reason,
            })?;
        self.apply_normalized_control_value(entry, normalized, from_system)
    }

    /// Dispatch a command only when the caller is running in its validated assigned domain.
    /// The host remains responsible for scheduling work onto that domain; the existing
    /// `dispatch_command` API is retained for hosts that do not opt into sidecar policies.
    pub fn dispatch_command_in_domain(
        &mut self,
        command_id: &str,
        arg: Option<StateValue>,
        policies: &[crate::CommandExecutionPolicySpec],
        active_domain: crate::CommandExecutionDomain,
    ) -> Result<CommandDispatchOutcome, RuntimeError> {
        self.ir
            .validate_command_execution_policies(policies)
            .map_err(|reason| RuntimeError::InvalidParameterType {
                field_id: command_id.to_owned(),
                reason,
            })?;
        let policy = policies
            .iter()
            .find(|policy| policy.command_id == command_id)
            .ok_or_else(|| RuntimeError::InvalidParameterType {
                field_id: command_id.to_owned(),
                reason: "command has no explicit execution-domain policy".into(),
            })?;
        if policy.domain != active_domain {
            return Err(RuntimeError::InvalidParameterType {
                field_id: command_id.to_owned(),
                reason: format!(
                    "command is assigned to {:?}, but caller is executing in {:?}",
                    policy.domain, active_domain
                ),
            });
        }
        self.dispatch_command(command_id, arg)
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

        // 3. Propagate stream-compatible values through the acyclic data-flow graph (`P16-03`).
        // Scalar command parameters remain on the command/state path when this graph declares no
        // compatible edge type; they are not implicit stream samples.
        let has_explicit_value = arg.is_some();
        let seed_value = arg.unwrap_or_else(|| StateValue::FloatSeries(vec![1.0]));
        let graph_accepts_seed = self
            .ir
            .data_flow_edges
            .iter()
            .any(|edge| seed_value.matches_type(&edge.value_type));
        outcome.propagated_nodes = if has_explicit_value && !graph_accepts_seed {
            Vec::new()
        } else {
            self.propagate_dataflow(cmd.target_capability_id.as_deref(), seed_value)?
        };

        Ok(outcome)
    }

    /// Topologically evaluate `data_flow_nodes` & `data_flow_edges` verifying acyclicity and units.
    pub fn propagate_dataflow(
        &mut self,
        source_capability: Option<&str>,
        seed: StateValue,
    ) -> Result<Vec<String>, RuntimeError> {
        self.propagate_dataflow_with_numeric_adapters(source_capability, seed, &[])
    }

    /// Evaluate the existing graph with explicit opt-in scalar adapters on selected edges.
    /// Ordinary edges retain their original value-copy behavior.
    pub fn propagate_dataflow_with_numeric_adapters(
        &mut self,
        source_capability: Option<&str>,
        seed: StateValue,
        adapters: &[DataFlowNumericAdapterSpec],
    ) -> Result<Vec<String>, RuntimeError> {
        self.propagate_dataflow_with_unit_conversions(source_capability, seed, adapters, &[])
    }

    /// Evaluate the existing graph with explicitly declared physical unit conversions.
    /// Conversion contracts are edge-local; ordinary edges retain their original strict unit
    /// compatibility behavior. Range adapters and physical conversions may not target the same
    /// edge so their order can never be ambiguous.
    pub fn propagate_dataflow_with_unit_conversions(
        &mut self,
        source_capability: Option<&str>,
        seed: StateValue,
        adapters: &[DataFlowNumericAdapterSpec],
        unit_conversions: &[crate::DataFlowUnitConversionSpec],
    ) -> Result<Vec<String>, RuntimeError> {
        self.propagate_dataflow_with_series_adapters(
            source_capability,
            seed,
            adapters,
            unit_conversions,
            &[],
        )
    }

    /// Evaluate with explicit per-edge FloatSeries range mapping.
    pub fn propagate_dataflow_with_series_adapters(
        &mut self,
        source_capability: Option<&str>,
        seed: StateValue,
        adapters: &[DataFlowNumericAdapterSpec],
        unit_conversions: &[crate::DataFlowUnitConversionSpec],
        series_adapters: &[crate::DataFlowFloatSeriesAdapterSpec],
    ) -> Result<Vec<String>, RuntimeError> {
        self.propagate_dataflow_with_all_adapters(
            source_capability,
            seed,
            adapters,
            unit_conversions,
            series_adapters,
            &[],
        )
    }

    /// Evaluate with scalar, unit, FloatSeries, and exact integer edge adapters.
    pub fn propagate_dataflow_with_all_adapters(
        &mut self,
        source_capability: Option<&str>,
        seed: StateValue,
        adapters: &[DataFlowNumericAdapterSpec],
        unit_conversions: &[crate::DataFlowUnitConversionSpec],
        series_adapters: &[crate::DataFlowFloatSeriesAdapterSpec],
        int_adapters: &[crate::DataFlowIntAdapterSpec],
    ) -> Result<Vec<String>, RuntimeError> {
        crate::validate_data_flow_numeric_adapters(&self.ir, &[], adapters).map_err(|reason| {
            RuntimeError::InvalidParameterType {
                field_id: "dataflow.adapters".into(),
                reason,
            }
        })?;
        crate::validate_data_flow_unit_conversions(&self.ir, &[], unit_conversions).map_err(
            |reason| RuntimeError::InvalidParameterType {
                field_id: "dataflow.unit_conversions".into(),
                reason,
            },
        )?;
        crate::validate_data_flow_float_series_adapters(&self.ir, &[], series_adapters).map_err(
            |reason| RuntimeError::InvalidParameterType {
                field_id: "dataflow.series_adapters".into(),
                reason,
            },
        )?;
        crate::validate_data_flow_int_adapters(&self.ir, &[], int_adapters).map_err(|reason| {
            RuntimeError::InvalidParameterType {
                field_id: "dataflow.int_adapters".into(),
                reason,
            }
        })?;
        let conversion_by_edge: BTreeMap<&str, crate::DataFlowUnitConversion> = unit_conversions
            .iter()
            .map(|spec| (spec.edge_id.as_str(), spec.conversion))
            .collect();
        let adapter_by_edge: BTreeMap<&str, &DataFlowNumericAdapterSpec> = adapters
            .iter()
            .map(|adapter| (adapter.edge_id.as_str(), adapter))
            .collect();
        let series_by_edge: BTreeMap<&str, &crate::DataFlowFloatSeriesAdapterSpec> =
            series_adapters
                .iter()
                .map(|adapter| (adapter.edge_id.as_str(), adapter))
                .collect();
        let int_by_edge: BTreeMap<&str, &crate::DataFlowIntAdapterSpec> = int_adapters
            .iter()
            .map(|adapter| (adapter.edge_id.as_str(), adapter))
            .collect();
        let has_conflict = adapter_by_edge.keys().any(|edge| {
            conversion_by_edge.contains_key(edge)
                || series_by_edge.contains_key(edge)
                || int_by_edge.contains_key(edge)
        }) || series_by_edge
            .keys()
            .any(|edge| conversion_by_edge.contains_key(edge) || int_by_edge.contains_key(edge))
            || int_by_edge
                .keys()
                .any(|edge| conversion_by_edge.contains_key(edge));
        if has_conflict {
            return Err(RuntimeError::InvalidParameterType {
                field_id: "dataflow.adapters".into(),
                reason: "A graph edge cannot combine multiple adapter kinds.".into(),
            });
        }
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
                && !conversion_by_edge.contains_key(edge.id.as_str())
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

        let root_nodes: BTreeSet<&str> = in_degree
            .iter()
            .filter(|&(_, deg)| *deg == 0)
            .map(|(k, _)| *k)
            .collect();
        let mut queue: VecDeque<&str> = root_nodes.iter().copied().collect();
        // Stage propagation so a runtime type mismatch cannot leave a partially updated graph.
        let mut next_outputs = self.dataflow_outputs.clone();
        let mut visited = Vec::new();
        while let Some(node_id) = queue.pop_front() {
            let node = self.ir.data_flow_nodes.iter().find(|n| n.id == node_id);
            let mut val = next_outputs
                .get(node_id)
                .cloned()
                .unwrap_or_else(|| seed.clone());
            let should_seed = match source_capability {
                Some(capability_id) => {
                    node.is_some_and(|node| node.capability_id.as_deref() == Some(capability_id))
                }
                None => root_nodes.contains(node_id),
            };
            if should_seed {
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
            if let Some(edges) = outgoing.get(node_id) {
                for edge in edges {
                    if !val.matches_type(&edge.value_type) {
                        return Err(RuntimeError::InvalidParameterType {
                            field_id: edge.id.clone(),
                            reason: format!(
                                "data-flow value from node '{}' port '{}' does not match declared edge type {:?}",
                                node_id, edge.from_port, edge.value_type
                            ),
                        });
                    }
                }
            }
            next_outputs.insert(node_id.to_owned(), val.clone());
            visited.push(node_id.to_owned());

            if let Some(edges) = outgoing.get(node_id) {
                for edge in edges {
                    let edge_value =
                        if let Some(conversion) = conversion_by_edge.get(edge.id.as_str()) {
                            let StateValue::Float(value) = &val else {
                                return Err(RuntimeError::InvalidParameterType {
                                    field_id: edge.id.clone(),
                                    reason:
                                        "Physical unit conversions accept scalar Float values only."
                                            .into(),
                                });
                            };
                            StateValue::Float(conversion.convert(*value).map_err(|reason| {
                                RuntimeError::InvalidParameterType {
                                    field_id: edge.id.clone(),
                                    reason,
                                }
                            })?)
                        } else if let Some(adapter) = adapter_by_edge.get(edge.id.as_str()) {
                            adapter.adapt_value(&val).map_err(|reason| {
                                RuntimeError::InvalidParameterType {
                                    field_id: edge.id.clone(),
                                    reason,
                                }
                            })?
                        } else if let Some(adapter) = series_by_edge.get(edge.id.as_str()) {
                            adapter.adapt_value(&val).map_err(|reason| {
                                RuntimeError::InvalidParameterType {
                                    field_id: edge.id.clone(),
                                    reason,
                                }
                            })?
                        } else if let Some(adapter) = int_by_edge.get(edge.id.as_str()) {
                            adapter.adapt_value(&val).map_err(|reason| {
                                RuntimeError::InvalidParameterType {
                                    field_id: edge.id.clone(),
                                    reason,
                                }
                            })?
                        } else {
                            val.clone()
                        };
                    if !edge_value.matches_type(&edge.value_type) {
                        return Err(RuntimeError::InvalidParameterType {
                            field_id: edge.id.clone(),
                            reason: format!(
                                "data-flow adapter output does not match declared edge type {:?}",
                                edge.value_type
                            ),
                        });
                    }
                    next_outputs.insert(edge.to_node.clone(), edge_value);
                    if let Some(deg) = in_degree.get_mut(edge.to_node.as_str()) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(edge.to_node.as_str());
                        }
                    }
                }
            }
        }
        self.dataflow_outputs = next_outputs;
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
