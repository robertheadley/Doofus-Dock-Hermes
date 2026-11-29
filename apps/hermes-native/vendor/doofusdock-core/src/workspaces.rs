//! Bounded metadata catalog for host-managed canonical workspace documents.
//!
//! The catalog stores workspace identity and lifecycle only. Each workspace's
//! `LayoutDocument` remains the sole authority for panel ownership and layout.
use crate::{DockError, DockResult, ErrorCode, LayoutDocument, WorkspaceId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

const MAX_RETAINED_RULE_REVISIONS: usize = 16;
const MAX_RETAINED_FOCUS_HISTORY: usize = 16;
const MAX_TRACKED_WORKSPACE_TRANSFERS: usize = 1024;

mod catalog;
#[cfg(test)]
mod tests;

use catalog::workspace_error;
pub use catalog::*;

/// Host-owned collection of per-workspace services with exactly one active
/// document at a time. Each workspace keeps its own undo/event history.
pub struct WorkspaceDocumentHost {
    catalog: WorkspaceCatalog,
    services: BTreeMap<WorkspaceId, crate::DockingService>,
    focus_history: BTreeMap<WorkspaceId, VecDeque<crate::PanelId>>,
    rule_context_documents: BTreeMap<WorkspaceId, VecDeque<LayoutDocument>>,
    rule_event_subscriptions: BTreeMap<WorkspaceId, crate::EventSubscriptionId>,
    rule_event_consumers: BTreeMap<WorkspaceId, crate::WindowRuleEventConsumer>,
    transfer_endpoints: BTreeMap<String, WorkspaceTransferHistory>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceActivation {
    pub previous_workspace: WorkspaceId,
    pub active_workspace: WorkspaceId,
    pub snapshot: crate::ControlSnapshot,
    /// Last observed focused panel if it still exists in this document.
    pub focus_restore: Option<crate::PanelId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceScratchpadTransfer {
    pub transfer_id: String,
    pub source_workspace: WorkspaceId,
    pub target_workspace: WorkspaceId,
    pub window: crate::WindowId,
    pub panels: Vec<crate::PanelId>,
    pub source: crate::TransactionResult,
    pub target: crate::TransactionResult,
}

#[derive(Clone)]
struct WorkspaceTransferHistory {
    source: WorkspaceId,
    target: WorkspaceId,
    source_focus_before: VecDeque<crate::PanelId>,
    target_focus_before: VecDeque<crate::PanelId>,
    source_focus_after: VecDeque<crate::PanelId>,
    target_focus_after: VecDeque<crate::PanelId>,
}

impl WorkspaceDocumentHost {
    pub fn new(
        catalog: WorkspaceCatalog,
        documents: impl IntoIterator<Item = LayoutDocument>,
        history_capacity: usize,
    ) -> DockResult<Self> {
        catalog.validate()?;
        let mut services = BTreeMap::new();
        let mut rule_context_documents = BTreeMap::new();
        let mut rule_event_subscriptions = BTreeMap::new();
        let mut rule_event_consumers = BTreeMap::new();
        for document in documents {
            let workspace = document.workspace.clone();
            if !catalog.workspaces.contains_key(&workspace) {
                return Err(workspace_error(
                    ErrorCode::NotFound,
                    "Workspace document is not registered in the catalog.",
                    &workspace.0,
                ));
            }
            let mut service = crate::DockingService::new(document.clone(), history_capacity)?;
            let subscription = service.subscribe_events()?;
            retain_rule_context_document(&mut rule_context_documents, document);
            rule_event_subscriptions.insert(workspace.clone(), subscription);
            rule_event_consumers
                .insert(workspace.clone(), crate::WindowRuleEventConsumer::default());
            if services.insert(workspace.clone(), service).is_some() {
                return Err(workspace_error(
                    ErrorCode::DuplicateId,
                    "Only one canonical document may be registered per workspace.",
                    workspace.0,
                ));
            }
        }
        let active = catalog.active.as_ref().ok_or_else(|| {
            workspace_error(
                ErrorCode::ConstraintViolation,
                "Workspace document host requires an active workspace.",
                "catalog.active",
            )
        })?;
        if !services.contains_key(active) {
            return Err(workspace_error(
                ErrorCode::NotFound,
                "Active workspace has no loaded canonical document.",
                &active.0,
            ));
        }
        Ok(Self {
            catalog,
            services,
            focus_history: BTreeMap::new(),
            rule_context_documents,
            rule_event_subscriptions,
            rule_event_consumers,
            transfer_endpoints: BTreeMap::new(),
        })
    }

    pub fn catalog(&self) -> &WorkspaceCatalog {
        &self.catalog
    }

    pub fn active_workspace(&self) -> &WorkspaceId {
        self.catalog
            .active
            .as_ref()
            .expect("validated host always has an active workspace")
    }

    pub fn snapshot(&self) -> crate::ControlSnapshot {
        self.services[self.active_workspace()].snapshot()
    }

    pub fn snapshots(&self) -> BTreeMap<WorkspaceId, crate::ControlSnapshot> {
        self.services
            .iter()
            .map(|(workspace, service)| (workspace.clone(), service.snapshot()))
            .collect()
    }

    /// Return names that identify exactly one pinned scratchpad in a loaded,
    /// non-archived workspace. Ambiguous names are omitted from pickers and
    /// remain rejected by `summon_pinned_scratchpad`.
    pub fn pinned_scratchpad_names(&self) -> Vec<String> {
        let mut counts = BTreeMap::<String, usize>::new();
        for (workspace, service) in &self.services {
            if self
                .catalog
                .workspaces
                .get(workspace)
                .is_none_or(|info| info.archived)
            {
                continue;
            }
            for window in &service.snapshot().document.floating_windows {
                if let Some(scratchpad) = &window.scratchpad
                    && scratchpad.pinned_across_workspaces
                {
                    *counts.entry(scratchpad.name.clone()).or_default() += 1;
                }
            }
        }
        counts
            .into_iter()
            .filter_map(|(name, count)| (count == 1).then_some(name))
            .collect()
    }

    /// Rebuild the bounded, revision-exact rule contexts retained by this host.
    /// Requests older than the retention window fail closed.
    pub fn rule_contexts_for_revision(
        &self,
        workspace: &WorkspaceId,
        revision: u64,
        host_capabilities: crate::HostCapabilities,
    ) -> DockResult<Vec<crate::WindowRuleContext>> {
        let document = self
            .rule_context_documents
            .get(workspace)
            .and_then(|documents| {
                documents
                    .iter()
                    .find(|document| document.revision == revision)
            })
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Rule context revision is outside the retained workspace history.",
                    format!("workspace={}:revision={revision}", workspace.0),
                )
            })?;
        crate::WindowRuleContext::for_document(document, host_capabilities)
    }

    /// Poll and evaluate only the events owned by this workspace host. This
    /// method never commits rule actions or invokes host callbacks.
    pub fn poll_rule_events(
        &mut self,
        workspace: &WorkspaceId,
        rules: &crate::WindowRuleSet,
        host_capabilities: crate::HostCapabilities,
        limit: usize,
    ) -> DockResult<Vec<crate::TriggeredRuleEvaluation>> {
        self.poll_rule_events_with_host_context(
            workspace,
            rules,
            host_capabilities,
            limit,
            |_, _, _| None,
        )
    }

    /// Poll workspace events and enrich each canonical per-panel context with
    /// host observations looked up by the exact workspace, revision, and
    /// panel. Returning `None` leaves host-only predicates unset, so rules
    /// requiring those fields do not match. The resolver must use historical
    /// observations for the requested revision rather than current host state.
    pub fn poll_rule_events_with_host_context(
        &mut self,
        workspace: &WorkspaceId,
        rules: &crate::WindowRuleSet,
        host_capabilities: crate::HostCapabilities,
        limit: usize,
        mut resolve_host_context: impl FnMut(
            &WorkspaceId,
            u64,
            &crate::PanelId,
        ) -> Option<crate::WindowRuleHostContext>,
    ) -> DockResult<Vec<crate::TriggeredRuleEvaluation>> {
        let subscription = self
            .rule_event_subscriptions
            .get(workspace)
            .cloned()
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Workspace rule-event subscription was not found.",
                    &workspace.0,
                )
            })?;
        let batch = self
            .services
            .get_mut(workspace)
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Workspace has no loaded event service.",
                    &workspace.0,
                )
            })?
            .read_events(subscription, limit)?;
        let revisions = batch
            .events
            .iter()
            .map(|event| event.revision)
            .collect::<BTreeSet<_>>();
        let mut contexts = Vec::new();
        for revision in revisions {
            let mut revision_contexts =
                self.rule_contexts_for_revision(workspace, revision, host_capabilities.clone())?;
            for context in &mut revision_contexts {
                if let Some(host) =
                    resolve_host_context(&context.workspace_id, context.revision, &context.panel_id)
                {
                    context.group_id = host.group_id;
                    context.modality = host.modality;
                    context.focused = host.focused;
                    context.monitor_role = host.monitor_role;
                    context.viewport_class = host.viewport_class;
                    context.user_metadata = host.user_metadata;
                }
            }
            contexts.extend(revision_contexts);
        }
        self.rule_event_consumers
            .get_mut(workspace)
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Workspace rule-event consumer was not found.",
                    &workspace.0,
                )
            })?
            .evaluate_batch(rules, &batch, &contexts)
    }

    pub fn transact(
        &mut self,
        expected_workspace: &WorkspaceId,
        expected_revision: u64,
        command: crate::CommandId,
        operations: impl IntoIterator<Item = crate::Operation>,
    ) -> DockResult<crate::TransactionResult> {
        self.ensure_active_workspace(expected_workspace, "Transaction")?;
        let result = self
            .active_service_mut()
            .transact(expected_revision, command, operations)?;
        self.retain_active_rule_context_revision(result.document.clone());
        Ok(result)
    }

    /// Apply a complete target document to the active workspace as one undoable operation.
    pub fn apply_layout(
        &mut self,
        expected_revision: u64,
        target: &LayoutDocument,
    ) -> DockResult<crate::TransactionResult> {
        if target.workspace != *self.active_workspace() {
            return Err(workspace_error(
                ErrorCode::Conflict,
                "Target layout belongs to a different active workspace.",
                format!(
                    "expected={}:actual={}",
                    self.active_workspace().0,
                    target.workspace.0
                ),
            ));
        }
        let result = self
            .active_service_mut()
            .apply_layout(expected_revision, target)?;
        self.retain_active_rule_context_revision(result.document.clone());
        Ok(result)
    }

    pub fn undo(
        &mut self,
        expected_workspace: &WorkspaceId,
        expected_revision: u64,
    ) -> DockResult<crate::TransactionResult> {
        self.ensure_active_workspace(expected_workspace, "Undo")?;
        let active = self.active_workspace().clone();
        let active_service = &self.services[&active];
        if let Some(transfer_id) = active_service.top_undo_transfer_id().map(str::to_owned) {
            let transfer = self
                .transfer_endpoints
                .get(&transfer_id)
                .cloned()
                .ok_or_else(|| {
                    workspace_error(
                        ErrorCode::Conflict,
                        "Paired scratchpad transfer metadata is unavailable; refusing a one-sided undo.",
                        &transfer_id,
                    )
                })?;
            let source_snapshot = self.services[&transfer.source].snapshot();
            let target_snapshot = self.services[&transfer.target].snapshot();
            if source_snapshot.revision == expected_revision && active == transfer.source
                || target_snapshot.revision == expected_revision && active == transfer.target
            {
                if self.services[&transfer.source].top_undo_transfer_id()
                    != Some(transfer_id.as_str())
                    || self.services[&transfer.target].top_undo_transfer_id()
                        != Some(transfer_id.as_str())
                {
                    return Err(workspace_error(
                        ErrorCode::Conflict,
                        "Both workspace histories must reach the same transfer before undo.",
                        &transfer_id,
                    ));
                }
                let mut source = self.services[&transfer.source].staged_clone();
                let mut target = self.services[&transfer.target].staged_clone();
                let source_result = source.undo_transfer(source_snapshot.revision, &transfer_id)?;
                let target_result = target.undo_transfer(target_snapshot.revision, &transfer_id)?;
                self.services.insert(transfer.source.clone(), source);
                self.services.insert(transfer.target.clone(), target);
                self.focus_history.insert(
                    transfer.source.clone(),
                    transfer.source_focus_before.clone(),
                );
                self.focus_history.insert(
                    transfer.target.clone(),
                    transfer.target_focus_before.clone(),
                );
                retain_rule_context_document(
                    &mut self.rule_context_documents,
                    source_result.document.clone(),
                );
                retain_rule_context_document(
                    &mut self.rule_context_documents,
                    target_result.document.clone(),
                );
                return Ok(if active == transfer.source {
                    source_result
                } else {
                    target_result
                });
            }
        }
        let result = self.active_service_mut().undo(expected_revision)?;
        self.retain_active_rule_context_revision(result.document.clone());
        Ok(result)
    }

    pub fn redo(
        &mut self,
        expected_workspace: &WorkspaceId,
        expected_revision: u64,
    ) -> DockResult<crate::TransactionResult> {
        self.ensure_active_workspace(expected_workspace, "Redo")?;
        let active = self.active_workspace().clone();
        let active_service = &self.services[&active];
        if let Some(transfer_id) = active_service.top_redo_transfer_id().map(str::to_owned) {
            let transfer = self
                .transfer_endpoints
                .get(&transfer_id)
                .cloned()
                .ok_or_else(|| {
                    workspace_error(
                        ErrorCode::Conflict,
                        "Paired scratchpad transfer metadata is unavailable; refusing a one-sided redo.",
                        &transfer_id,
                    )
                })?;
            let source_snapshot = self.services[&transfer.source].snapshot();
            let target_snapshot = self.services[&transfer.target].snapshot();
            if source_snapshot.revision == expected_revision && active == transfer.source
                || target_snapshot.revision == expected_revision && active == transfer.target
            {
                let source_has_transfer =
                    self.services[&transfer.source].contains_transfer_history(&transfer_id);
                let target_has_transfer =
                    self.services[&transfer.target].contains_transfer_history(&transfer_id);
                if !source_has_transfer || !target_has_transfer {
                    let mut source = self.services[&transfer.source].staged_clone();
                    let mut target = self.services[&transfer.target].staged_clone();
                    source.discard_transfer_redo(&transfer_id);
                    target.discard_transfer_redo(&transfer_id);
                    self.services.insert(transfer.source.clone(), source);
                    self.services.insert(transfer.target.clone(), target);
                    self.transfer_endpoints.remove(&transfer_id);
                } else if self.services[&transfer.source].top_redo_transfer_id()
                    != Some(transfer_id.as_str())
                    || self.services[&transfer.target].top_redo_transfer_id()
                        != Some(transfer_id.as_str())
                {
                    return Err(workspace_error(
                        ErrorCode::Conflict,
                        "Both workspace histories must reach the same transfer before redo.",
                        &transfer_id,
                    ));
                } else {
                    let mut source = self.services[&transfer.source].staged_clone();
                    let mut target = self.services[&transfer.target].staged_clone();
                    let source_result =
                        source.redo_transfer(source_snapshot.revision, &transfer_id)?;
                    let target_result =
                        target.redo_transfer(target_snapshot.revision, &transfer_id)?;
                    self.services.insert(transfer.source.clone(), source);
                    self.services.insert(transfer.target.clone(), target);
                    self.focus_history
                        .insert(transfer.source.clone(), transfer.source_focus_after.clone());
                    self.focus_history
                        .insert(transfer.target.clone(), transfer.target_focus_after.clone());
                    retain_rule_context_document(
                        &mut self.rule_context_documents,
                        source_result.document.clone(),
                    );
                    retain_rule_context_document(
                        &mut self.rule_context_documents,
                        target_result.document.clone(),
                    );
                    return Ok(if active == transfer.source {
                        source_result
                    } else {
                        target_result
                    });
                }
            }
        }
        let result = self.active_service_mut().redo(expected_revision)?;
        self.retain_active_rule_context_revision(result.document.clone());
        Ok(result)
    }

    pub fn apply_profile(
        &mut self,
        expected_workspace: &WorkspaceId,
        expected_revision: u64,
        profile: &crate::WorkspaceProfile,
        assignments: &BTreeMap<String, Vec<crate::PanelId>>,
    ) -> DockResult<crate::ProfileApplication> {
        self.ensure_active_workspace(expected_workspace, "Profile application")?;
        let result =
            self.active_service_mut()
                .apply_profile(expected_revision, profile, assignments)?;
        self.retain_active_rule_context_revision(result.document.clone());
        Ok(result)
    }

    pub fn commit_window_rule(
        &mut self,
        expected_workspace: &WorkspaceId,
        plan: crate::WindowRulePlan,
        command: crate::CommandId,
    ) -> DockResult<crate::WindowRuleCommit> {
        self.ensure_active_workspace(expected_workspace, "Window-rule commit")?;
        let result = plan.commit(self.active_service_mut(), command)?;
        self.retain_active_rule_context_revision(self.snapshot().document);
        Ok(result)
    }

    /// Explicitly commit one event-triggered rule evaluation for the active
    /// workspace. The plan is rebuilt against the exact retained event
    /// revision; the rule-origin command is staged for feedback suppression
    /// and becomes active only if the canonical commit succeeds.
    pub fn commit_triggered_rule(
        &mut self,
        workspace: &WorkspaceId,
        triggered: crate::TriggeredRuleEvaluation,
        host_capabilities: crate::HostCapabilities,
        command: crate::CommandId,
    ) -> DockResult<crate::WindowRuleCommit> {
        if self.active_workspace() != workspace {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Triggered rule belongs to an inactive workspace.",
                format!(
                    "requested={}:active={}",
                    workspace.0,
                    self.active_workspace().0
                ),
            ));
        }
        let context = self
            .rule_contexts_for_revision(
                workspace,
                triggered.evaluation.base_revision,
                host_capabilities,
            )?
            .into_iter()
            .find(|context| context.panel_id == triggered.panel)
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Triggered rule panel is not present in its retained event revision.",
                    &triggered.panel.0,
                )
            })?;
        let plan = crate::WindowRulePlan::prepare(triggered.evaluation, &context)?;
        let mut staged_consumer = self
            .rule_event_consumers
            .get(workspace)
            .cloned()
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Workspace rule-event consumer was not found.",
                    &workspace.0,
                )
            })?;
        let result = plan.commit(
            self.services.get_mut(workspace).ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Workspace document service was not found.",
                    &workspace.0,
                )
            })?,
            command.clone(),
        )?;
        if result.transaction.is_some() || !result.host_intents.is_empty() {
            staged_consumer.suppress_command(command.clone())?;
        }
        self.rule_event_consumers
            .insert(workspace.clone(), staged_consumer);
        self.retain_active_rule_context_revision(self.snapshot().document);
        Ok(result)
    }

    /// Replace the active document after an explicit load/reset. The target
    /// stays in the same workspace and starts at a newer revision with fresh
    /// history/event cursors.
    pub fn replace_active_document(
        &mut self,
        expected_workspace: &WorkspaceId,
        expected_revision: u64,
        mut document: LayoutDocument,
        history_capacity: usize,
    ) -> DockResult<crate::ControlSnapshot> {
        self.ensure_active_workspace(expected_workspace, "Document replacement")?;
        let workspace = self.active_workspace().clone();
        let service = self
            .services
            .get(&workspace)
            .expect("active service exists");
        let current = service.snapshot();
        if current.revision != expected_revision {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Workspace document changed before replacement.",
                format!("expected={expected_revision}:actual={}", current.revision),
            ));
        }
        if document.workspace != workspace {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Replacement document belongs to a different workspace.",
                format!("expected={}:actual={}", workspace.0, document.workspace.0),
            ));
        }
        document.revision = current.revision.checked_add(1).ok_or_else(|| {
            workspace_error(
                ErrorCode::ResourceLimit,
                "Workspace revision overflow prevents document replacement.",
                &workspace.0,
            )
        })?;
        let mut replacement = crate::DockingService::new(document, history_capacity)?;
        let subscription = replacement.subscribe_events()?;
        self.services.insert(workspace.clone(), replacement);
        self.rule_event_subscriptions
            .insert(workspace.clone(), subscription);
        self.rule_event_consumers
            .insert(workspace.clone(), crate::WindowRuleEventConsumer::default());
        self.retain_active_rule_context_revision(self.services[&workspace].snapshot().document);
        Ok(self.services[&workspace].snapshot())
    }

    pub fn record_focus(
        &mut self,
        expected_workspace: &WorkspaceId,
        expected_revision: u64,
        panel: crate::PanelId,
    ) -> DockResult<()> {
        if self.active_workspace() != expected_workspace {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Focus observation belongs to an inactive workspace.",
                format!(
                    "expected={}:active={}",
                    expected_workspace.0,
                    self.active_workspace().0
                ),
            ));
        }
        let snapshot = self.snapshot();
        if snapshot.revision != expected_revision {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Focus observation was reported for a stale workspace revision.",
                format!("expected={expected_revision}:actual={}", snapshot.revision),
            ));
        }
        if snapshot.document.descriptor(&panel).is_none()
            || !panel_is_focusable(&snapshot.document, &panel)
        {
            return Err(workspace_error(
                ErrorCode::NotFound,
                "Focused panel is not placed in the active workspace.",
                &panel.0,
            ));
        }
        let history = self
            .focus_history
            .entry(expected_workspace.clone())
            .or_default();
        history.retain(|candidate| candidate != &panel);
        history.push_front(panel);
        history.truncate(MAX_RETAINED_FOCUS_HISTORY);
        Ok(())
    }

    /// Return the most recently focused placed panel, optionally skipping the
    /// panel being dismissed. Focus history is transient host state, bounded
    /// per workspace, and never changes the canonical document.
    pub fn focus_restore_candidate(
        &self,
        workspace: &WorkspaceId,
        excluding: Option<&crate::PanelId>,
    ) -> Option<crate::PanelId> {
        let excluded = excluding.cloned().into_iter().collect();
        self.focus_restore_candidate_excluding(workspace, &excluded)
    }

    /// Return the most recent still-placed focus target while skipping a set
    /// of panels, such as all members of a closing scratchpad window.
    pub fn focus_restore_candidate_excluding(
        &self,
        workspace: &WorkspaceId,
        excluded: &BTreeSet<crate::PanelId>,
    ) -> Option<crate::PanelId> {
        let document = self.services.get(workspace)?.snapshot().document;
        self.focus_history.get(workspace)?.iter().find_map(|panel| {
            (!excluded.contains(panel)
                && document.descriptor(panel).is_some()
                && panel_is_focusable(&document, panel))
            .then(|| panel.clone())
        })
    }

    /// Activate and summon the unique pinned scratchpad with `name`, wherever
    /// its canonical window is owned. This changes workspace activation and
    /// visibility in one host call while preserving one document/window/panel
    /// identity; it never copies content between workspace documents.
    pub fn summon_pinned_scratchpad(
        &mut self,
        expected_active: &WorkspaceId,
        name: &str,
        command: crate::CommandId,
    ) -> DockResult<WorkspaceActivation> {
        let current = self.active_workspace().clone();
        if &current != expected_active {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Pinned scratchpad summon was prepared from a stale active workspace.",
                format!("expected={}:actual={}", expected_active.0, current.0),
            ));
        }
        if name.is_empty() || name.len() > 64 {
            return Err(workspace_error(
                ErrorCode::ConstraintViolation,
                "Pinned scratchpad name must be a nonempty token of at most 64 bytes.",
                name,
            ));
        }

        let mut matches = self.services.iter().filter_map(|(workspace, service)| {
            service
                .snapshot()
                .document
                .floating_windows
                .iter()
                .find(|window| {
                    window.scratchpad.as_ref().is_some_and(|scratchpad| {
                        scratchpad.name == name && scratchpad.pinned_across_workspaces
                    })
                })
                .map(|window| (workspace.clone(), window.id.clone(), window.root.clone()))
        });
        let Some((target, window, root)) = matches.next() else {
            return Err(workspace_error(
                ErrorCode::NotFound,
                "Pinned scratchpad was not found in any loaded workspace.",
                name,
            ));
        };
        if matches.next().is_some() {
            return Err(workspace_error(
                ErrorCode::Conflict,
                "Pinned scratchpad name is ambiguous across loaded workspaces.",
                name,
            ));
        }

        let catalog_info = self.catalog.workspaces.get(&target).ok_or_else(|| {
            workspace_error(
                ErrorCode::NotFound,
                "Scratchpad workspace was not found.",
                &target.0,
            )
        })?;
        if catalog_info.archived {
            return Err(workspace_error(
                ErrorCode::ConstraintViolation,
                "Pinned scratchpad belongs to an archived workspace.",
                &target.0,
            ));
        }
        let mut next_catalog = self.catalog.clone();
        next_catalog.activate(&target)?;
        let service = self.services.get_mut(&target).ok_or_else(|| {
            workspace_error(
                ErrorCode::NotFound,
                "Pinned scratchpad workspace has no loaded document.",
                &target.0,
            )
        })?;
        let snapshot = service.snapshot();
        let existing = snapshot
            .document
            .floating_windows
            .iter()
            .find(|candidate| candidate.id == window)
            .and_then(|candidate| candidate.scratchpad.clone())
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::Conflict,
                    "Pinned scratchpad changed while its summon was being prepared.",
                    &window.0,
                )
            })?;
        let mut visible = existing;
        visible.visible = true;
        let result = service.transact(
            snapshot.revision,
            command,
            [
                crate::Operation::SetScratchpad {
                    window: window.clone(),
                    config: Some(visible),
                },
                crate::Operation::ActivateFloatingWindow { window },
            ],
        )?;
        self.catalog = next_catalog;
        retain_rule_context_document(&mut self.rule_context_documents, result.document.clone());
        Ok(WorkspaceActivation {
            previous_workspace: current,
            active_workspace: target,
            snapshot: self.services[self.active_workspace()].snapshot(),
            focus_restore: first_panel_in_node(&root),
        })
    }

    /// Move the unique pinned scratchpad named `name` into another loaded
    /// workspace. The source and destination documents commit together, retain
    /// the same window/panel/node identities, and share a paired undo/redo edge.
    pub fn move_pinned_scratchpad(
        &mut self,
        expected_active: &WorkspaceId,
        expected_source_revision: u64,
        expected_target_revision: u64,
        name: &str,
        target_workspace: &WorkspaceId,
        command: crate::CommandId,
    ) -> DockResult<WorkspaceScratchpadTransfer> {
        self.prune_transfer_endpoints();
        if self.active_workspace() != expected_active {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Scratchpad move was prepared from a stale active workspace.",
                format!(
                    "expected={}:actual={}",
                    expected_active.0,
                    self.active_workspace().0
                ),
            ));
        }
        if name.is_empty() || name.len() > 64 || command.is_empty() || command.0.len() > 128 {
            return Err(workspace_error(
                ErrorCode::SchemaError,
                "Scratchpad move requires a valid name and bounded command ID.",
                name,
            ));
        }
        if self.transfer_endpoints.contains_key(&command.0) {
            return Err(workspace_error(
                ErrorCode::DuplicateId,
                "Workspace transfer command ID has already been used.",
                &command.0,
            ));
        }
        if self.transfer_endpoints.len() >= MAX_TRACKED_WORKSPACE_TRANSFERS {
            return Err(workspace_error(
                ErrorCode::ResourceLimit,
                "Workspace transfer history reached its bounded tracking limit.",
                MAX_TRACKED_WORKSPACE_TRANSFERS.to_string(),
            ));
        }
        if !self
            .catalog
            .workspaces
            .get(target_workspace)
            .is_some_and(|info| !info.archived)
            || !self.services.contains_key(target_workspace)
        {
            return Err(workspace_error(
                ErrorCode::NotFound,
                "Scratchpad target must be a loaded, non-archived workspace.",
                &target_workspace.0,
            ));
        }

        let mut owner = None;
        for (workspace, service) in &self.services {
            let Some(info) = self.catalog.workspaces.get(workspace) else {
                continue;
            };
            if info.archived {
                continue;
            }
            for window in &service.snapshot().document.floating_windows {
                if window
                    .scratchpad
                    .as_ref()
                    .is_some_and(|config| config.name == name && config.pinned_across_workspaces)
                {
                    if owner.is_some() {
                        return Err(workspace_error(
                            ErrorCode::Conflict,
                            "Pinned scratchpad name is ambiguous across loaded workspaces.",
                            name,
                        ));
                    }
                    owner = Some((workspace.clone(), window.clone()));
                }
            }
        }
        let (source_workspace, window) = owner.ok_or_else(|| {
            workspace_error(
                ErrorCode::NotFound,
                "Pinned scratchpad was not found in any loaded workspace.",
                name,
            )
        })?;
        if &source_workspace == target_workspace {
            return Err(workspace_error(
                ErrorCode::ConstraintViolation,
                "Pinned scratchpad already belongs to the requested workspace.",
                &target_workspace.0,
            ));
        }

        let source_snapshot = self.services[&source_workspace].snapshot();
        let target_snapshot = self.services[target_workspace].snapshot();
        if source_snapshot.revision != expected_source_revision
            || target_snapshot.revision != expected_target_revision
        {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Scratchpad move was prepared from stale document revisions.",
                format!(
                    "source={}:{} expected={expected_source_revision};target={}:{} expected={expected_target_revision}",
                    source_workspace.0,
                    source_snapshot.revision,
                    target_workspace.0,
                    target_snapshot.revision
                ),
            ));
        }
        let mut panel_ids = BTreeSet::new();
        let mut node_ids = BTreeSet::new();
        collect_subtree_identity(&window.root, &mut node_ids, &mut panel_ids);
        if panel_ids.is_empty() {
            return Err(workspace_error(
                ErrorCode::InvalidLayout,
                "A scratchpad transfer requires at least one canonical panel.",
                name,
            ));
        }
        for (workspace, service) in &self.services {
            if workspace == &source_workspace {
                continue;
            }
            let document = service.snapshot().document;
            if panel_ids
                .iter()
                .any(|panel| document.descriptor(panel).is_some())
            {
                return Err(workspace_error(
                    ErrorCode::DuplicateId,
                    "A transferred panel identity is already registered in another loaded workspace.",
                    name,
                ));
            }
        }
        let mut target_node_ids = BTreeSet::new();
        let mut target_panel_ids = BTreeSet::new();
        if let Some(root) = &target_snapshot.document.root {
            collect_subtree_identity(root, &mut target_node_ids, &mut target_panel_ids);
        }
        for target_window in &target_snapshot.document.floating_windows {
            collect_subtree_identity(
                &target_window.root,
                &mut target_node_ids,
                &mut target_panel_ids,
            );
            if target_window.id == window.id
                || target_window
                    .scratchpad
                    .as_ref()
                    .is_some_and(|config| config.name == name)
            {
                return Err(workspace_error(
                    ErrorCode::DuplicateId,
                    "Target workspace already owns this window identity or scratchpad name.",
                    name,
                ));
            }
        }
        if node_ids.iter().any(|id| target_node_ids.contains(id))
            || panel_ids.iter().any(|id| target_panel_ids.contains(id))
            || panel_ids
                .iter()
                .any(|id| target_snapshot.document.descriptor(id).is_some())
        {
            return Err(workspace_error(
                ErrorCode::DuplicateId,
                "Target workspace already owns a transferred node or panel identity.",
                name,
            ));
        }

        let descriptors = source_snapshot
            .document
            .panels
            .iter()
            .filter(|descriptor| panel_ids.contains(&descriptor.id))
            .cloned()
            .collect::<Vec<_>>();
        if descriptors.len() != panel_ids.len() {
            return Err(workspace_error(
                ErrorCode::InvalidLayout,
                "Scratchpad subtree contains a panel without exactly one source descriptor.",
                name,
            ));
        }
        let mut source_next = source_snapshot.document.clone();
        let mut target_next = target_snapshot.document.clone();
        source_next
            .floating_windows
            .retain(|candidate| candidate.id != window.id);
        source_next.panels = Arc::new(
            source_next
                .panels
                .iter()
                .filter(|descriptor| !panel_ids.contains(&descriptor.id))
                .cloned()
                .collect(),
        );
        source_next
            .pinned_panels
            .retain(|panel| !panel_ids.contains(panel));
        source_next
            .closed_panels
            .retain(|panel| !panel_ids.contains(panel));
        source_next
            .auto_hide_panels
            .retain(|drawer| !panel_ids.contains(&drawer.panel));
        let moved_maximized = source_next
            .maximized_panel
            .as_ref()
            .is_some_and(|panel| panel_ids.contains(panel));
        if moved_maximized && target_next.maximized_panel.is_some() {
            return Err(workspace_error(
                ErrorCode::Conflict,
                "Target workspace already has a maximized panel; refusing to lose maximize state.",
                name,
            ));
        }
        if moved_maximized {
            target_next.maximized_panel = source_next.maximized_panel.take();
        }
        target_next.panels = Arc::new(
            target_next
                .panels
                .iter()
                .cloned()
                .chain(descriptors)
                .collect(),
        );
        for panel in source_snapshot
            .document
            .pinned_panels
            .intersection(&panel_ids)
        {
            target_next.pinned_panels.insert(panel.clone());
        }
        target_next.floating_windows.push(window.clone());

        crate::validate_layout(&source_next)?;
        crate::validate_layout(&target_next)?;
        let mut next_catalog = self.catalog.clone();
        next_catalog.activate(target_workspace)?;
        let mut source_service = self.services[&source_workspace].staged_clone();
        let mut target_service = self.services[target_workspace].staged_clone();
        let source_result = source_service.apply_transfer_layout(
            expected_source_revision,
            &source_next,
            &command.0,
        )?;
        let target_result = target_service.apply_transfer_layout(
            expected_target_revision,
            &target_next,
            &command.0,
        )?;
        if source_result.diff.is_empty() || target_result.diff.is_empty() {
            return Err(workspace_error(
                ErrorCode::Conflict,
                "Scratchpad move did not produce changes in both canonical documents.",
                &command.0,
            ));
        }

        self.services
            .insert(source_workspace.clone(), source_service);
        self.services
            .insert(target_workspace.clone(), target_service);
        let panels = panel_ids.into_iter().collect::<Vec<_>>();
        let source_focus_before = self
            .focus_history
            .get(&source_workspace)
            .cloned()
            .unwrap_or_default();
        let target_focus_before = self
            .focus_history
            .get(target_workspace)
            .cloned()
            .unwrap_or_default();
        let mut source_focus = self
            .focus_history
            .remove(&source_workspace)
            .unwrap_or_default();
        let mut moved_focus = VecDeque::new();
        source_focus.retain(|panel| {
            if panels.contains(panel) {
                moved_focus.push_back(panel.clone());
                false
            } else {
                true
            }
        });
        self.focus_history
            .insert(source_workspace.clone(), source_focus);
        if !moved_focus.is_empty() {
            let target_focus = self
                .focus_history
                .entry(target_workspace.clone())
                .or_default();
            for panel in moved_focus.into_iter().rev() {
                target_focus.retain(|existing| existing != &panel);
                target_focus.push_front(panel);
            }
            target_focus.truncate(MAX_RETAINED_FOCUS_HISTORY);
        }
        self.transfer_endpoints.insert(
            command.0.clone(),
            WorkspaceTransferHistory {
                source: source_workspace.clone(),
                target: target_workspace.clone(),
                source_focus_before,
                target_focus_before,
                source_focus_after: self
                    .focus_history
                    .get(&source_workspace)
                    .cloned()
                    .unwrap_or_default(),
                target_focus_after: self
                    .focus_history
                    .get(target_workspace)
                    .cloned()
                    .unwrap_or_default(),
            },
        );
        retain_rule_context_document(
            &mut self.rule_context_documents,
            source_result.document.clone(),
        );
        retain_rule_context_document(
            &mut self.rule_context_documents,
            target_result.document.clone(),
        );
        self.catalog = next_catalog;
        Ok(WorkspaceScratchpadTransfer {
            transfer_id: command.0,
            source_workspace,
            target_workspace: target_workspace.clone(),
            window: window.id,
            panels,
            source: source_result,
            target: target_result,
        })
    }

    pub fn activate(
        &mut self,
        expected_active: &WorkspaceId,
        target: &WorkspaceId,
    ) -> DockResult<WorkspaceActivation> {
        let current = self.active_workspace().clone();
        if &current != expected_active {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Workspace activation was prepared from a stale active workspace.",
                format!("expected={}:actual={}", expected_active.0, current.0),
            ));
        }
        let info = self.catalog.workspaces.get(target).ok_or_else(|| {
            workspace_error(ErrorCode::NotFound, "Workspace was not found.", &target.0)
        })?;
        if info.archived {
            return Err(workspace_error(
                ErrorCode::ConstraintViolation,
                "Archived workspace cannot be activated.",
                &target.0,
            ));
        }
        let service = self.services.get(target).ok_or_else(|| {
            workspace_error(
                ErrorCode::NotFound,
                "Workspace has no loaded canonical document.",
                &target.0,
            )
        })?;
        self.catalog.activate(target)?;
        let snapshot = service.snapshot();
        let focus_restore = self.focus_restore_candidate(target, None);
        Ok(WorkspaceActivation {
            previous_workspace: current,
            active_workspace: target.clone(),
            snapshot,
            focus_restore,
        })
    }

    /// Create an empty canonical document and activate it as a new workspace.
    pub fn create_workspace(
        &mut self,
        expected_active: &WorkspaceId,
        id: WorkspaceId,
        title: impl Into<String>,
    ) -> DockResult<WorkspaceActivation> {
        let current = self.active_workspace().clone();
        if &current != expected_active {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Workspace creation was prepared from a stale active workspace.",
                format!("expected={}:actual={}", expected_active.0, current.0),
            ));
        }
        let mut catalog = self.catalog.clone();
        catalog.create(id.clone(), title)?;
        catalog.activate(&id)?;
        let document = LayoutDocument::new(format!("workspace-{}", id.0), id.0.clone());
        let mut service = crate::DockingService::new(document, 64)?;
        let snapshot = service.snapshot();
        let subscription = service.subscribe_events()?;
        self.catalog = catalog;
        self.services.insert(id.clone(), service);
        self.rule_event_subscriptions
            .insert(id.clone(), subscription);
        self.rule_event_consumers
            .insert(id.clone(), crate::WindowRuleEventConsumer::default());
        retain_rule_context_document(&mut self.rule_context_documents, snapshot.document.clone());
        Ok(WorkspaceActivation {
            previous_workspace: current,
            active_workspace: id,
            snapshot,
            focus_restore: None,
        })
    }

    pub fn rename_workspace(
        &mut self,
        id: &WorkspaceId,
        title: impl Into<String>,
    ) -> DockResult<()> {
        self.catalog.rename(id, title)
    }

    /// Archive the active workspace and atomically activate another loaded workspace.
    pub fn archive_active_workspace(
        &mut self,
        expected_active: &WorkspaceId,
    ) -> DockResult<WorkspaceActivation> {
        let current = self.active_workspace().clone();
        if &current != expected_active {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Workspace archive was prepared from a stale active workspace.",
                format!("expected={}:actual={}", expected_active.0, current.0),
            ));
        }
        let mut catalog = self.catalog.clone();
        catalog.archive(&current)?;
        let target = catalog.active.clone().ok_or_else(|| {
            workspace_error(
                ErrorCode::ConstraintViolation,
                "Archiving left the workspace catalog without an active document.",
                &current.0,
            )
        })?;
        let service = self.services.get(&target).ok_or_else(|| {
            workspace_error(
                ErrorCode::NotFound,
                "Replacement workspace has no loaded canonical document.",
                &target.0,
            )
        })?;
        let snapshot = service.snapshot();
        let focus_restore = self.focus_restore_candidate(&target, None);
        self.catalog = catalog;
        Ok(WorkspaceActivation {
            previous_workspace: current,
            active_workspace: target,
            snapshot,
            focus_restore,
        })
    }

    pub fn restore_workspace(&mut self, id: &WorkspaceId) -> DockResult<bool> {
        self.catalog.restore(id)
    }

    /// Delete only an inactive workspace whose canonical document retains no content.
    pub fn delete_workspace(&mut self, id: &WorkspaceId) -> DockResult<()> {
        let service = self.services.get(id).ok_or_else(|| {
            workspace_error(
                ErrorCode::NotFound,
                "Workspace has no loaded canonical document.",
                &id.0,
            )
        })?;
        let mut catalog = self.catalog.clone();
        catalog.delete(id, &service.snapshot().document)?;
        self.catalog = catalog;
        self.services.remove(id);
        self.focus_history.remove(id);
        self.rule_context_documents.remove(id);
        self.rule_event_subscriptions.remove(id);
        self.rule_event_consumers.remove(id);
        Ok(())
    }

    pub fn subscribe_events(&mut self) -> DockResult<crate::EventSubscriptionId> {
        let active = self.active_workspace().clone();
        self.subscribe_workspace_events(&active)
    }

    pub fn subscribe_workspace_events(
        &mut self,
        workspace: &WorkspaceId,
    ) -> DockResult<crate::EventSubscriptionId> {
        self.services
            .get_mut(workspace)
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Workspace has no loaded event service.",
                    &workspace.0,
                )
            })?
            .subscribe_events()
    }

    pub fn read_events(
        &mut self,
        subscription: crate::EventSubscriptionId,
        limit: usize,
    ) -> DockResult<crate::EventBatch> {
        let active = self.active_workspace().clone();
        self.read_workspace_events(&active, subscription, limit)
    }

    pub fn read_workspace_events(
        &mut self,
        workspace: &WorkspaceId,
        subscription: crate::EventSubscriptionId,
        limit: usize,
    ) -> DockResult<crate::EventBatch> {
        self.services
            .get_mut(workspace)
            .ok_or_else(|| {
                workspace_error(
                    ErrorCode::NotFound,
                    "Workspace has no loaded event service.",
                    &workspace.0,
                )
            })?
            .read_events(subscription, limit)
    }

    pub fn observe_host_event(
        &mut self,
        workspace: &WorkspaceId,
        expected_revision: u64,
        command: crate::CommandId,
        observation: crate::HostObservation,
    ) -> DockResult<Option<crate::FrameworkEvent>> {
        if self.active_workspace() != workspace {
            return Err(DockError::new(
                ErrorCode::Conflict,
                "Host observation belongs to an inactive workspace.",
                format!(
                    "observed={}:active={}",
                    workspace.0,
                    self.active_workspace().0
                ),
            ));
        }
        self.active_service_mut()
            .observe_host_event(expected_revision, command, observation)
    }

    fn active_service_mut(&mut self) -> &mut crate::DockingService {
        let active = self.active_workspace().clone();
        self.services
            .get_mut(&active)
            .expect("validated host keeps the active workspace document loaded")
    }

    fn ensure_active_workspace(
        &self,
        expected_workspace: &WorkspaceId,
        action: &str,
    ) -> DockResult<()> {
        let active = self.active_workspace();
        if active == expected_workspace {
            return Ok(());
        }
        Err(DockError::new(
            ErrorCode::Conflict,
            format!("{action} belongs to an inactive workspace."),
            format!("expected={}:active={}", expected_workspace.0, active.0),
        ))
    }

    fn prune_transfer_endpoints(&mut self) {
        let services = &self.services;
        self.transfer_endpoints.retain(|transfer_id, transfer| {
            services
                .get(&transfer.source)
                .is_some_and(|service| service.contains_transfer_history(transfer_id))
                || services
                    .get(&transfer.target)
                    .is_some_and(|service| service.contains_transfer_history(transfer_id))
        });
    }

    fn retain_active_rule_context_revision(&mut self, document: LayoutDocument) {
        let workspace = document.workspace.clone();
        let documents = self.rule_context_documents.entry(workspace).or_default();
        retain_rule_context_document_in_history(documents, document);
    }
}

