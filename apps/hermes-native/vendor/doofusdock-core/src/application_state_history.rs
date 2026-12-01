//! Bounded atomic transactions and undo/redo for application-owned state fields.
//!
//! This history is separate from `UndoStack`, which remains the canonical docking-layout
//! history. It records state-field values only; it cannot reverse external capability effects.

use crate::{ApplicationRuntimeCore, RuntimeError, StateValue};
use doofus_ucm::sha256_hex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const MAX_APPLICATION_STATE_HISTORY: usize = 256;
pub const MAX_APPLICATION_STATE_TRANSACTION_FIELDS: usize = 4096;
pub const MAX_APPLICATION_STATE_TRANSACTION_BYTES: usize = 262_144;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ApplicationStateFieldUpdate {
    pub field_id: String,
    pub value: StateValue,
}

#[derive(Clone, Debug)]
struct HistoryEntry {
    app_id: String,
    schema_fingerprint: String,
    before_fingerprint: String,
    after_fingerprint: String,
    before_values: BTreeMap<String, StateValue>,
    after_values: BTreeMap<String, StateValue>,
    changed_fields: Vec<String>,
}

/// Optional bounded undo/redo history for app-owned state updates.
#[derive(Clone, Debug)]
pub struct ApplicationStateHistory {
    capacity: usize,
    undo: VecDeque<HistoryEntry>,
    redo: VecDeque<HistoryEntry>,
}

impl ApplicationStateHistory {
    pub fn new(capacity: usize) -> Result<Self, String> {
        if capacity > MAX_APPLICATION_STATE_HISTORY {
            return Err(format!(
                "Application state history capacity must not exceed {MAX_APPLICATION_STATE_HISTORY}."
            ));
        }
        Ok(Self {
            capacity,
            undo: VecDeque::new(),
            redo: VecDeque::new(),
        })
    }

    pub fn undo_depth(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo.len()
    }

    /// Atomically validate and apply a batch of state changes, retaining one undo step.
    ///
    /// This does not dispatch commands, dataflow, or external capabilities. Callers needing
    /// those effects must use the normal command dispatch path and manage their own compensation.
    pub fn execute(
        &mut self,
        runtime: &mut ApplicationRuntimeCore,
        updates: impl IntoIterator<Item = ApplicationStateFieldUpdate>,
        from_system: bool,
    ) -> Result<Vec<String>, RuntimeError> {
        let updates: Vec<_> = updates.into_iter().collect();
        if updates.is_empty() || updates.len() > MAX_APPLICATION_STATE_TRANSACTION_FIELDS {
            return Err(history_error(format!(
                "state transactions require 1..={MAX_APPLICATION_STATE_TRANSACTION_FIELDS} field updates"
            )));
        }
        let encoded_updates = serde_json::to_vec(&updates)
            .map_err(|error| history_error(format!("cannot encode state transaction: {error}")))?;
        if encoded_updates.len() > MAX_APPLICATION_STATE_TRANSACTION_BYTES {
            return Err(history_error(format!(
                "state transaction exceeds the {MAX_APPLICATION_STATE_TRANSACTION_BYTES}-byte limit"
            )));
        }
        validate_state_shape_and_values(runtime)?;
        let mut seen = BTreeSet::new();
        for update in &updates {
            if update.field_id.trim().is_empty() || !seen.insert(update.field_id.as_str()) {
                return Err(RuntimeError::InvalidParameterType {
                    field_id: update.field_id.clone(),
                    reason: "state transaction contains an empty or duplicate field ID".into(),
                });
            }
        }

        let (before_fingerprint, schema_fingerprint) = fingerprints(runtime)?;
        let history_stale = self.undo.back().is_some_and(|entry| {
            entry.app_id != runtime.ir.app_id
                || entry.schema_fingerprint != schema_fingerprint
                || entry.after_fingerprint != before_fingerprint
        });

        let mut candidate = runtime.clone();
        for update in updates {
            candidate.set_field_value(&update.field_id, update.value, from_system)?;
        }
        let (after_fingerprint, after_schema_fingerprint) = fingerprints(&candidate)?;
        if schema_fingerprint != after_schema_fingerprint {
            return Err(history_error(
                "application state schema changed during transaction",
            ));
        }
        let changed_fields: Vec<_> = runtime
            .state
            .iter()
            .filter(|(id, value)| candidate.state.get(*id) != Some(*value))
            .map(|(id, _)| id.clone())
            .collect();
        if changed_fields.is_empty() {
            if history_stale {
                self.undo.clear();
                self.redo.clear();
            }
            return Ok(changed_fields);
        }

        if history_stale {
            // Untracked runtime changes invalidate old undo records; never apply an older state
            // snapshot over newer app state. Defer invalidation until the new batch validates.
            self.undo.clear();
            self.redo.clear();
        }
        if self.capacity > 0 {
            let before_values = changed_fields
                .iter()
                .filter_map(|id| {
                    runtime
                        .state
                        .get(id)
                        .map(|value| (id.clone(), value.clone()))
                })
                .collect();
            let after_values = changed_fields
                .iter()
                .filter_map(|id| {
                    candidate
                        .state
                        .get(id)
                        .map(|value| (id.clone(), value.clone()))
                })
                .collect();
            let recorded_values = serde_json::to_vec(&(&before_values, &after_values))
                .map_err(|error| history_error(format!("cannot encode undo values: {error}")))?;
            if recorded_values.len() > MAX_APPLICATION_STATE_TRANSACTION_BYTES {
                return Err(history_error(format!(
                    "transaction undo values exceed the {MAX_APPLICATION_STATE_TRANSACTION_BYTES}-byte limit"
                )));
            }
            self.undo.push_back(HistoryEntry {
                app_id: runtime.ir.app_id.clone(),
                schema_fingerprint,
                before_fingerprint,
                after_fingerprint,
                before_values,
                after_values,
                changed_fields: changed_fields.clone(),
            });
            while self.undo.len() > self.capacity {
                self.undo.pop_front();
            }
        }
        self.redo.clear();
        *runtime = candidate;
        Ok(changed_fields)
    }

