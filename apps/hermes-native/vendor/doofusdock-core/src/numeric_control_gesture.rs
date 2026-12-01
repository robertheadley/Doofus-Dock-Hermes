//! Toolkit-neutral begin/update/commit/cancel lifecycle for state-only numeric controls.

use crate::{
    ApplicationRuntimeCore, ApplicationStateFieldUpdate, ApplicationStateHistory,
    NumericControlMappingSpec, RuntimeError, StateValue, StateValueType,
};

/// Transient preview state for one normalized numeric control gesture.
#[derive(Clone, Debug)]
pub struct NumericControlGestureSession {
    app_id: String,
    control_id: String,
    field_id: String,
    baseline: StateValue,
    value_type: StateValueType,
    mapping: NumericControlMappingSpec,
    initial_normalized: f64,
    preview_normalized: f64,
}

impl NumericControlGestureSession {
    /// Begin only for a control that writes directly to app state. Command-bound controls must
    /// use command dispatch because this state-only gesture cannot undo external side effects.
    pub fn begin(
        runtime: &ApplicationRuntimeCore,
        mapping: &NumericControlMappingSpec,
    ) -> Result<Self, RuntimeError> {
        runtime
            .ir
            .validate_numeric_control_mappings(std::slice::from_ref(mapping))
            .map_err(|reason| gesture_error(&mapping.control_id, reason))?;
        let binding = runtime
            .ir
            .bindings
            .iter()
            .find(|binding| binding.control_id == mapping.control_id)
            .expect("numeric mapping validation requires the binding to exist");
        if binding.on_change_command.is_some() || binding.on_trigger_command.is_some() {
            return Err(gesture_error(
                &mapping.control_id,
                "command-bound controls must use command dispatch",
            ));
        }
        let field_id = binding
            .state_field_id
            .as_deref()
            .expect("numeric mapping validation requires a state field")
            .to_owned();
        let field = runtime
            .field_spec(&field_id)
            .expect("numeric mapping validation requires the state field");
        let baseline = runtime
            .get_state(&field_id)
            .cloned()
            .ok_or_else(|| gesture_error(&mapping.control_id, "bound state value is missing"))?;
        let value = baseline.as_numeric().ok_or_else(|| {
            gesture_error(&mapping.control_id, "bound state value is not numeric")
        })?;
        let initial_normalized = mapping
            .mapping
            .value_to_normalized(value)
            .map_err(|reason| gesture_error(&mapping.control_id, reason))?;
        Ok(Self {
            app_id: runtime.ir.app_id.clone(),
            control_id: mapping.control_id.clone(),
            field_id,
            baseline,
            value_type: field.value_type.clone(),
            mapping: mapping.clone(),
            initial_normalized,
            preview_normalized: initial_normalized,
        })
    }

    pub fn initial_normalized(&self) -> f64 {
        self.initial_normalized
    }

    pub fn preview_normalized(&self) -> f64 {
        self.preview_normalized
    }

    pub fn set_normalized(&mut self, normalized: f64) -> Result<f64, RuntimeError> {
        self.mapping
            .mapping
            .normalized_to_value(normalized)
            .map_err(|reason| gesture_error(&self.control_id, reason))?;
        self.preview_normalized = normalized;
        Ok(normalized)
    }

    pub fn adjust_normalized(
        &mut self,
        delta: f64,
        fine_adjustment_scale: Option<f64>,
    ) -> Result<f64, RuntimeError> {
        let normalized = self
            .mapping
            .mapping
            .adjust_normalized(self.preview_normalized, delta, fine_adjustment_scale)
            .map_err(|reason| gesture_error(&self.control_id, reason))?;
        self.preview_normalized = normalized;
        Ok(normalized)
    }

    pub fn preview_value(&self) -> Result<StateValue, RuntimeError> {
        mapped_state_value(&self.mapping, &self.value_type, self.preview_normalized)
    }

    /// Commit exactly one state transaction. The session fails if its bound value or app identity
    /// changed while the gesture was active.
    pub fn commit(
        self,
        runtime: &mut ApplicationRuntimeCore,
        history: &mut ApplicationStateHistory,
        from_system: bool,
    ) -> Result<Vec<String>, RuntimeError> {
        if runtime.ir.app_id != self.app_id {
            return Err(gesture_error(
                &self.control_id,
                "application changed while the gesture was active",
            ));
        }
        runtime
            .ir
            .validate_numeric_control_mappings(std::slice::from_ref(&self.mapping))
            .map_err(|reason| gesture_error(&self.control_id, reason))?;
        let binding = runtime
            .ir
            .bindings
            .iter()
            .find(|binding| binding.control_id == self.control_id)
            .ok_or_else(|| gesture_error(&self.control_id, "control binding was removed"))?;
        if binding.state_field_id.as_deref() != Some(self.field_id.as_str())
            || binding.on_change_command.is_some()
            || binding.on_trigger_command.is_some()
        {
            return Err(gesture_error(
                &self.control_id,
                "control binding changed or acquired a command side effect",
            ));
        }
        if runtime.get_state(&self.field_id) != Some(&self.baseline) {
            return Err(gesture_error(
                &self.control_id,
                "bound state changed while the gesture was active",
            ));
        }
        let value = self.preview_value()?;
        history.execute(
            runtime,
            [ApplicationStateFieldUpdate {
                field_id: self.field_id,
                value,
            }],
            from_system,
        )
    }

    /// Cancel is intentionally side-effect free because preview changes were kept transient.
    pub fn cancel(self) {}
}

fn mapped_state_value(
    mapping: &NumericControlMappingSpec,
    value_type: &StateValueType,
    normalized: f64,
) -> Result<StateValue, RuntimeError> {
    let numeric = mapping
        .mapping
        .normalized_to_value(normalized)
        .map_err(|reason| gesture_error(&mapping.control_id, reason))?;
    match value_type {
        StateValueType::Float => Ok(StateValue::Float(numeric)),
        StateValueType::Int if numeric >= i64::MIN as f64 && numeric <= i64::MAX as f64 => {
            Ok(StateValue::Int(numeric.round() as i64))
        }
        StateValueType::Int => Err(gesture_error(
            &mapping.control_id,
            "mapped value exceeds the integer state range",
        )),
        _ => Err(gesture_error(
            &mapping.control_id,
            "numeric control gesture targets a non-numeric state field",
        )),
    }
}

fn gesture_error(control_id: &str, reason: impl Into<String>) -> RuntimeError {
    RuntimeError::InvalidParameterType {
        field_id: control_id.to_owned(),
        reason: reason.into(),
    }
}
