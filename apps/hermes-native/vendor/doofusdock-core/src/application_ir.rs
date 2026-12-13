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

/// Execution domain assigned to a command by an optional runtime policy sidecar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandExecutionDomain {
    RealtimeCallback,
    UiThread,
    AsyncWorker,
    AgentWorkflow,
}

/// Opt-in assignment from an existing command ID to one execution domain.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandExecutionPolicySpec {
    pub command_id: String,
    pub domain: CommandExecutionDomain,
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

/// Monotonic curve applied between normalized control space and a typed domain value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NumericMappingCurve {
    #[default]
    Linear,
    /// Interpolate logarithmically between strictly positive output bounds.
    Logarithmic,
    /// Raise normalized input to a positive exponent before linear interpolation.
    Power { exponent: f64 },
}

/// Optional unit-aware mapping from a normalized control to an application value.
/// The normalized domain is always [0, 1]; output bounds are inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumericValueMappingSpec {
    pub unit: SemanticUnit,
    pub output_min: f64,
    pub output_max: f64,
    #[serde(default)]
    pub curve: NumericMappingCurve,
}

/// Opt-in mapping sidecar keyed by an existing Application IR control ID. Kept separate from
/// `ControlBindingSpec` so adding mapping support does not break downstream Rust struct literals
/// or require existing application packages to change schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NumericControlMappingSpec {
    pub control_id: String,
    pub mapping: NumericValueMappingSpec,
}

impl NumericValueMappingSpec {
    pub fn validate(&self) -> Result<(), String> {
        if !self.output_min.is_finite()
            || !self.output_max.is_finite()
            || self.output_min >= self.output_max
        {
            return Err("Numeric mapping output bounds must be finite and increasing.".into());
        }
        match self.curve {
            NumericMappingCurve::Linear => Ok(()),
            NumericMappingCurve::Logarithmic if self.output_min > 0.0 && self.output_max > 0.0 => {
                Ok(())
            }
            NumericMappingCurve::Logarithmic => {
                Err("Logarithmic mapping requires strictly positive output bounds.".into())
            }
            NumericMappingCurve::Power { exponent } if exponent.is_finite() && exponent > 0.0 => {
                Ok(())
            }
            NumericMappingCurve::Power { .. } => {
                Err("Power mapping exponent must be finite and positive.".into())
            }
        }
    }

