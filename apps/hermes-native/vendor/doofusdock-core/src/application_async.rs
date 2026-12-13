//! Bounded host-facing lifecycle tracking for asynchronous Application IR commands.
//!
//! This coordinator validates admission and records job lifecycle only. It does not run
//! workers, dispatch commands, mutate application state, or claim that cancellation stopped
//! host work; those actions remain owned by the host.

use crate::{
    ApplicationRuntimeCore, CommandExecutionDomain, CommandExecutionPolicySpec, CommandSpec,
};
use std::collections::BTreeMap;
use std::fmt;

/// Lifecycle state recorded for one host-owned asynchronous command job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationAsyncJobState {
    Pending,
    Running,
    CancelRequested,
    Succeeded,
    Failed,
    Cancelled,
}

impl ApplicationAsyncJobState {
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}

/// Terminal result reported by the host after its worker finishes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplicationAsyncJobResult {
    Succeeded,
    Failed { reason: String },
    Cancelled,
}

/// Observable immutable metadata for a tracked async job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationAsyncJob {
    pub job_id: String,
    pub command_id: String,
    pub domain: CommandExecutionDomain,
    pub cancellable: bool,
    pub state: ApplicationAsyncJobState,
    pub result: Option<ApplicationAsyncJobResult>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplicationAsyncError {
    InvalidCapacity,
    InvalidJobId,
    CapacityReached {
        capacity: usize,
    },
    DuplicateJobId(String),
    UnknownCommand(String),
    CommandIsSynchronous(String),
    MissingExecutionPolicy(String),
    InvalidExecutionPolicies(String),
    InvalidExecutionDomain(CommandExecutionDomain),
    PermissionDenied(String),
    UnknownJob(String),
    InvalidTransition {
        job_id: String,
        state: ApplicationAsyncJobState,
    },
    NotCancellable(String),
    InvalidFailureReason,
}

impl fmt::Display for ApplicationAsyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapacity => write!(f, "async coordinator capacity must be positive"),
            Self::InvalidJobId => write!(f, "async job ID must be non-empty and trimmed"),
            Self::CapacityReached { capacity } => {
                write!(f, "async coordinator is at its {capacity}-job capacity")
            }
            Self::DuplicateJobId(id) => write!(f, "async job ID '{id}' is already tracked"),
            Self::UnknownCommand(id) => write!(f, "unknown async command '{id}'"),
            Self::CommandIsSynchronous(id) => {
                write!(f, "command '{id}' is not declared asynchronous")
            }
            Self::MissingExecutionPolicy(id) => {
                write!(f, "async command '{id}' has no explicit execution policy")
            }
            Self::InvalidExecutionPolicies(reason) => {
                write!(f, "invalid command execution policies: {reason}")
            }
            Self::InvalidExecutionDomain(domain) => {
                write!(f, "domain {domain:?} cannot run an async command")
            }
            Self::PermissionDenied(id) => {
                write!(f, "required permission '{id}' is not granted")
            }
            Self::UnknownJob(id) => write!(f, "unknown async job '{id}'"),
            Self::InvalidTransition { job_id, state } => {
                write!(f, "async job '{job_id}' cannot transition from {state:?}")
            }
            Self::NotCancellable(id) => write!(f, "async job '{id}' is not cancellable"),
            Self::InvalidFailureReason => write!(f, "failure reason must be non-empty"),
        }
    }
}

impl std::error::Error for ApplicationAsyncError {}

/// Bounded lifecycle registry for async commands. Terminal records occupy capacity until
/// explicitly removed, so retained history can never grow beyond the configured limit.
#[derive(Clone, Debug)]
pub struct ApplicationAsyncCoordinator {
    capacity: usize,
    jobs: BTreeMap<String, ApplicationAsyncJob>,
}

impl ApplicationAsyncCoordinator {
    pub fn new(capacity: usize) -> Result<Self, ApplicationAsyncError> {
        if capacity == 0 {
            return Err(ApplicationAsyncError::InvalidCapacity);
        }
        Ok(Self {
            capacity,
            jobs: BTreeMap::new(),
        })
    }

    /// Validate a command and reserve a unique bounded job ID. No command is executed here.
    pub fn submit(
        &mut self,
        runtime: &ApplicationRuntimeCore,
        policies: &[CommandExecutionPolicySpec],
        command_id: &str,
        job_id: &str,
    ) -> Result<ApplicationAsyncJob, ApplicationAsyncError> {
        if job_id.trim().is_empty() || job_id.trim() != job_id {
            return Err(ApplicationAsyncError::InvalidJobId);
        }
        if self.jobs.contains_key(job_id) {
            return Err(ApplicationAsyncError::DuplicateJobId(job_id.to_owned()));
        }
        if self.jobs.len() >= self.capacity {
            return Err(ApplicationAsyncError::CapacityReached {
                capacity: self.capacity,
            });
        }
        let (command, domain) = validate_command(runtime, policies, command_id)?;
        authorize(runtime, command)?;
        let job = ApplicationAsyncJob {
            job_id: job_id.to_owned(),
            command_id: command.id.clone(),
            domain,
            cancellable: command.cancellable,
            state: ApplicationAsyncJobState::Pending,
            result: None,
        };
        self.jobs.insert(job_id.to_owned(), job.clone());
        Ok(job)
    }

