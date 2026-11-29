//! Reusable A2UI v1.0 host session coordinating surface lifecycle, canonical
//! docking transactions, permission-gated calls, persistent snapshots, and
//! bounded outbound agent event queues.

use crate::a2ui::protocol::{
    A2uiBoundValue, A2uiDataPatchOp, A2uiError, A2uiMessage, A2uiPlacement,
};
use crate::a2ui::surface::{A2uiApplyOutcome, A2uiSurfaceAdapter, A2uiSurfaceSnapshot};
use crate::{
    ApplicationRuntimeCore, CommandId, DockingService, Node, NodeId, NodeKind,
    PermissionManifestEntry, export_doofusdock_a2ui_catalog,
};
use doofus_ucm::A2uiCatalog;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

pub const MAX_PENDING_AGENT_EVENTS: usize = 256;

/// Explicit or automatic destination for a UI-triggered `@call` invocation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum A2uiCallTarget {
    Auto,
    Renderer,
    Agent,
}

/// Host-agnostic UI widget event delivered from any renderer into `A2uiHostSession`.
#[derive(Clone, Debug, PartialEq)]
pub enum A2uiHostWidgetInput {
    DataPatch {
        path: String,
        value: Value,
    },
    InvokeCall {
        call_id: String,
        function: String,
        args: BTreeMap<String, A2uiBoundValue>,
        target: A2uiCallTarget,
    },
}

/// Structured agent callback queued for the host LLM/agent harness.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct A2uiAgentEvent {
    pub surface_id: String,
    pub call_id: String,
    pub function: String,
    pub resolved_args: BTreeMap<String, Value>,
    pub surface_revision: u64,
}

/// Shared host coordinator over `A2uiSurfaceAdapter` preventing duplicated
/// stream/dispatch/rehost glue across reference hosts and consumers.
#[derive(Clone, Debug)]
pub struct A2uiHostSession {
    adapter: A2uiSurfaceAdapter,
    pending_agent_events: VecDeque<A2uiAgentEvent>,
    dropped_agent_events: u64,
}

impl A2uiHostSession {
    pub fn new(
        catalog: A2uiCatalog,
        permissions: Vec<PermissionManifestEntry>,
    ) -> Result<Self, A2uiError> {
        let adapter = A2uiSurfaceAdapter::new(catalog, permissions)?;
        Ok(Self {
            adapter,
            pending_agent_events: VecDeque::new(),
            dropped_agent_events: 0,
        })
    }

    /// Construct a host session pre-loaded with the canonical UCM-derived catalog.
    pub fn with_builtin_catalog(
        permissions: Vec<PermissionManifestEntry>,
    ) -> Result<Self, A2uiError> {
        let catalog =
            export_doofusdock_a2ui_catalog().map_err(|err| A2uiError::MalformedStream {
                reason: err.to_string(),
            })?;
        Self::new(catalog, permissions)
    }

    pub fn adapter(&self) -> &A2uiSurfaceAdapter {
        &self.adapter
    }

    pub fn adapter_mut(&mut self) -> &mut A2uiSurfaceAdapter {
        &mut self.adapter
    }

    pub fn pending_agent_event_count(&self) -> usize {
        self.pending_agent_events.len()
    }

    pub fn dropped_agent_event_count(&self) -> u64 {
        self.dropped_agent_events
    }

    pub fn drain_agent_events(&mut self) -> Vec<A2uiAgentEvent> {
        self.pending_agent_events.drain(..).collect()
    }

    /// Apply a bounded JSONL stream, transact any emitted docking operations via
    /// `service`, and queue any `CallAgentFunction` callbacks for the agent harness.
    pub fn apply_jsonl_to_docking(
        &mut self,
        jsonl: &str,
        service: &mut DockingService,
        command_id: CommandId,
        runtime: Option<&mut ApplicationRuntimeCore>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        let outcome = self.adapter.apply_jsonl_stream(jsonl, runtime)?;
        transact_outcome_ops(service, command_id, &outcome)?;
        enqueue_agent_calls(
            &self.adapter,
            &mut self.pending_agent_events,
            &mut self.dropped_agent_events,
            &outcome,
        );
        Ok(outcome)
    }

    /// Dispatch widget-emitted events using the canonical shared routing rule.
    pub fn dispatch_widget_events(
        &mut self,
        surface_id: &str,
        events: Vec<A2uiHostWidgetInput>,
        runtime: Option<&mut ApplicationRuntimeCore>,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        dispatch_host_widget_inputs(
            &mut self.adapter,
            &mut self.pending_agent_events,
            &mut self.dropped_agent_events,
            surface_id,
            events,
            runtime,
        )
    }

    /// Rehost an active surface between Inline, Docked, Floating, and Scratchpad modes,
    /// committing any required docking operations onto `service`.
    pub fn rehost_surface_in_docking(
        &mut self,
        surface_id: &str,
        placement: A2uiPlacement,
        service: &mut DockingService,
        command_id: CommandId,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        let fallback_target =
            first_reopen_target_node_id(service.snapshot().document.root.as_deref());
        let outcome = self.adapter.rehost_surface_with_fallback_target(
            surface_id,
            placement,
            fallback_target,
        )?;
        transact_outcome_ops(service, command_id, &outcome)?;
        Ok(outcome)
    }