    pub fn undo(
        &mut self,
        runtime: &mut ApplicationRuntimeCore,
    ) -> Result<Vec<String>, RuntimeError> {
        let entry = self
            .undo
            .back()
            .cloned()
            .ok_or_else(|| history_error("nothing to undo"))?;
        apply_history_entry(runtime, &entry, false)?;
        self.undo.pop_back();
        Self::push_bounded(self.capacity, &mut self.redo, entry.clone());
        Ok(entry.changed_fields)
    }

    pub fn redo(
        &mut self,
        runtime: &mut ApplicationRuntimeCore,
    ) -> Result<Vec<String>, RuntimeError> {
        let entry = self
            .redo
            .back()
            .cloned()
            .ok_or_else(|| history_error("nothing to redo"))?;
        apply_history_entry(runtime, &entry, true)?;
        self.redo.pop_back();
        Self::push_bounded(self.capacity, &mut self.undo, entry.clone());
        Ok(entry.changed_fields)
    }

    fn push_bounded(capacity: usize, stack: &mut VecDeque<HistoryEntry>, entry: HistoryEntry) {
        if capacity == 0 {
            return;
        }
        stack.push_back(entry);
        while stack.len() > capacity {
            stack.pop_front();
        }
    }
}

fn apply_history_entry(
    runtime: &mut ApplicationRuntimeCore,
    entry: &HistoryEntry,
    forward: bool,
) -> Result<(), RuntimeError> {
    validate_state_shape_and_values(runtime)?;
    let (current_fingerprint, schema_fingerprint) = fingerprints(runtime)?;
    let expected_fingerprint = if forward {
        &entry.before_fingerprint
    } else {
        &entry.after_fingerprint
    };
    if runtime.ir.app_id != entry.app_id || schema_fingerprint != entry.schema_fingerprint {
        return Err(history_error(
            "runtime application or state schema no longer matches history",
        ));
    }
    if &current_fingerprint != expected_fingerprint {
        return Err(history_error(
            "runtime state changed outside this history; undo/redo was rejected",
        ));
    }

    let values = if forward {
        &entry.after_values
    } else {
        &entry.before_values
    };
    let mut candidate = runtime.clone();
    for (field_id, value) in values {
        candidate.set_field_value(field_id, value.clone(), true)?;
    }
    let (result_fingerprint, _) = fingerprints(&candidate)?;
    let expected_result = if forward {
        &entry.after_fingerprint
    } else {
        &entry.before_fingerprint
    };
    if &result_fingerprint != expected_result {
        return Err(history_error(
            "restored field values do not reproduce the recorded application state",
        ));
    }
    *runtime = candidate;
    Ok(())
}

fn validate_state_shape_and_values(runtime: &ApplicationRuntimeCore) -> Result<(), RuntimeError> {
    if runtime.state.len() != runtime.ir.state_fields.len()
        || runtime
            .ir
            .state_fields
            .iter()
            .any(|field| !runtime.state.contains_key(&field.id))
    {
        return Err(history_error(
            "runtime state keys do not match the declared application state schema",
        ));
    }
    let mut validated = runtime.clone();
    for field in &runtime.ir.state_fields {
        let value = runtime
            .state
            .get(&field.id)
            .expect("runtime state shape was checked")
            .clone();
        validated.set_field_value(&field.id, value, true)?;
    }
    Ok(())
}

fn fingerprints(runtime: &ApplicationRuntimeCore) -> Result<(String, String), RuntimeError> {
    let state = serde_json::to_vec(&runtime.state)
        .map_err(|error| history_error(format!("cannot fingerprint application state: {error}")))?;
    let schema = serde_json::to_vec(&(runtime.ir.app_id.as_str(), &runtime.ir.state_fields))
        .map_err(|error| history_error(format!("cannot fingerprint state schema: {error}")))?;
    Ok((sha256_hex(&state), sha256_hex(&schema)))
}

fn history_error(reason: impl Into<String>) -> RuntimeError {
    RuntimeError::InvalidParameterType {
        field_id: "application_state_history".into(),
        reason: reason.into(),
    }
}