    /// Revalidate domain policy and current permission before handing the job to a worker.
    pub fn mark_running(
        &mut self,
        runtime: &ApplicationRuntimeCore,
        policies: &[CommandExecutionPolicySpec],
        job_id: &str,
    ) -> Result<ApplicationAsyncJob, ApplicationAsyncError> {
        let job = self
            .jobs
            .get(job_id)
            .ok_or_else(|| ApplicationAsyncError::UnknownJob(job_id.to_owned()))?;
        if job.state != ApplicationAsyncJobState::Pending {
            return Err(ApplicationAsyncError::InvalidTransition {
                job_id: job_id.to_owned(),
                state: job.state,
            });
        }
        let (command, domain) = validate_command(runtime, policies, &job.command_id)?;
        if domain != job.domain {
            return Err(ApplicationAsyncError::InvalidExecutionPolicies(
                "command domain changed after admission".into(),
            ));
        }
        authorize(runtime, command)?;
        let job = self.jobs.get_mut(job_id).expect("job checked above");
        job.state = ApplicationAsyncJobState::Running;
        Ok(job.clone())
    }

    /// Request cooperative cancellation. Pending work is cancelled immediately; running work
    /// enters `CancelRequested` until the host reports its single terminal result.
    pub fn request_cancel(
        &mut self,
        job_id: &str,
    ) -> Result<ApplicationAsyncJob, ApplicationAsyncError> {
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| ApplicationAsyncError::UnknownJob(job_id.to_owned()))?;
        if job.state == ApplicationAsyncJobState::Pending {
            if !job.cancellable {
                return Err(ApplicationAsyncError::NotCancellable(job_id.to_owned()));
            }
            job.state = ApplicationAsyncJobState::Cancelled;
            job.result = Some(ApplicationAsyncJobResult::Cancelled);
        } else if job.state == ApplicationAsyncJobState::Running {
            if !job.cancellable {
                return Err(ApplicationAsyncError::NotCancellable(job_id.to_owned()));
            }
            job.state = ApplicationAsyncJobState::CancelRequested;
        } else if job.state == ApplicationAsyncJobState::CancelRequested {
            // Idempotent request; the host still owns the actual cancellation.
        } else {
            return Err(ApplicationAsyncError::InvalidTransition {
                job_id: job_id.to_owned(),
                state: job.state,
            });
        }
        Ok(job.clone())
    }

    /// Accept exactly one terminal result from a running or cancellation-requested job.
    pub fn complete(
        &mut self,
        job_id: &str,
        result: ApplicationAsyncJobResult,
    ) -> Result<ApplicationAsyncJob, ApplicationAsyncError> {
        if let ApplicationAsyncJobResult::Failed { reason } = &result
            && reason.trim().is_empty()
        {
            return Err(ApplicationAsyncError::InvalidFailureReason);
        }
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| ApplicationAsyncError::UnknownJob(job_id.to_owned()))?;
        if !matches!(
            job.state,
            ApplicationAsyncJobState::Running | ApplicationAsyncJobState::CancelRequested
        ) {
            return Err(ApplicationAsyncError::InvalidTransition {
                job_id: job_id.to_owned(),
                state: job.state,
            });
        }
        job.state = match result {
            ApplicationAsyncJobResult::Succeeded => ApplicationAsyncJobState::Succeeded,
            ApplicationAsyncJobResult::Failed { .. } => ApplicationAsyncJobState::Failed,
            ApplicationAsyncJobResult::Cancelled => ApplicationAsyncJobState::Cancelled,
        };
        job.result = Some(result);
        Ok(job.clone())
    }

    pub fn get(&self, job_id: &str) -> Option<&ApplicationAsyncJob> {
        self.jobs.get(job_id)
    }

    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }

    /// Remove a terminal job to release its bounded registry slot.
    pub fn forget_terminal(
        &mut self,
        job_id: &str,
    ) -> Result<ApplicationAsyncJob, ApplicationAsyncError> {
        let job = self
            .jobs
            .get(job_id)
            .ok_or_else(|| ApplicationAsyncError::UnknownJob(job_id.to_owned()))?;
        if !job.state.is_terminal() {
            return Err(ApplicationAsyncError::InvalidTransition {
                job_id: job_id.to_owned(),
                state: job.state,
            });
        }
        Ok(self.jobs.remove(job_id).expect("job checked above"))
    }
}