    /// Restore a saved `A2uiSurfaceSnapshot` under `placement` and commit any docking ops.
    pub fn restore_persistent_surface(
        &mut self,
        snapshot: A2uiSurfaceSnapshot,
        placement: A2uiPlacement,
        service: &mut DockingService,
        command_id: CommandId,
    ) -> Result<A2uiApplyOutcome, A2uiError> {
        let outcome = self.adapter.restore_surface_snapshot(snapshot, placement)?;
        transact_outcome_ops(service, command_id, &outcome)?;
        Ok(outcome)
    }

    pub fn export_snapshot(&self, surface_id: &str) -> Result<A2uiSurfaceSnapshot, A2uiError> {
        self.adapter.export_surface_snapshot(surface_id)
    }
}

/// Shared event dispatcher for both `A2uiHostSession` and standalone host adapters
/// (such as `doofusdock-demo`), preventing divergent `@call` routing or queueing rules.
pub fn dispatch_host_widget_inputs(
    adapter: &mut A2uiSurfaceAdapter,
    agent_queue: &mut VecDeque<A2uiAgentEvent>,
    dropped_agent_events: &mut u64,
    surface_id: &str,
    events: Vec<A2uiHostWidgetInput>,
    mut runtime: Option<&mut ApplicationRuntimeCore>,
) -> Result<A2uiApplyOutcome, A2uiError> {
    let mut total = A2uiApplyOutcome::default();
    for event in events {
        let msg = match event {
            A2uiHostWidgetInput::DataPatch { path, value } => A2uiMessage::UpdateDataModel {
                surface_id: surface_id.to_owned(),
                ops: vec![A2uiDataPatchOp::Set { path, value }],
            },
            A2uiHostWidgetInput::InvokeCall {
                call_id,
                function,
                args,
                target,
            } => {
                let route_to_renderer = match target {
                    A2uiCallTarget::Renderer => true,
                    A2uiCallTarget::Agent => false,
                    A2uiCallTarget::Auto => {
                        !function.starts_with("agent.")
                            && adapter.catalog().lookup_function(&function).is_some()
                    }
                };
                if route_to_renderer {
                    A2uiMessage::CallRendererFunction {
                        surface_id: surface_id.to_owned(),
                        call_id,
                        function,
                        args,
                        required_permission: None,
                    }
                } else {
                    A2uiMessage::CallAgentFunction {
                        surface_id: surface_id.to_owned(),
                        call_id,
                        function,
                        args,
                    }
                }
            }
        };
        let outcome = adapter.apply_message(msg, runtime.as_deref_mut())?;
        enqueue_agent_calls(adapter, agent_queue, dropped_agent_events, &outcome);
        total.operations.extend(outcome.operations);
        total.renderer_calls.extend(outcome.renderer_calls);
        total.agent_calls.extend(outcome.agent_calls);
        total
            .updated_runtime_fields
            .extend(outcome.updated_runtime_fields);
    }
    Ok(total)
}

fn enqueue_agent_calls(
    adapter: &A2uiSurfaceAdapter,
    queue: &mut VecDeque<A2uiAgentEvent>,
    dropped_agent_events: &mut u64,
    outcome: &A2uiApplyOutcome,
) {
    for call in &outcome.agent_calls {
        let surface_revision = adapter.surface(&call.surface_id).map_or(0, |s| s.revision);
        if queue.len() >= MAX_PENDING_AGENT_EVENTS {
            queue.pop_front();
            *dropped_agent_events = dropped_agent_events.saturating_add(1);
        }
        queue.push_back(A2uiAgentEvent {
            surface_id: call.surface_id.clone(),
            call_id: call.call_id.clone(),
            function: call.function.clone(),
            resolved_args: call.resolved_args.clone(),
            surface_revision,
        });
    }
}

fn transact_outcome_ops(
    service: &mut DockingService,
    command_id: CommandId,
    outcome: &A2uiApplyOutcome,
) -> Result<(), A2uiError> {
    if outcome.operations.is_empty() {
        return Ok(());
    }
    let rev = service.snapshot().revision;
    service
        .transact(rev, command_id, outcome.operations.clone())
        .map(|_| ())
        .map_err(|err| A2uiError::DockingOperation {
            reason: err.to_string(),
        })
}

fn first_reopen_target_node_id(node: Option<&Node>) -> Option<NodeId> {
    let Some(node) = node else {
        return Some(NodeId::from("root"));
    };
    match &node.kind {
        NodeKind::Tabs { .. } | NodeKind::Panel { .. } => Some(node.id.clone()),
        NodeKind::Split { children, .. } | NodeKind::Extension { children, .. } => children
            .iter()
            .find_map(|c| first_reopen_target_node_id(Some(c.as_ref()))),
        NodeKind::DocumentWell { groups, .. } => groups
            .iter()
            .find_map(|c| first_reopen_target_node_id(Some(c.as_ref()))),
        NodeKind::Placeholder { .. } => None,
    }
}