    pub fn normalized_to_value(&self, normalized: f64) -> Result<f64, String> {
        self.validate()?;
        if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
            return Err("Normalized control value must be finite and within [0, 1].".into());
        }
        let t = match self.curve {
            NumericMappingCurve::Linear => normalized,
            NumericMappingCurve::Logarithmic => normalized,
            NumericMappingCurve::Power { exponent } => normalized.powf(exponent),
        };
        let value = match self.curve {
            NumericMappingCurve::Logarithmic => {
                self.output_min * (self.output_max / self.output_min).powf(t)
            }
            _ => self.output_min + (self.output_max - self.output_min) * t,
        };
        Ok(value)
    }

    pub fn value_to_normalized(&self, value: f64) -> Result<f64, String> {
        self.validate()?;
        if !value.is_finite() || value < self.output_min || value > self.output_max {
            return Err("Domain value is non-finite or outside mapping output bounds.".into());
        }
        let t = match self.curve {
            NumericMappingCurve::Logarithmic => {
                (value / self.output_min).ln() / (self.output_max / self.output_min).ln()
            }
            _ => (value - self.output_min) / (self.output_max - self.output_min),
        };
        let normalized = match self.curve {
            NumericMappingCurve::Power { exponent } => t.powf(1.0 / exponent),
            _ => t,
        };
        Ok(normalized)
    }

    /// Apply a normalized input delta, optionally attenuating it for a fine-adjust gesture.
    /// The resulting normalized position is clamped to the control's [0,1] range.
    pub fn adjust_normalized(
        &self,
        normalized: f64,
        delta: f64,
        fine_adjustment_scale: Option<f64>,
    ) -> Result<f64, String> {
        self.validate()?;
        if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) || !delta.is_finite() {
            return Err("Adjustment requires a normalized value in [0,1] and finite delta.".into());
        }
        let scale = fine_adjustment_scale.unwrap_or(1.0);
        if !scale.is_finite() || !(0.0..=1.0).contains(&scale) || scale == 0.0 {
            return Err("Fine-adjustment scale must be finite and within (0,1].".into());
        }
        Ok((normalized + delta * scale).clamp(0.0, 1.0))
    }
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
            // Float and FloatSeries type matching also guarantees finite values,
            // before the numeric default is compared with the declared bounds.
            if f.min_value.is_some_and(|min| !min.is_finite())
                || f.max_value.is_some_and(|max| !max.is_finite())
            {
                return Err(format!(
                    "State field '{}' has a non-finite numeric bound.",
                    f.id
                ));
            }
            if let (Some(min), Some(max)) = (f.min_value, f.max_value)
                && min > max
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

    /// Validate optional numeric mapping sidecars against this application's existing controls
    /// and state declarations without modifying the canonical Application IR structure.
    pub fn validate_numeric_control_mappings(
        &self,
        mappings: &[NumericControlMappingSpec],
    ) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        for entry in mappings {
            let control_id = entry.control_id.as_str();
            if control_id.trim().is_empty() || !ids.insert(control_id) {
                return Err(format!(
                    "Invalid or duplicate numeric control mapping '{control_id}'."
                ));
            }
            entry.mapping.validate().map_err(|error| {
                format!("Numeric control mapping '{control_id}' is invalid: {error}")
            })?;
            let binding = self
                .bindings
                .iter()
                .find(|binding| binding.control_id == control_id)
                .ok_or_else(|| {
                    format!("Numeric mapping references unknown control '{control_id}'.")
                })?;
            let field_id = binding.state_field_id.as_deref().ok_or_else(|| {
                format!("Numeric mapping control '{control_id}' has no state field.")
            })?;
            let field = self
                .state_fields
                .iter()
                .find(|field| field.id == field_id)
                .ok_or_else(|| format!("Numeric mapping control '{control_id}' references unknown state field '{field_id}'."))?;
            if !matches!(
                &field.value_type,
                StateValueType::Int | StateValueType::Float
            ) {
                return Err(format!(
                    "Numeric mapping control '{control_id}' targets non-numeric state field '{field_id}'."
                ));
            }
            if !field.unit.is_compatible_with(entry.mapping.unit) {
                return Err(format!(
                    "Numeric mapping control '{control_id}' unit {:?} is incompatible with state field '{}' unit {:?}.",
                    entry.mapping.unit, field_id, field.unit
                ));
            }
            if field
                .min_value
                .is_some_and(|min| entry.mapping.output_min < min)
                || field
                    .max_value
                    .is_some_and(|max| entry.mapping.output_max > max)
            {
                return Err(format!(
                    "Numeric mapping control '{control_id}' bounds exceed state field '{field_id}' bounds."
                ));
            }
        }
        Ok(())
    }

    /// Validate optional property-level authorization bindings against this app's controls and
    /// permission manifest. Authorization remains opt-in and does not alter legacy bindings.
    pub fn validate_numeric_control_authorizations(
        &self,
        authorizations: &[crate::NumericControlAuthorizationSpec],
    ) -> Result<(), String> {
        let mut control_ids = BTreeSet::new();
        for authorization in authorizations {
            if authorization.control_id.trim().is_empty()
                || !control_ids.insert(authorization.control_id.as_str())
            {
                return Err(format!(
                    "Invalid or duplicate numeric control authorization '{}'.",
                    authorization.control_id
                ));
            }
            if authorization.required_permission.trim().is_empty() {
                return Err(format!(
                    "Numeric control authorization '{}' requires a permission ID.",
                    authorization.control_id
                ));
            }
            if !self
                .bindings
                .iter()
                .any(|binding| binding.control_id == authorization.control_id)
            {
                return Err(format!(
                    "Numeric control authorization references unknown control '{}'.",
                    authorization.control_id
                ));
            }
            if !self
                .permissions
                .iter()
                .any(|permission| permission.permission_id == authorization.required_permission)
            {
                return Err(format!(
                    "Numeric control authorization '{}' references undeclared permission '{}'.",
                    authorization.control_id, authorization.required_permission
                ));
            }
        }
        Ok(())
    }

    /// Validate optional command-domain assignments against existing command declarations.
    /// AsyncWorker and AgentWorkflow policies require an async command; synchronous UI and
    /// real-time callback commands must remain synchronous. Real-time commands also cannot be
    /// cancellable because callback cancellation must be owned by a separate coordinator.
    pub fn validate_command_execution_policies(
        &self,
        policies: &[CommandExecutionPolicySpec],
    ) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        for policy in policies {
            if policy.command_id.trim().is_empty() || !ids.insert(policy.command_id.as_str()) {
                return Err(format!(
                    "Invalid or duplicate command execution policy '{}'.",
                    policy.command_id
                ));
            }
            let command = self
                .commands
                .iter()
                .find(|command| command.id == policy.command_id)
                .ok_or_else(|| {
                    format!(
                        "Command execution policy references unknown command '{}'.",
                        policy.command_id
                    )
                })?;
            match policy.domain {
                CommandExecutionDomain::RealtimeCallback
                    if command.async_execution || command.cancellable =>
                {
                    return Err(format!(
                        "Real-time command '{}' must be synchronous and non-cancellable.",
                        policy.command_id
                    ));
                }
                CommandExecutionDomain::UiThread if command.async_execution => {
                    return Err(format!(
                        "UI-thread command '{}' must be synchronous.",
                        policy.command_id
                    ));
                }
                CommandExecutionDomain::AsyncWorker | CommandExecutionDomain::AgentWorkflow
                    if !command.async_execution =>
                {
                    return Err(format!(
                        "Command '{}' assigned to {:?} must declare async_execution.",
                        policy.command_id, policy.domain
                    ));
                }
                _ => {}
            }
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
            && crate::DataFlowUnitConversion::for_units(e.unit, target_unit).is_none()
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
    use crate::{
        ApplicationRealtimeFloatSeriesStreams, ApplicationRealtimeFloatStreams,
        ApplicationRealtimeIntStreams, ApplicationRuntimeCore, DataFlowFloatSeriesAdapterSpec,
        DataFlowIntAdapterSpec, DataFlowNumericAdapterSpec, DataFlowPortClockContract,
        DataFlowPortContract, DataFlowPortDirection, DataFlowPortSignalContract,
        DataFlowSignalKind, DataFlowUnitConversion, DataFlowUnitConversionSpec, LayoutNodeSpec,
        LayoutSlotKind, RealtimeFloatBlockPushError, RealtimeFloatEdgeBinding,
        RealtimeFloatPushError, RealtimeIntEdgeBinding, RealtimeIntPushError, ResponsivePolicy,
        RuntimeError, StreamClock, StreamClockDomain, TimestampedFloat, TimestampedFloatBlock,
        TimestampedInt, validate_data_flow_float_series_adapters, validate_data_flow_int_adapters,
        validate_data_flow_numeric_adapters, validate_data_flow_unit_conversions,
    };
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
                declared_domain: None,
                subdomain: None,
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

    #[test]
    fn application_ir_rejects_non_finite_state_bounds_and_numeric_defaults() {
        let invalid_numbers = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY];
        for invalid_number in invalid_numbers {
            for (min_value, max_value) in
                [(Some(invalid_number), None), (None, Some(invalid_number))]
            {
                let mut app = minimal_app();
                app.state_fields[0].min_value = min_value;
                app.state_fields[0].max_value = max_value;
                let error = app
                    .validate()
                    .expect_err("non-finite one-sided state bound must reject");
                assert!(
                    error.contains("non-finite numeric bound"),
                    "unexpected error: {error}"
                );
            }

            let mut app = minimal_app();
            app.state_fields[0].default_value = StateValue::Float(invalid_number);
            let error = app
                .validate()
                .expect_err("non-finite numeric state default must reject");
            assert!(
                error.contains("default does not match Float"),
                "unexpected error: {error}"
            );
        }

        let mut inverted = minimal_app();
        inverted.state_fields[0].min_value = Some(5.0);
        inverted.state_fields[0].max_value = Some(4.0);
        let error = inverted
            .validate()
            .expect_err("inverted state bounds must reject");
        assert!(
            error.contains("invalid [min, max]"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn numeric_binding_mappings_are_bounded_unit_checked_and_reversible() {
        let log = NumericValueMappingSpec {
            unit: SemanticUnit::Hertz,
            output_min: 20.0,
            output_max: 20_000.0,
            curve: NumericMappingCurve::Logarithmic,
        };
        assert!((log.normalized_to_value(0.5).unwrap() - 632.4555).abs() < 0.01);
        for normalized in [0.0, 0.1, 0.5, 0.9, 1.0] {
            let value = log.normalized_to_value(normalized).unwrap();
            assert!((log.value_to_normalized(value).unwrap() - normalized).abs() < 1e-10);
        }
        assert!(log.normalized_to_value(-0.01).is_err());
        assert!(log.value_to_normalized(19.0).is_err());
        assert_eq!(log.adjust_normalized(0.5, 0.1, Some(0.1)).unwrap(), 0.51);
        assert_eq!(log.adjust_normalized(0.98, 0.1, None).unwrap(), 1.0);
        assert!(log.adjust_normalized(0.5, f64::NAN, None).is_err());

        let power = NumericValueMappingSpec {
            unit: SemanticUnit::Decibel,
            output_min: -24.0,
            output_max: 12.0,
            curve: NumericMappingCurve::Power { exponent: 2.0 },
        };
        assert_eq!(power.normalized_to_value(0.5).unwrap(), -15.0);
        assert!((power.value_to_normalized(-15.0).unwrap() - 0.5).abs() < 1e-12);

        let mut app = minimal_app();
        app.bindings[0].state_field_id = Some("gain_db".into());
        let mappings = vec![NumericControlMappingSpec {
            control_id: "play_btn".into(),
            mapping: power,
        }];
        app.validate_numeric_control_mappings(&mappings)
            .expect("compatible numeric binding");

        let mut bad_mapping = mappings;
        bad_mapping[0].mapping.unit = SemanticUnit::Hertz;
        assert!(
            app.validate_numeric_control_mappings(&bad_mapping)
                .unwrap_err()
                .contains("incompatible")
        );
    }

    #[test]
    fn runtime_dataflow_checks_edge_value_types_atomically() {
        let mut ir = minimal_app();
        ir.data_flow_nodes = vec![
            DataFlowNodeSpec {
                id: "source".into(),
                kind: DataFlowNodeKind::Source,
                capability_id: None,
                streaming: true,
                max_buffer_frames: Some(4),
            },
            DataFlowNodeSpec {
                id: "sink".into(),
                kind: DataFlowNodeKind::Sink,
                capability_id: None,
                streaming: true,
                max_buffer_frames: Some(4),
            },
        ];
        ir.data_flow_edges = vec![DataFlowEdgeSpec {
            id: "source-to-sink".into(),
            from_node: "source".into(),
            from_port: "samples".into(),
            to_node: "sink".into(),
            to_port: "samples".into(),
            value_type: StateValueType::FloatSeries,
            unit: SemanticUnit::None,
            target_unit: None,
        }];
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();

        let error = runtime
            .propagate_dataflow(None, StateValue::Float(1.0))
            .unwrap_err();
        assert!(matches!(
            error,
            RuntimeError::InvalidParameterType { field_id, .. } if field_id == "source-to-sink"
        ));
        assert!(runtime.dataflow_outputs.is_empty());

        runtime
            .propagate_dataflow(None, StateValue::FloatSeries(vec![0.25, 0.75]))
            .unwrap();
        assert_eq!(
            runtime.dataflow_outputs.get("sink"),
            Some(&StateValue::FloatSeries(vec![0.25, 0.75]))
        );
    }

    #[test]
    fn runtime_dataflow_applies_explicit_numeric_adapters_atomically() {
        let mut ir = minimal_app();
        ir.data_flow_nodes = vec![
            DataFlowNodeSpec {
                id: "source".into(),
                kind: DataFlowNodeKind::Source,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
            DataFlowNodeSpec {
                id: "sink".into(),
                kind: DataFlowNodeKind::Sink,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
        ];
        ir.data_flow_edges = vec![DataFlowEdgeSpec {
            id: "gain-remap".into(),
            from_node: "source".into(),
            from_port: "gain".into(),
            to_node: "sink".into(),
            to_port: "gain".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Decibel,
            target_unit: None,
        }];
        let adapter = DataFlowNumericAdapterSpec {
            edge_id: "gain-remap".into(),
            source_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -60.0,
                output_max: 0.0,
                curve: NumericMappingCurve::Linear,
            },
            target_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: 0.0,
                output_max: 1.0,
                curve: NumericMappingCurve::Linear,
            },
        };
        assert_eq!(
            adapter.adapt_value(&StateValue::Float(-30.0)).unwrap(),
            StateValue::Float(0.5)
        );
        assert!(
            validate_data_flow_numeric_adapters(&ir, &[], std::slice::from_ref(&adapter)).is_ok()
        );

        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        runtime
            .propagate_dataflow_with_numeric_adapters(
                None,
                StateValue::Float(-30.0),
                std::slice::from_ref(&adapter),
            )
            .unwrap();
        assert_eq!(
            runtime.dataflow_outputs.get("sink"),
            Some(&StateValue::Float(0.5)),
            "outputs: {:?}",
            runtime.dataflow_outputs
        );

        let before = runtime.dataflow_outputs.clone();
        let error = runtime
            .propagate_dataflow_with_numeric_adapters(None, StateValue::Float(-90.0), &[adapter])
            .unwrap_err();
        assert!(matches!(error, RuntimeError::InvalidParameterType { .. }));
        assert_eq!(runtime.dataflow_outputs, before);
    }

    #[test]
    fn runtime_dataflow_requires_explicit_physical_unit_conversion() {
        let mut ir = minimal_app();
        ir.data_flow_nodes = vec![
            DataFlowNodeSpec {
                id: "source".into(),
                kind: DataFlowNodeKind::Source,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
            DataFlowNodeSpec {
                id: "sink".into(),
                kind: DataFlowNodeKind::Sink,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
        ];
        ir.data_flow_edges = vec![DataFlowEdgeSpec {
            id: "duration".into(),
            from_node: "source".into(),
            from_port: "duration".into(),
            to_node: "sink".into(),
            to_port: "duration".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Seconds,
            target_unit: Some(SemanticUnit::Milliseconds),
        }];
        let conversion = DataFlowUnitConversionSpec {
            edge_id: "duration".into(),
            conversion: DataFlowUnitConversion::SecondsToMilliseconds,
        };
        assert!(
            validate_data_flow_unit_conversions(&ir, &[], std::slice::from_ref(&conversion))
                .is_ok()
        );

        let mut unadapted = ApplicationRuntimeCore::from_ir(ir.clone()).unwrap();
        assert!(
            unadapted
                .propagate_dataflow(None, StateValue::Float(1.25))
                .is_err()
        );
        assert!(unadapted.dataflow_outputs.is_empty());

        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        runtime
            .propagate_dataflow_with_unit_conversions(
                None,
                StateValue::Float(1.25),
                &[],
                std::slice::from_ref(&conversion),
            )
            .unwrap();
        assert_eq!(
            runtime.dataflow_outputs.get("sink"),
            Some(&StateValue::Float(1_250.0))
        );
        let before = runtime.dataflow_outputs.clone();
        assert!(
            runtime
                .propagate_dataflow_with_unit_conversions(
                    None,
                    StateValue::Float(f64::MAX),
                    &[],
                    std::slice::from_ref(&conversion),
                )
                .is_err()
        );
        assert_eq!(runtime.dataflow_outputs, before);

        let mut reverse_ir = runtime.ir.clone();
        reverse_ir.data_flow_edges[0].unit = SemanticUnit::Milliseconds;
        reverse_ir.data_flow_edges[0].target_unit = Some(SemanticUnit::Seconds);
        let reverse = DataFlowUnitConversionSpec {
            edge_id: "duration".into(),
            conversion: DataFlowUnitConversion::MillisecondsToSeconds,
        };
        let mut reverse_runtime = ApplicationRuntimeCore::from_ir(reverse_ir).unwrap();
        reverse_runtime
            .propagate_dataflow_with_unit_conversions(
                None,
                StateValue::Float(1_250.0),
                &[],
                &[reverse],
            )
            .unwrap();
        assert_eq!(
            reverse_runtime.dataflow_outputs.get("sink"),
            Some(&StateValue::Float(1.25))
        );
    }

    #[test]
    fn runtime_dataflow_converts_float_series_units_atomically() {
        let mut ir = minimal_app();
        ir.data_flow_nodes = vec![
            DataFlowNodeSpec {
                id: "source".into(),
                kind: DataFlowNodeKind::Source,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
            DataFlowNodeSpec {
                id: "sink".into(),
                kind: DataFlowNodeKind::Sink,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
        ];
        ir.data_flow_edges = vec![DataFlowEdgeSpec {
            id: "sample-times".into(),
            from_node: "source".into(),
            from_port: "times".into(),
            to_node: "sink".into(),
            to_port: "times".into(),
            value_type: StateValueType::FloatSeries,
            unit: SemanticUnit::Seconds,
            target_unit: Some(SemanticUnit::Milliseconds),
        }];
        let conversion = DataFlowUnitConversionSpec {
            edge_id: "sample-times".into(),
            conversion: DataFlowUnitConversion::SecondsToMilliseconds,
        };
        validate_data_flow_unit_conversions(&ir, &[], std::slice::from_ref(&conversion)).unwrap();
        let mut unadapted = ApplicationRuntimeCore::from_ir(ir.clone()).unwrap();
        assert!(
            unadapted
                .propagate_dataflow(None, StateValue::FloatSeries(vec![0.25, 1.0]))
                .is_err()
        );
        assert!(unadapted.dataflow_outputs.is_empty());

        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        runtime
            .propagate_dataflow_with_unit_conversions(
                None,
                StateValue::FloatSeries(vec![0.001, 1.0, -0.5]),
                &[],
                std::slice::from_ref(&conversion),
            )
            .unwrap();
        assert_eq!(
            runtime.dataflow_outputs.get("sink"),
            Some(&StateValue::FloatSeries(vec![1.0, 1_000.0, -500.0]))
        );
        let before = runtime.dataflow_outputs.clone();
        assert!(
            runtime
                .propagate_dataflow_with_unit_conversions(
                    None,
                    StateValue::FloatSeries(vec![1.0, f32::MAX]),
                    &[],
                    std::slice::from_ref(&conversion),
                )
                .is_err()
        );
        assert_eq!(runtime.dataflow_outputs, before);

        let mut reverse_ir = runtime.ir.clone();
        reverse_ir.data_flow_edges[0].unit = SemanticUnit::Milliseconds;
        reverse_ir.data_flow_edges[0].target_unit = Some(SemanticUnit::Seconds);
        let reverse = DataFlowUnitConversionSpec {
            edge_id: "sample-times".into(),
            conversion: DataFlowUnitConversion::MillisecondsToSeconds,
        };
        let mut reverse_runtime = ApplicationRuntimeCore::from_ir(reverse_ir).unwrap();
        reverse_runtime
            .propagate_dataflow_with_unit_conversions(
                None,
                StateValue::FloatSeries(vec![1.0, 1_000.0, -500.0]),
                &[],
                std::slice::from_ref(&reverse),
            )
            .unwrap();
        assert_eq!(
            reverse_runtime.dataflow_outputs.get("sink"),
            Some(&StateValue::FloatSeries(vec![0.001, 1.0, -0.5]))
        );
        assert!(
            validate_data_flow_unit_conversions(&reverse_runtime.ir, &[], &[conversion]).is_err()
        );
    }

    #[test]
    fn runtime_dataflow_maps_float_series_samples_atomically() {
        let mut ir = minimal_app();
        ir.data_flow_nodes = vec![
            DataFlowNodeSpec {
                id: "source".into(),
                kind: DataFlowNodeKind::Source,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
            DataFlowNodeSpec {
                id: "sink".into(),
                kind: DataFlowNodeKind::Sink,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
        ];
        ir.data_flow_edges = vec![DataFlowEdgeSpec {
            id: "levels".into(),
            from_node: "source".into(),
            from_port: "levels".into(),
            to_node: "sink".into(),
            to_port: "levels".into(),
            value_type: StateValueType::FloatSeries,
            unit: SemanticUnit::Decibel,
            target_unit: None,
        }];
        let adapter = DataFlowFloatSeriesAdapterSpec {
            edge_id: "levels".into(),
            source_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: -60.0,
                output_max: 0.0,
                curve: NumericMappingCurve::Linear,
            },
            target_mapping: NumericValueMappingSpec {
                unit: SemanticUnit::Decibel,
                output_min: 0.0,
                output_max: 1.0,
                curve: NumericMappingCurve::Linear,
            },
        };
        assert!(
            validate_data_flow_float_series_adapters(&ir, &[], std::slice::from_ref(&adapter))
                .is_ok()
        );
        assert_eq!(
            adapter
                .adapt_value(&StateValue::FloatSeries(vec![-60.0, -30.0, 0.0]))
                .unwrap(),
            StateValue::FloatSeries(vec![0.0, 0.5, 1.0])
        );
        assert_eq!(
            adapter
                .adapt_value(&StateValue::FloatSeries(vec![]))
                .unwrap(),
            StateValue::FloatSeries(vec![])
        );

        let mut runtime = ApplicationRuntimeCore::from_ir(ir.clone()).unwrap();
        runtime
            .propagate_dataflow_with_series_adapters(
                None,
                StateValue::FloatSeries(vec![-60.0, -30.0, 0.0]),
                &[],
                &[],
                std::slice::from_ref(&adapter),
            )
            .unwrap();
        assert_eq!(
            runtime.dataflow_outputs.get("sink"),
            Some(&StateValue::FloatSeries(vec![0.0, 0.5, 1.0]))
        );
        let before = runtime.dataflow_outputs.clone();
        assert!(
            runtime
                .propagate_dataflow_with_series_adapters(
                    None,
                    StateValue::FloatSeries(vec![-30.0, -90.0]),
                    &[],
                    &[],
                    std::slice::from_ref(&adapter),
                )
                .is_err()
        );
        assert_eq!(runtime.dataflow_outputs, before);

        ir.data_flow_nodes[0].max_buffer_frames = Some(2);
        let mut bounded = ApplicationRuntimeCore::from_ir(ir).unwrap();
        bounded
            .propagate_dataflow_with_series_adapters(
                None,
                StateValue::FloatSeries(vec![-60.0, -30.0, 0.0]),
                &[],
                &[],
                &[adapter],
            )
            .unwrap();
        assert_eq!(
            bounded.dataflow_outputs.get("sink"),
            Some(&StateValue::FloatSeries(vec![0.5, 1.0]))
        );
    }

    #[test]
    fn runtime_dataflow_maps_integers_exactly_with_checked_overflow() {
        let mut ir = minimal_app();
        ir.data_flow_nodes = vec![
            DataFlowNodeSpec {
                id: "source".into(),
                kind: DataFlowNodeKind::Source,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
            DataFlowNodeSpec {
                id: "sink".into(),
                kind: DataFlowNodeKind::Sink,
                capability_id: None,
                streaming: false,
                max_buffer_frames: None,
            },
        ];
        ir.data_flow_edges = vec![DataFlowEdgeSpec {
            id: "count".into(),
            from_node: "source".into(),
            from_port: "count".into(),
            to_node: "sink".into(),
            to_port: "count".into(),
            value_type: StateValueType::Int,
            unit: SemanticUnit::None,
            target_unit: None,
        }];
        let adapter = DataFlowIntAdapterSpec {
            edge_id: "count".into(),
            scale: 1,
            offset: 1,
        };
        assert!(validate_data_flow_int_adapters(&ir, &[], std::slice::from_ref(&adapter)).is_ok());
        let exact_source = 9_007_199_254_740_993_i64;
        let mut runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        runtime
            .propagate_dataflow_with_all_adapters(
                None,
                StateValue::Int(exact_source),
                &[],
                &[],
                &[],
                std::slice::from_ref(&adapter),
            )
            .unwrap();
        assert_eq!(
            runtime.dataflow_outputs.get("sink"),
            Some(&StateValue::Int(9_007_199_254_740_994_i64))
        );
        let before = runtime.dataflow_outputs.clone();
        let overflow_adapter = DataFlowIntAdapterSpec {
            edge_id: "count".into(),
            scale: 2,
            offset: 0,
        };
        assert!(
            runtime
                .propagate_dataflow_with_all_adapters(
                    None,
                    StateValue::Int(i64::MAX),
                    &[],
                    &[],
                    &[],
                    &[overflow_adapter],
                )
                .is_err()
        );
        assert_eq!(runtime.dataflow_outputs, before);
        assert_eq!(
            adapter.adapt_value(&StateValue::Int(-4)).unwrap(),
            StateValue::Int(-3)
        );
    }

    #[test]
    fn numeric_binding_mapping_is_optional_in_legacy_json() {
        let binding = ControlBindingSpec {
            control_id: "play".into(),
            panel_id: "main".into(),
            component_kind: "button".into(),
            label: "Play".into(),
            state_field_id: None,
            on_trigger_command: None,
            on_change_command: None,
            two_way: false,
            loop_guard_max_depth: 4,
        };
        let value = serde_json::to_value(binding).unwrap();
        let decoded: ControlBindingSpec = serde_json::from_value(value).unwrap();
        assert_eq!(decoded.control_id, "play");
    }

    #[test]
    fn realtime_float_stream_binds_sampled_edge_and_preserves_spsc_contracts() {
        let mut ir = minimal_app();
        ir.data_flow_edges[0].value_type = StateValueType::Float;
        ir.data_flow_edges[0].unit = SemanticUnit::None;
        ir.data_flow_edges[0].target_unit = None;
        let ports = vec![
            DataFlowPortContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                value_type: StateValueType::Float,
                unit: SemanticUnit::None,
            },
            DataFlowPortContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                value_type: StateValueType::Float,
                unit: SemanticUnit::None,
            },
        ];
        let signals = vec![
            DataFlowPortSignalContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                signal_kind: DataFlowSignalKind::Sampled,
            },
            DataFlowPortSignalContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                signal_kind: DataFlowSignalKind::Sampled,
            },
        ];
        let binding = RealtimeFloatEdgeBinding {
            edge_id: "e1".into(),
            clock_domain: StreamClockDomain::Samples { rate_hz: 48_000.0 },
        };
        let mut streams = ApplicationRealtimeFloatStreams::<1>::from_ir(
            &ir,
            &ports,
            &signals,
            std::slice::from_ref(&binding),
        )
        .unwrap();
        let mut producer = streams.take_producer("e1").unwrap();
        let mut consumer = streams.take_consumer("e1").unwrap();
        assert!(streams.take_producer("e1").is_none());
        assert!(streams.take_consumer("e1").is_none());

        let first = TimestampedFloat {
            clock: StreamClock::Samples {
                index: 7,
                rate_hz: 48_000.0,
            },
            value: 0.75,
        };
        assert!(producer.try_push(first).is_ok());
        assert_eq!(
            producer.try_push(first),
            Err(RealtimeFloatPushError::Full(first))
        );
        assert_eq!(consumer.try_pop(), Some(first));

        let wrong_domain = TimestampedFloat {
            clock: StreamClock::Samples {
                index: 8,
                rate_hz: 44_100.0,
            },
            value: 0.5,
        };
        assert_eq!(
            producer.try_push(wrong_domain),
            Err(RealtimeFloatPushError::ClockDomainMismatch(wrong_domain))
        );
        let non_finite = TimestampedFloat {
            clock: first.clock,
            value: f64::NAN,
        };
        assert!(matches!(
            producer.try_push(non_finite),
            Err(RealtimeFloatPushError::NonFiniteValue(item)) if item.value.is_nan()
        ));

        let clock_contracts = vec![
            DataFlowPortClockContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                clock_domain: StreamClockDomain::Samples { rate_hz: 48_000.0 },
            },
            DataFlowPortClockContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                clock_domain: StreamClockDomain::Samples { rate_hz: 48_000.0 },
            },
        ];
        let selected_edges = vec!["e1".to_owned()];
        assert!(
            ApplicationRealtimeFloatStreams::<2>::from_ir_with_clock_contracts(
                &ir,
                &ports,
                &signals,
                &clock_contracts,
                &selected_edges,
            )
            .is_ok()
        );
        let mut mismatched_clocks = clock_contracts.clone();
        mismatched_clocks[1].clock_domain = StreamClockDomain::Samples { rate_hz: 44_100.0 };
        assert!(
            crate::validate_data_flow_port_clock_contracts(
                &ir,
                &ports,
                &signals,
                &mismatched_clocks,
            )
            .is_err()
        );
        let mut invalid_clock = clock_contracts.clone();
        invalid_clock[0].clock_domain = StreamClockDomain::Samples {
            rate_hz: f64::INFINITY,
        };
        assert!(
            crate::validate_data_flow_port_clock_contracts(&ir, &ports, &signals, &invalid_clock,)
                .is_err()
        );
        assert!(
            crate::validate_data_flow_port_clock_contracts(
                &ir,
                &ports,
                &signals,
                &clock_contracts[..1],
            )
            .is_err()
        );

        let mut conversion_ir = ir.clone();
        conversion_ir.data_flow_edges[0].unit = SemanticUnit::Seconds;
        conversion_ir.data_flow_edges[0].target_unit = Some(SemanticUnit::Milliseconds);
        let mut conversion_ports = ports.clone();
        conversion_ports[0].unit = SemanticUnit::Seconds;
        conversion_ports[1].unit = SemanticUnit::Milliseconds;
        let seconds_to_milliseconds = DataFlowUnitConversionSpec {
            edge_id: "e1".into(),
            conversion: DataFlowUnitConversion::SecondsToMilliseconds,
        };
        let conversion_binding = [RealtimeFloatEdgeBinding {
            edge_id: "e1".into(),
            clock_domain: StreamClockDomain::Samples { rate_hz: 48_000.0 },
        }];
        assert!(
            ApplicationRealtimeFloatStreams::<1>::from_ir(
                &conversion_ir,
                &conversion_ports,
                &signals,
                &conversion_binding,
            )
            .is_err()
        );
        assert!(
            ApplicationRealtimeFloatStreams::<1>::from_ir_with_unit_conversions(
                &conversion_ir,
                &conversion_ports,
                &signals,
                std::slice::from_ref(&seconds_to_milliseconds),
                &conversion_binding,
            )
            .is_ok()
        );
        let wrong_conversion = DataFlowUnitConversionSpec {
            edge_id: "e1".into(),
            conversion: DataFlowUnitConversion::MillisecondsToSeconds,
        };
        assert!(
            ApplicationRealtimeFloatStreams::<1>::from_ir_with_unit_conversions(
                &conversion_ir,
                &conversion_ports,
                &signals,
                std::slice::from_ref(&wrong_conversion),
                &conversion_binding,
            )
            .is_err()
        );
        let mut converted_streams =
            ApplicationRealtimeFloatStreams::<1>::from_ir_with_clock_contracts_and_unit_conversions(
                &conversion_ir,
                &conversion_ports,
                &signals,
                &clock_contracts,
                std::slice::from_ref(&seconds_to_milliseconds),
                &selected_edges,
            )
            .unwrap();
        let mut converted_producer = converted_streams.take_producer("e1").unwrap();
        let mut converted_consumer = converted_streams.take_consumer("e1").unwrap();
        let seconds_item = TimestampedFloat {
            clock: first.clock,
            value: 1.25,
        };
        assert!(converted_producer.try_push(seconds_item).is_ok());
        let full_item = TimestampedFloat {
            clock: first.clock,
            value: 2.0,
        };
        assert_eq!(
            converted_producer.try_push(full_item),
            Err(RealtimeFloatPushError::Full(full_item))
        );
        assert_eq!(
            converted_consumer.try_pop(),
            Some(TimestampedFloat {
                clock: first.clock,
                value: 1250.0,
            })
        );
        let overflow_item = TimestampedFloat {
            clock: first.clock,
            value: f64::MAX,
        };
        assert_eq!(
            converted_producer.try_push(overflow_item),
            Err(RealtimeFloatPushError::ConversionOverflow(overflow_item))
        );
        assert_eq!(converted_consumer.try_pop(), None);

        let mut reverse_ir = conversion_ir.clone();
        reverse_ir.data_flow_edges[0].unit = SemanticUnit::Milliseconds;
        reverse_ir.data_flow_edges[0].target_unit = Some(SemanticUnit::Seconds);
        conversion_ports[0].unit = SemanticUnit::Milliseconds;
        conversion_ports[1].unit = SemanticUnit::Seconds;
        let milliseconds_to_seconds = DataFlowUnitConversionSpec {
            edge_id: "e1".into(),
            conversion: DataFlowUnitConversion::MillisecondsToSeconds,
        };
        let mut reverse_streams =
            ApplicationRealtimeFloatStreams::<1>::from_ir_with_unit_conversions(
                &reverse_ir,
                &conversion_ports,
                &signals,
                std::slice::from_ref(&milliseconds_to_seconds),
                &conversion_binding,
            )
            .unwrap();
        let mut reverse_producer = reverse_streams.take_producer("e1").unwrap();
        let mut reverse_consumer = reverse_streams.take_consumer("e1").unwrap();
        assert!(
            reverse_producer
                .try_push(TimestampedFloat {
                    clock: first.clock,
                    value: 2500.0,
                })
                .is_ok()
        );
        assert_eq!(
            reverse_consumer.try_pop(),
            Some(TimestampedFloat {
                clock: first.clock,
                value: 2.5,
            })
        );

        drop(consumer);
        assert_eq!(
            producer.try_push(first),
            Err(RealtimeFloatPushError::Disconnected(first))
        );

        let mut missing_signal = signals.clone();
        missing_signal.pop();
        assert!(
            ApplicationRealtimeFloatStreams::<2>::from_ir(
                &ir,
                &ports,
                &missing_signal,
                std::slice::from_ref(&binding),
            )
            .is_err()
        );
        ir.data_flow_edges[0].value_type = StateValueType::FloatSeries;
        assert!(
            ApplicationRealtimeFloatStreams::<2>::from_ir(
                &ir,
                &ports,
                &signals,
                std::slice::from_ref(&binding),
            )
            .is_err()
        );
        let mut series_ports = ports.clone();
        series_ports[0].value_type = StateValueType::FloatSeries;
        series_ports[1].value_type = StateValueType::FloatSeries;
        let mut block_streams =
            ApplicationRealtimeFloatSeriesStreams::<1, 4>::from_ir_with_clock_contracts(
                &ir,
                &series_ports,
                &signals,
                &clock_contracts,
                &selected_edges,
            )
            .unwrap();
        let mut block_producer = block_streams.take_producer("e1").unwrap();
        let mut block_consumer = block_streams.take_consumer("e1").unwrap();
        assert!(block_streams.take_producer("e1").is_none());
        assert!(block_streams.take_consumer("e1").is_none());
        let block = TimestampedFloatBlock {
            clock: first.clock,
            samples: [0.0, 0.25, -0.5, 1.0],
        };
        assert!(block_producer.try_push(block).is_ok());
        assert_eq!(
            block_producer.try_push(block),
            Err(RealtimeFloatBlockPushError::Full(block))
        );
        assert_eq!(block_consumer.try_pop(), Some(block));
        let non_finite_block = TimestampedFloatBlock {
            clock: first.clock,
            samples: [0.0, f32::INFINITY, 0.5, 1.0],
        };
        assert!(matches!(
            block_producer.try_push(non_finite_block),
            Err(RealtimeFloatBlockPushError::NonFiniteSample(returned))
                if returned.samples[1].is_infinite()
        ));
        let wrong_block_clock = TimestampedFloatBlock {
            clock: StreamClock::Frames {
                index: 1,
                rate_hz: 60.0,
            },
            samples: [0.0; 4],
        };
        assert_eq!(
            block_producer.try_push(wrong_block_clock),
            Err(RealtimeFloatBlockPushError::ClockDomainMismatch(
                wrong_block_clock
            ))
        );
        drop(block_consumer);
        assert_eq!(
            block_producer.try_push(block),
            Err(RealtimeFloatBlockPushError::Disconnected(block))
        );
        assert!(
            ApplicationRealtimeFloatSeriesStreams::<1, 0>::from_ir(
                &ir,
                &series_ports,
                &signals,
                &conversion_binding,
            )
            .is_err()
        );
        assert!(
            ApplicationRealtimeFloatSeriesStreams::<1, 65_537>::from_ir(
                &ir,
                &series_ports,
                &signals,
                &conversion_binding,
            )
            .is_err()
        );
    }

    #[test]
    fn realtime_int_stream_preserves_exact_values_and_uses_checked_affine_mapping() {
        let mut ir = minimal_app();
        ir.data_flow_edges[0].value_type = StateValueType::Int;
        ir.data_flow_edges[0].unit = SemanticUnit::None;
        ir.data_flow_edges[0].target_unit = None;
        let ports = vec![
            DataFlowPortContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                value_type: StateValueType::Int,
                unit: SemanticUnit::None,
            },
            DataFlowPortContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                value_type: StateValueType::Int,
                unit: SemanticUnit::None,
            },
        ];
        let signals = vec![
            DataFlowPortSignalContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                signal_kind: DataFlowSignalKind::Sampled,
            },
            DataFlowPortSignalContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                signal_kind: DataFlowSignalKind::Sampled,
            },
        ];
        let clock_domain = StreamClockDomain::Samples { rate_hz: 48_000.0 };
        let binding = RealtimeIntEdgeBinding {
            edge_id: "e1".into(),
            clock_domain,
        };
        let clock = StreamClock::Samples {
            index: 7,
            rate_hz: 48_000.0,
        };

        let exact = TimestampedInt {
            clock,
            value: 9_007_199_254_740_993,
        };
        let mut identity = ApplicationRealtimeIntStreams::<1>::from_ir(
            &ir,
            &ports,
            &signals,
            std::slice::from_ref(&binding),
        )
        .unwrap();
        let mut producer = identity.take_producer("e1").unwrap();
        let mut consumer = identity.take_consumer("e1").unwrap();
        assert!(producer.try_push(exact).is_ok());
        assert_eq!(consumer.try_pop(), Some(exact));

        let adapter = DataFlowIntAdapterSpec {
            edge_id: "e1".into(),
            scale: 2,
            offset: -3,
        };
        let mut mapped = ApplicationRealtimeIntStreams::<1>::from_ir_with_adapters(
            &ir,
            &ports,
            &signals,
            std::slice::from_ref(&adapter),
            std::slice::from_ref(&binding),
        )
        .unwrap();
        let mut producer = mapped.take_producer("e1").unwrap();
        let mut consumer = mapped.take_consumer("e1").unwrap();
        assert!(producer.try_push(exact).is_ok());
        assert_eq!(
            consumer.try_pop(),
            Some(TimestampedInt {
                clock,
                value: 18_014_398_509_481_983,
            })
        );

        let overflow = TimestampedInt {
            clock,
            value: i64::MAX,
        };
        assert_eq!(
            producer.try_push(overflow),
            Err(RealtimeIntPushError::AdapterOverflow(overflow))
        );
        let mismatch = TimestampedInt {
            clock: StreamClock::Samples {
                index: 8,
                rate_hz: 44_100.0,
            },
            value: 7,
        };
        assert_eq!(
            producer.try_push(mismatch),
            Err(RealtimeIntPushError::ClockDomainMismatch(mismatch))
        );
        let invalid_clock = TimestampedInt {
            clock: StreamClock::Samples {
                index: 9,
                rate_hz: f64::NAN,
            },
            value: 4,
        };
        assert!(matches!(
            producer.try_push(invalid_clock),
            Err(RealtimeIntPushError::InvalidClock(item))
                if item.value == invalid_clock.value
                    && matches!(item.clock, StreamClock::Samples { rate_hz, .. } if rate_hz.is_nan())
        ));
        let one = TimestampedInt { clock, value: 1 };
        assert!(producer.try_push(one).is_ok());
        let full = TimestampedInt { clock, value: 2 };
        assert_eq!(
            producer.try_push(full),
            Err(RealtimeIntPushError::Full(full))
        );
        assert_eq!(
            consumer.try_pop(),
            Some(TimestampedInt { clock, value: -1 })
        );
        drop(consumer);
        let disconnected = TimestampedInt { clock, value: 3 };
        assert_eq!(
            producer.try_push(disconnected),
            Err(RealtimeIntPushError::Disconnected(disconnected))
        );

        let clock_contracts = vec![
            DataFlowPortClockContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                clock_domain,
            },
            DataFlowPortClockContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                clock_domain,
            },
        ];
        let mut persisted =
            ApplicationRealtimeIntStreams::<2>::from_ir_with_clock_contracts_and_adapters(
                &ir,
                &ports,
                &signals,
                &clock_contracts,
                std::slice::from_ref(&adapter),
                &["e1".into()],
            )
            .unwrap();
        let mut producer = persisted.take_producer("e1").unwrap();
        let mut consumer = persisted.take_consumer("e1").unwrap();
        assert!(producer.try_push(exact).is_ok());
        assert_eq!(
            consumer.try_pop(),
            Some(TimestampedInt {
                clock,
                value: 18_014_398_509_481_983,
            })
        );

        let mut wrong_signals = signals.clone();
        wrong_signals[1].signal_kind = DataFlowSignalKind::Frame;
        assert!(
            ApplicationRealtimeIntStreams::<1>::from_ir(
                &ir,
                &ports,
                &wrong_signals,
                std::slice::from_ref(&binding),
            )
            .is_err()
        );
        let mut wrong_ports = ports.clone();
        wrong_ports[0].value_type = StateValueType::Float;
        assert!(
            ApplicationRealtimeIntStreams::<1>::from_ir(
                &ir,
                &wrong_ports,
                &signals,
                std::slice::from_ref(&binding),
            )
            .is_err()
        );
        let mut mismatched_clocks = clock_contracts;
        mismatched_clocks[1].clock_domain = StreamClockDomain::Samples { rate_hz: 44_100.0 };
        assert!(
            ApplicationRealtimeIntStreams::<1>::from_ir_with_clock_contracts(
                &ir,
                &ports,
                &signals,
                &mismatched_clocks,
                &["e1".into()],
            )
            .is_err()
        );
    }

    #[test]
    fn realtime_float_frames_require_frame_signals_and_frame_clock_contracts() {
        let mut ir = minimal_app();
        ir.data_flow_edges[0].value_type = StateValueType::FloatSeries;
        ir.data_flow_edges[0].unit = SemanticUnit::None;
        ir.data_flow_edges[0].target_unit = None;
        let ports = vec![
            DataFlowPortContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                value_type: StateValueType::FloatSeries,
                unit: SemanticUnit::None,
            },
            DataFlowPortContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                value_type: StateValueType::FloatSeries,
                unit: SemanticUnit::None,
            },
        ];
        let signals = vec![
            DataFlowPortSignalContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                signal_kind: DataFlowSignalKind::Frame,
            },
            DataFlowPortSignalContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                signal_kind: DataFlowSignalKind::Frame,
            },
        ];
        let frame_clock = StreamClockDomain::Frames { rate_hz: 30.0 };
        let binding = RealtimeFloatEdgeBinding {
            edge_id: "e1".into(),
            clock_domain: frame_clock,
        };
        let mut streams = ApplicationRealtimeFloatSeriesStreams::<1, 2>::from_ir_frames(
            &ir,
            &ports,
            &signals,
            std::slice::from_ref(&binding),
        )
        .unwrap();
        let mut producer = streams.take_producer("e1").unwrap();
        let mut consumer = streams.take_consumer("e1").unwrap();
        let frame = TimestampedFloatBlock {
            clock: StreamClock::Frames {
                index: 10,
                rate_hz: 30.0,
            },
            samples: [0.125, 0.875],
        };
        assert!(producer.try_push(frame).is_ok());
        assert_eq!(consumer.try_pop(), Some(frame));

        let clocks = vec![
            DataFlowPortClockContract {
                node_id: "src".into(),
                port_id: "pcm".into(),
                direction: DataFlowPortDirection::Output,
                clock_domain: frame_clock,
            },
            DataFlowPortClockContract {
                node_id: "sink".into(),
                port_id: "spectrum".into(),
                direction: DataFlowPortDirection::Input,
                clock_domain: frame_clock,
            },
        ];
        let mut persisted =
            ApplicationRealtimeFloatSeriesStreams::<1, 2>::from_ir_frames_with_clock_contracts(
                &ir,
                &ports,
                &signals,
                &clocks,
                &["e1".into()],
            )
            .unwrap();
        assert!(persisted.take_producer("e1").is_some());

        let sampled_binding = [RealtimeFloatEdgeBinding {
            edge_id: "e1".into(),
            clock_domain: StreamClockDomain::Samples { rate_hz: 30.0 },
        }];
        assert!(
            ApplicationRealtimeFloatSeriesStreams::<1, 2>::from_ir_frames(
                &ir,
                &ports,
                &signals,
                &sampled_binding,
            )
            .is_err()
        );
        let mut wrong_signals = signals.clone();
        wrong_signals[1].signal_kind = DataFlowSignalKind::Sampled;
        assert!(
            ApplicationRealtimeFloatSeriesStreams::<1, 2>::from_ir_frames(
                &ir,
                &ports,
                &wrong_signals,
                std::slice::from_ref(&binding),
            )
            .is_err()
        );
        let mut wrong_clocks = clocks;
        wrong_clocks[1].clock_domain = StreamClockDomain::Samples { rate_hz: 30.0 };
        assert!(
            crate::validate_data_flow_port_clock_contracts(&ir, &ports, &signals, &wrong_clocks,)
                .is_err()
        );
    }
}