fn validate_command<'a>(
    runtime: &'a ApplicationRuntimeCore,
    policies: &[CommandExecutionPolicySpec],
    command_id: &str,
) -> Result<(&'a CommandSpec, CommandExecutionDomain), ApplicationAsyncError> {
    runtime
        .ir
        .validate_command_execution_policies(policies)
        .map_err(ApplicationAsyncError::InvalidExecutionPolicies)?;
    let command = runtime
        .ir
        .commands
        .iter()
        .find(|command| command.id == command_id)
        .ok_or_else(|| ApplicationAsyncError::UnknownCommand(command_id.to_owned()))?;
    if !command.async_execution {
        return Err(ApplicationAsyncError::CommandIsSynchronous(
            command_id.to_owned(),
        ));
    }
    let domain = policies
        .iter()
        .find(|policy| policy.command_id == command_id)
        .map(|policy| policy.domain)
        .ok_or_else(|| ApplicationAsyncError::MissingExecutionPolicy(command_id.to_owned()))?;
    if !matches!(
        domain,
        CommandExecutionDomain::AsyncWorker | CommandExecutionDomain::AgentWorkflow
    ) {
        return Err(ApplicationAsyncError::InvalidExecutionDomain(domain));
    }
    Ok((command, domain))
}

fn authorize(
    runtime: &ApplicationRuntimeCore,
    command: &CommandSpec,
) -> Result<(), ApplicationAsyncError> {
    if let Some(permission_id) = &command.required_permission
        && !runtime.is_permission_authorized(permission_id)
    {
        return Err(ApplicationAsyncError::PermissionDenied(
            permission_id.clone(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        APPLICATION_IR_SCHEMA_VERSION, ApplicationIr, LayoutIr, LayoutNodeSpec, LayoutSlotKind,
        PermissionManifestEntry, PermissionPolicy, ResponsivePolicy,
    };
    use doofus_ucm::{
        ApplicationDomain, CapabilityResolutionPlan, EvidenceLedger, SemanticApplicationSpec,
        SensitivityClass,
    };

    fn runtime(
        async_execution: bool,
        cancellable: bool,
        permission: bool,
    ) -> ApplicationRuntimeCore {
        let mut ir = ApplicationIr {
            schema_version: APPLICATION_IR_SCHEMA_VERSION,
            app_id: "async-test".into(),
            name: "Async Test".into(),
            version: "1".into(),
            theme_id: "default".into(),
            layout_ir: LayoutIr {
                schema_version: 1,
                layout_id: "layout".into(),
                workspace_title: "Test".into(),
                reference_dimensions: [640, 480],
                source_sha256: String::new(),
                evidence: vec![],
                root: LayoutNodeSpec {
                    id: "root".into(),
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
                app_id: "async-test".into(),
                inferred_domain: ApplicationDomain::Audio,
                declared_domain: None,
                subdomain: None,
                secondary_domains: vec![],
                domain_confidence: 1.0,
                purpose: "Async lifecycle contract".into(),
                regions: vec![],
                components: vec![],
                actions: vec![],
                workflows: vec![],
                ambiguities: vec![],
                evidence_ledger: EvidenceLedger::default(),
            },
            capability_plan: CapabilityResolutionPlan {
                app_id: "async-test".into(),
                target_toolkit: "egui".into(),
                resolutions: vec![],
                ordered_steps: vec![],
                unresolved_gaps: vec![],
                restricted_requirements: vec![],
            },
            state_fields: vec![],
            state_machines: vec![],
            commands: vec![
                CommandSpec {
                    id: "cmd.async".into(),
                    target_capability_id: None,
                    parameter_type: None,
                    required_permission: permission.then(|| "network".to_owned()),
                    async_execution,
                    cancellable,
                    error_recovery: crate::ErrorRecoveryPolicy::FailVisible,
                },
                CommandSpec {
                    id: "cmd.sync".into(),
                    target_capability_id: None,
                    parameter_type: None,
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: crate::ErrorRecoveryPolicy::FailVisible,
                },
            ],
            events: vec![],
            data_flow_nodes: vec![],
            data_flow_edges: vec![],
            bindings: vec![],
            permissions: vec![],
            provenance: vec![],
            screenshot_ir: None,
        };
        if permission {
            ir.permissions.push(PermissionManifestEntry {
                permission_id: "network".into(),
                sensitivity: SensitivityClass::Network,
                policy: PermissionPolicy::PromptRequired,
                justification: "Needed by test command".into(),
            });
        }
        ApplicationRuntimeCore::from_ir(ir).expect("test IR is valid")
    }

    fn policies() -> Vec<CommandExecutionPolicySpec> {
        vec![
            CommandExecutionPolicySpec {
                command_id: "cmd.async".into(),
                domain: CommandExecutionDomain::AsyncWorker,
            },
            CommandExecutionPolicySpec {
                command_id: "cmd.sync".into(),
                domain: CommandExecutionDomain::UiThread,
            },
        ]
    }

    #[test]
    fn admission_is_bounded_unique_and_requires_async_declaration() {
        assert_eq!(
            ApplicationAsyncCoordinator::new(0).unwrap_err(),
            ApplicationAsyncError::InvalidCapacity
        );
        let runtime = runtime(true, true, false);
        let policies = policies();
        let mut validation = ApplicationAsyncCoordinator::new(1).unwrap();
        assert!(matches!(
            validation.submit(&runtime, &policies, "cmd.sync", "sync"),
            Err(ApplicationAsyncError::CommandIsSynchronous(_))
        ));
        let mut coordinator = ApplicationAsyncCoordinator::new(1).unwrap();
        coordinator
            .submit(&runtime, &policies, "cmd.async", "job-1")
            .unwrap();
        assert_eq!(
            coordinator.submit(&runtime, &policies, "cmd.async", "job-1"),
            Err(ApplicationAsyncError::DuplicateJobId("job-1".into()))
        );
        assert!(matches!(
            coordinator.submit(&runtime, &policies, "cmd.async", "job-2"),
            Err(ApplicationAsyncError::CapacityReached { capacity: 1 })
        ));
    }

    #[test]
    fn permissions_are_checked_at_admission_and_before_worker_start() {
        let mut runtime = runtime(true, true, true);
        let policies = policies();
        let mut coordinator = ApplicationAsyncCoordinator::new(2).unwrap();
        assert_eq!(
            coordinator.submit(&runtime, &policies, "cmd.async", "denied"),
            Err(ApplicationAsyncError::PermissionDenied("network".into()))
        );
        runtime.grant_permission("network").unwrap();
        coordinator
            .submit(&runtime, &policies, "cmd.async", "revoked")
            .unwrap();
        runtime.revoke_permission("network").unwrap();
        assert_eq!(
            coordinator.mark_running(&runtime, &policies, "revoked"),
            Err(ApplicationAsyncError::PermissionDenied("network".into()))
        );
        assert_eq!(
            coordinator.get("revoked").unwrap().state,
            ApplicationAsyncJobState::Pending
        );
    }

    #[test]
    fn cancellation_is_idempotent_and_completion_is_exactly_once() {
        let runtime = runtime(true, true, false);
        let policies = policies();
        let mut coordinator = ApplicationAsyncCoordinator::new(3).unwrap();
        coordinator
            .submit(&runtime, &policies, "cmd.async", "running")
            .unwrap();
        coordinator
            .mark_running(&runtime, &policies, "running")
            .unwrap();
        assert_eq!(
            coordinator.request_cancel("running").unwrap().state,
            ApplicationAsyncJobState::CancelRequested
        );
        assert_eq!(
            coordinator.request_cancel("running").unwrap().state,
            ApplicationAsyncJobState::CancelRequested
        );
        let terminal = coordinator
            .complete("running", ApplicationAsyncJobResult::Cancelled)
            .unwrap();
        assert_eq!(terminal.state, ApplicationAsyncJobState::Cancelled);
        assert_eq!(
            coordinator.complete("running", ApplicationAsyncJobResult::Succeeded),
            Err(ApplicationAsyncError::InvalidTransition {
                job_id: "running".into(),
                state: ApplicationAsyncJobState::Cancelled,
            })
        );
        assert!(matches!(
            coordinator.complete("stale", ApplicationAsyncJobResult::Succeeded),
            Err(ApplicationAsyncError::UnknownJob(_))
        ));
    }

    #[test]
    fn pending_cancellation_and_retention_are_bounded() {
        let runtime = runtime(true, true, false);
        let policies = policies();
        let mut coordinator = ApplicationAsyncCoordinator::new(1).unwrap();
        coordinator
            .submit(&runtime, &policies, "cmd.async", "pending")
            .unwrap();
        assert_eq!(
            coordinator.request_cancel("pending").unwrap().state,
            ApplicationAsyncJobState::Cancelled
        );
        assert!(matches!(
            coordinator.submit(&runtime, &policies, "cmd.async", "next"),
            Err(ApplicationAsyncError::CapacityReached { .. })
        ));
        coordinator.forget_terminal("pending").unwrap();
        coordinator
            .submit(&runtime, &policies, "cmd.async", "next")
            .unwrap();
        assert!(matches!(
            coordinator.forget_terminal("next"),
            Err(ApplicationAsyncError::InvalidTransition { .. })
        ));
    }
}