fn retain_rule_context_document(
    histories: &mut BTreeMap<WorkspaceId, VecDeque<LayoutDocument>>,
    document: LayoutDocument,
) {
    retain_rule_context_document_in_history(
        histories.entry(document.workspace.clone()).or_default(),
        document,
    );
}

fn retain_rule_context_document_in_history(
    history: &mut VecDeque<LayoutDocument>,
    document: LayoutDocument,
) {
    if history
        .back()
        .is_some_and(|retained| retained.revision == document.revision)
    {
        *history.back_mut().expect("back exists") = document;
        return;
    }
    history.push_back(document);
    while history.len() > MAX_RETAINED_RULE_REVISIONS {
        history.pop_front();
    }
}

fn panel_is_focusable(document: &LayoutDocument, panel: &crate::PanelId) -> bool {
    document
        .root
        .as_deref()
        .is_some_and(|root| crate::find_panel_leaf(root, panel).is_some())
        || document.floating_windows.iter().any(|window| {
            window
                .scratchpad
                .as_ref()
                .is_none_or(|scratchpad| scratchpad.visible)
                && crate::find_panel_leaf(&window.root, panel).is_some()
        })
}

fn collect_subtree_identity(
    node: &crate::Node,
    nodes: &mut BTreeSet<crate::NodeId>,
    panels: &mut BTreeSet<crate::PanelId>,
) {
    nodes.insert(node.id.clone());
    match &node.kind {
        crate::NodeKind::Panel { panel } | crate::NodeKind::Placeholder { panel, .. } => {
            panels.insert(panel.clone());
        }
        crate::NodeKind::Tabs { items, .. } => {
            for child in items {
                collect_subtree_identity(child, nodes, panels);
            }
        }
        crate::NodeKind::DocumentWell { groups, .. } => {
            for child in groups {
                collect_subtree_identity(child, nodes, panels);
            }
        }
        crate::NodeKind::Split { children, .. } | crate::NodeKind::Extension { children, .. } => {
            for child in children {
                collect_subtree_identity(child, nodes, panels);
            }
        }
    }
}

fn first_panel_in_node(node: &crate::Node) -> Option<crate::PanelId> {
    match &node.kind {
        crate::NodeKind::Panel { panel } => Some(panel.clone()),
        crate::NodeKind::Tabs {
            active_index,
            items,
            ..
        } => items
            .get(*active_index)
            .and_then(|active| first_panel_in_node(active)),
        crate::NodeKind::DocumentWell {
            active_group,
            groups,
        } => groups
            .get(*active_group)
            .and_then(|active| first_panel_in_node(active)),
        crate::NodeKind::Split { children, .. } | crate::NodeKind::Extension { children, .. } => {
            children.iter().find_map(|child| first_panel_in_node(child))
        }
        crate::NodeKind::Placeholder { .. } => None,
    }
}
