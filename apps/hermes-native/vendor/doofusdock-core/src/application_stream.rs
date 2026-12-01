//! Optional application-level bounded buffers for typed streaming dataflow edges.
//!
//! These queues make overflow behavior explicit at the app/runtime boundary. They are not
//! real-time callback queues: use `realtime_stream::bounded_spsc` for that execution context.

use crate::{ApplicationIr, StateValue, StateValueType, TimestampedStreamValue};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Hard upper bound for an application-owned pending edge queue.
pub const MAX_APPLICATION_STREAM_CAPACITY: usize = 1_048_576;

/// Behavior when an application-level edge queue reaches its configured capacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataFlowOverflowPolicy {
    /// Preserve pending values and return the incoming value to the caller.
    RejectNewest,
    /// Remove the oldest pending value and accept the incoming value.
    DropOldest,
    /// Clear pending values and retain only the incoming value.
    KeepLatest,
}

/// Optional queue policy for one existing typed Application IR edge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowBufferPolicy {
    pub edge_id: String,
    pub capacity: usize,
    pub overflow: DataFlowOverflowPolicy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataFlowPushOutcome {
    Enqueued,
    DroppedOldest,
    ReplacedPending { discarded: usize },
}

/// A rejected push preserves the complete stream item for retry or caller-directed handling.
#[derive(Clone, Debug, PartialEq)]
pub enum DataFlowPushError {
    UnknownEdge(String),
    TypeMismatch {
        edge_id: String,
        expected: StateValueType,
        item: TimestampedStreamValue<StateValue>,
    },
    InvalidClock {
        edge_id: String,
        reason: String,
        item: TimestampedStreamValue<StateValue>,
    },
    Full {
        edge_id: String,
        item: TimestampedStreamValue<StateValue>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataFlowQueueStatus {
    pub edge_id: String,
    pub capacity: usize,
    pub pending: usize,
    pub overflow: DataFlowOverflowPolicy,
}

#[derive(Clone, Debug)]
struct EdgeQueue {
    value_type: StateValueType,
    capacity: usize,
    overflow: DataFlowOverflowPolicy,
    items: VecDeque<TimestampedStreamValue<StateValue>>,
}

/// Host-owned optional buffers for selected streaming edges in an existing Application IR.
#[derive(Clone, Debug, Default)]
pub struct ApplicationDataFlowStreams {
    queues: BTreeMap<String, EdgeQueue>,
}

impl ApplicationDataFlowStreams {
    /// Build bounded buffers after validating that each policy targets a declared edge whose
    /// source and destination nodes are both marked as streaming.
    pub fn from_ir(ir: &ApplicationIr, policies: &[DataFlowBufferPolicy]) -> Result<Self, String> {
        ir.validate()?;
        let nodes: BTreeMap<&str, _> = ir
            .data_flow_nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect();
        let edges: BTreeMap<&str, _> = ir
            .data_flow_edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        if edges.len() != ir.data_flow_edges.len()
            || ir
                .data_flow_edges
                .iter()
                .any(|edge| edge.id.trim().is_empty())
        {
            return Err("Application IR stream edges require unique, non-empty IDs.".into());
        }
        let mut seen = BTreeSet::new();
        let mut queues = BTreeMap::new();

        for policy in policies {
            if policy.edge_id.trim().is_empty() || !seen.insert(policy.edge_id.as_str()) {
                return Err(format!(
                    "Invalid or duplicate data-flow buffer policy '{}'.",
                    policy.edge_id
                ));
            }
            if !(1..=MAX_APPLICATION_STREAM_CAPACITY).contains(&policy.capacity) {
                return Err(format!(
                    "Data-flow buffer '{}' capacity must be within 1..={MAX_APPLICATION_STREAM_CAPACITY}.",
                    policy.edge_id
                ));
            }
            let edge = edges.get(policy.edge_id.as_str()).ok_or_else(|| {
                format!(
                    "Data-flow buffer policy references unknown edge '{}'.",
                    policy.edge_id
                )
            })?;
            for node_id in [&edge.from_node, &edge.to_node] {
                let node = nodes
                    .get(node_id.as_str())
                    .expect("validated ApplicationIr edges reference known nodes");
                if !node.streaming {
                    return Err(format!(
                        "Data-flow buffer '{}' requires streaming node '{}'.",
                        policy.edge_id, node_id
                    ));
                }
            }
            queues.insert(
                policy.edge_id.clone(),
                EdgeQueue {
                    value_type: edge.value_type.clone(),
                    capacity: policy.capacity,
                    overflow: policy.overflow,
                    items: VecDeque::with_capacity(policy.capacity),
                },
            );
        }
        Ok(Self { queues })
    }

    /// Validate the typed value and clock, then enqueue according to the configured overflow
    /// policy. Queue capacity is reserved during construction; this application-level method is
    /// still not a real-time API because payload drops and host scheduling are uncontrolled.
    pub fn push(
        &mut self,
        edge_id: &str,
        item: TimestampedStreamValue<StateValue>,
    ) -> Result<DataFlowPushOutcome, DataFlowPushError> {
        let Some(queue) = self.queues.get_mut(edge_id) else {
            return Err(DataFlowPushError::UnknownEdge(edge_id.to_owned()));
        };
        if !item.value.matches_type(&queue.value_type) {
            return Err(DataFlowPushError::TypeMismatch {
                edge_id: edge_id.to_owned(),
                expected: queue.value_type.clone(),
                item,
            });
        }
        if let Err(reason) = item.clock.validate() {
            return Err(DataFlowPushError::InvalidClock {
                edge_id: edge_id.to_owned(),
                reason,
                item,
            });
        }

        if queue.items.len() < queue.capacity {
            queue.items.push_back(item);
            return Ok(DataFlowPushOutcome::Enqueued);
        }
        match queue.overflow {
            DataFlowOverflowPolicy::RejectNewest => Err(DataFlowPushError::Full {
                edge_id: edge_id.to_owned(),
                item,
            }),
            DataFlowOverflowPolicy::DropOldest => {
                queue.items.pop_front();
                queue.items.push_back(item);
                Ok(DataFlowPushOutcome::DroppedOldest)
            }
            DataFlowOverflowPolicy::KeepLatest => {
                let discarded = queue.items.len();
                queue.items.clear();
                queue.items.push_back(item);
                Ok(DataFlowPushOutcome::ReplacedPending { discarded })
            }
        }
    }

    pub fn pop(
        &mut self,
        edge_id: &str,
    ) -> Result<Option<TimestampedStreamValue<StateValue>>, DataFlowPushError> {
        self.queues
            .get_mut(edge_id)
            .map(|queue| queue.items.pop_front())
            .ok_or_else(|| DataFlowPushError::UnknownEdge(edge_id.to_owned()))
    }

    /// Allocate an observability snapshot; keep this off real-time callbacks.
    pub fn snapshot(&self) -> Vec<DataFlowQueueStatus> {
        self.queues
            .iter()
            .map(|(edge_id, queue)| DataFlowQueueStatus {
                edge_id: edge_id.clone(),
                capacity: queue.capacity,
                pending: queue.items.len(),
                overflow: queue.overflow,
            })
            .collect()
    }
}
