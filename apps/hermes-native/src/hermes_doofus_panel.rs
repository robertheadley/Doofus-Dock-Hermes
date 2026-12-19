//! Explicitly connected task view for the Hermes-Doofus bridge.
//! The bridge retains task, plan and audit authority. No credentials are persisted.

use crate::hermes_doofus_client::{Client, Mutation, Receipt, TaskRow, TaskSnapshot};
use egui::{CollapsingHeader, Ui};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};
use zeroize::{Zeroize, Zeroizing};

enum ResultData {
    Tasks(Vec<TaskRow>),
    Snapshot(TaskSnapshot),
    Mutation(Receipt),
}

#[derive(Default)]
struct TaskForm {
    root: String,
    request: String,
    correction: String,
    abandon_confirm: bool,
    reviewing: Option<Mutation>,
    reviewed_plan: Option<(
        String,
        Option<u64>,
        Option<String>,
        Vec<crate::hermes_doofus_client::Requirement>,
    )>,
    // A missing transport receipt leaves the outcome unknown. Retain the
    // exact command and identity until the operator retries or abandons it.
    unresolved: Option<(Mutation, String)>,
    notice: Option<String>,
}

#[derive(Default)]
pub(crate) struct TaskPanel {
    endpoint: String,
    scope: String,
    credential: Zeroizing<String>,
    tasks: Vec<TaskRow>,
    selected: Option<String>,
    task_id_draft: String,
    refresh_at: Option<Instant>,
    loading_list: bool,
    snapshot: Option<TaskSnapshot>,
    pending: Option<Receiver<Result<ResultData, String>>>,
    error: Option<String>,
    connected: bool,
    form: TaskForm,
}

impl TaskPanel {
    fn reviewable(task: &TaskSnapshot) -> bool {
        task.plan_revision.is_some()
            && task.plan_review_issues.is_empty()
            && task.plan_details.is_some()
            && !task.steps.is_empty()
            && task
                .plan_schedule
                .as_ref()
                .is_some_and(|schedule| schedule["ok"] == true)
    }
    pub(crate) fn snapshot(&self) -> Option<&TaskSnapshot> {
        self.snapshot.as_ref()
    }

    fn disconnect(&mut self) {
        self.pending = None;
        self.credential.zeroize();
        self.tasks.clear();
        self.selected = None;
        self.snapshot = None;
        self.error = None;
        self.connected = false;
        self.refresh_at = None;
        self.task_id_draft.clear();
        self.form = TaskForm::default();
    }

    fn start(&mut self, task: Option<String>, keep_snapshot: bool) {
        if self.pending.is_some() {
            return;
        }
        let client = match Client::new(&self.endpoint, &self.scope, self.credential.clone()) {
            Ok(client) => client,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        self.refresh_at = None;
        if task != self.selected {
            self.form.correction.clear();
            self.form.reviewing = None;
            self.form.reviewed_plan = None;
        }
        self.selected = task.clone();
        self.loading_list = task.is_none();
        if task.is_some() {
            if !keep_snapshot {
                self.snapshot = None;
            }
        } else {
            self.snapshot = None;
            self.selected = None;
            self.tasks.clear();
        }
        self.error = None;
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        std::thread::spawn(move || {
            let result = match task {
                Some(id) => client.snapshot(&id).map(ResultData::Snapshot),
                None => client.list().map(ResultData::Tasks),
            };
            let _ = sender.send(result);
        });
    }

    fn send_mutation(&mut self, mutation: Mutation, command: String) {
        if self.pending.is_some() {
            return;
        }
        let client = match Client::new(&self.endpoint, &self.scope, self.credential.clone()) {
            Ok(client) => client,
            Err(error) => {
                self.error = Some(error);
                return;
            }
        };
        self.refresh_at = None;
        self.form.unresolved = Some((mutation.clone(), command.clone()));
        self.form.abandon_confirm = false;
        self.form.notice = None;
        self.error = None;
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        std::thread::spawn(move || {
            let _ = sender.send(client.mutate(&mutation, &command).map(ResultData::Mutation));
        });
    }

    fn begin_review(&mut self, mutation: Mutation) {
        match Client::validate_mutation(&mutation) {
            Ok(()) => {
                self.form.reviewed_plan = self.snapshot.as_ref().map(|s| {
                    (
                        s.task_id.clone(),
                        s.plan_revision,
                        s.plan_details.clone(),
                        s.requirements.clone(),
                    )
                });
                self.form.reviewing = Some(mutation);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn poll(&mut self) {
        let Some(receiver) = self.pending.as_ref() else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(ResultData::Tasks(tasks))) => {
                self.pending = None;
                self.tasks = tasks;
                self.connected = true;
            }
            Ok(Ok(ResultData::Snapshot(snapshot))) => {
                self.pending = None;
                self.snapshot = Some(snapshot);
                self.refresh_at = Some(Instant::now() + Duration::from_secs(15));
            }
            Ok(Ok(ResultData::Mutation(receipt))) => {
                self.pending = None;
                self.form.unresolved = None;
                self.form.abandon_confirm = false;
                self.form.reviewing = None;
                self.snapshot = None;
                if receipt.ok {
                    self.form.notice = Some(format!(
                        "Service accepted the command · task {} · run {} · plan {}",
                        receipt.task_id.as_deref().unwrap_or("none"),
                        receipt.run_id.as_deref().unwrap_or("none"),
                        receipt.plan_id.as_deref().unwrap_or("none")
                    ));
                    if let Some(task) = receipt.task_id {
                        self.start(Some(task), false);
                    } else {
                        self.start(None, false);
                    }
                } else {
                    self.form.notice = Some(format!(
                        "Service refused or partially completed the command · {} · task {} · run {}",
                        receipt.failure_code.as_deref().unwrap_or("request_refused"),
                        receipt.task_id.as_deref().unwrap_or("none"),
                        receipt.run_id.as_deref().unwrap_or("none")
                    ));
                    if let Some(task) = receipt.task_id.or_else(|| self.selected.clone()) {
                        self.start(Some(task), false);
                    }
                }
            }
            Ok(Err(error)) => {
                self.pending = None;
                self.snapshot = None;
                self.refresh_at = None;
                if self.loading_list {
                    self.connected = false;
                }
                self.error = Some(error);
            }
            Err(TryRecvError::Disconnected) => {
                self.pending = None;
                self.snapshot = None;
                self.refresh_at = None;
                if self.loading_list {
                    self.connected = false;
                }
                self.error = Some("Hermes-Doofus request worker stopped".into());
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn show_actions(&mut self, ui: &mut Ui) {
        CollapsingHeader::new("Task and plan actions")
            .id_salt("hermes-doofus-actions")
            .show(ui, |ui| {
                let busy = self.pending.is_some()
                    || self.form.unresolved.is_some()
                    || self.form.reviewing.is_some();
                let root_label = ui.label("Absolute local project root");
                ui.add_enabled(!busy, egui::TextEdit::singleline(&mut self.form.root)).labelled_by(root_label.id);
                let request_label = ui.label("Complete task request");
                ui.add_enabled(
                    !busy,
                    egui::TextEdit::multiline(&mut self.form.request).desired_rows(3),
                ).labelled_by(request_label.id);
                if ui
                    .add_enabled(
                        !busy && !self.form.request.trim().is_empty(),
                        egui::Button::new("Review task submission"),
                    )
                    .clicked()
                {
                    self.begin_review(Mutation::Submit {
                        root: self.form.root.clone(),
                        request: self.form.request.clone(),
                    });
                }
                if let Some(task) = self.snapshot.as_ref() {
                    let id = task.task_id.clone();
                    let plan = task.plan_id.clone();
                    let accepted = task.plan_accepted;
                    let reviewable = Self::reviewable(task);
                    if plan.is_none() && !task.plan_pending {
                        let label = if task.plan_error.is_some() {
                            "Review plan creation retry"
                        } else {
                            "Review plan creation"
                        };
                        if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                            self.begin_review(Mutation::CreatePlan {
                                task: id.clone(), revision_feedback: None,
                            });
                        }
                    }
                    if let Some(plan) = plan {
                        let correction_label = ui.label("Requested correction and reason");
                        ui.add_enabled(!busy, egui::TextEdit::multiline(&mut self.form.correction).desired_rows(2)).labelled_by(correction_label.id);
                        if ui.add_enabled(
                            !busy && !self.form.correction.trim().is_empty(),
                            egui::Button::new("Review plan correction"),
                        ).clicked() {
                            self.begin_review(Mutation::CreatePlan {
                                task: id.clone(), revision_feedback: Some(self.form.correction.clone()),
                            });
                        }
                        if ui
                            .add_enabled(
                                !busy && reviewable && accepted == Some(false),
                                egui::Button::new("Review plan acceptance"),
                            )
                            .clicked()
                        {
                            self.begin_review(Mutation::AcceptPlan {
                                task: id.clone(),
                                plan: plan.clone(),
                            });
                        }
                        if ui
                            .add_enabled(
                                !busy && reviewable && accepted == Some(true),
                                egui::Button::new("Review plan execution"),
                            )
                            .clicked()
                        {
                            self.begin_review(Mutation::ExecutePlan { task: id, plan });
                        }
                    }
                }
                if let Some(review) = self.form.reviewing.clone() {
                    ui.group(|ui| {
                        ui.strong("Review service action");
                        let current = match &review {
                            Mutation::Submit { root, request } => {
                                ui.label(format!("Submit new task in {root}"));
                                ui.label(request);
                                true
                            }
                            Mutation::CreatePlan { task, revision_feedback } => {
                                ui.label(format!("Request a plan for {task}"));
                                if let Some(feedback) = revision_feedback {
                                    ui.label("Requested correction");
                                    ui.label(feedback);
                                }
                                self.snapshot.as_ref().is_some_and(|s| {
                                    &s.task_id == task && self.form.reviewed_plan.as_ref()
                                        == Some(&(s.task_id.clone(), s.plan_revision, s.plan_details.clone(), s.requirements.clone()))
                                })
                            }
                            Mutation::AcceptPlan { task, plan }
                            | Mutation::ExecutePlan { task, plan } => {
                                let accepting = matches!(review, Mutation::AcceptPlan { .. });
                                ui.label(format!(
                                    "{} plan {plan} for {task}",
                                    if accepting { "Accept" } else { "Execute" }
                                ));
                                if let Some((_, revision, details, _)) = &self.form.reviewed_plan {
                                    ui.label(format!(
                                        "Reviewed revision · {}",
                                        revision.map_or_else(
                                            || "unavailable".into(),
                                            |n| n.to_string()
                                        )
                                    ));
                                    if let Some(details) = details {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(details).monospace(),
                                            )
                                            .wrap(),
                                        );
                                    }
                                }
                                self.snapshot.as_ref().is_some_and(|s| {
                                    &s.task_id == task
                                        && s.plan_id.as_ref() == Some(plan)
                                        && s.plan_accepted == Some(!accepting)
                                        && Self::reviewable(s)
                                        && self.form.reviewed_plan.as_ref()
                                            == Some(&(
                                                s.task_id.clone(),
                                                s.plan_revision,
                                                s.plan_details.clone(),
                                                s.requirements.clone(),
                                            ))
                                })
                            }
                        };
                        if !current {
                            ui.colored_label(
                                egui::Color32::YELLOW,
                                "The selected task or plan changed. Cancel and review again.",
                            );
                        }
                        if ui
                            .add_enabled(
                                current && self.pending.is_none(),
                                egui::Button::new("Confirm service action"),
                            )
                            .clicked()
                        {
                            match crate::hermes_doofus_client::request_id() {
                                Ok(command) => {
                                    self.form.reviewing = None;
                                    self.send_mutation(review, command);
                                }
                                Err(error) => self.error = Some(error),
                            }
                        }
                        if ui.button("Cancel service action").clicked() {
                            self.form.reviewing = None;
                        }
                    });
                }
                if let Some((mutation, command)) = self.form.unresolved.clone() {
                    ui.colored_label(
                        egui::Color32::YELLOW,
                        "Command outcome pending or unknown. Retry uses the same command identity.",
                    );
                    ui.label(format!("Command ID · {command}"));
                    if ui
                        .add_enabled(
                            self.pending.is_none(),
                            egui::Button::new("Retry same command"),
                        )
                        .clicked()
                    {
                        self.send_mutation(mutation, command.clone());
                    }
                    if self.form.abandon_confirm {
                        ui.colored_label(egui::Color32::YELLOW,
                            "The service may already have executed this command. Inspect the task and command ID before submitting another action.");
                        if ui.add_enabled(self.pending.is_none(), egui::Button::new("Confirm abandon local retry")).clicked() {
                            self.form.unresolved = None;
                            self.form.abandon_confirm = false;
                            self.form.notice = Some(format!("Local retry abandoned for {command}. Verify the service state before retrying."));
                            if let Some(id) = self.selected.clone() {
                                self.start(Some(id), false);
                            }
                        }
                        if ui.button("Keep retry available").clicked() {
                            self.form.abandon_confirm = false;
                        }
                    } else if ui.add_enabled(self.pending.is_none(), egui::Button::new("Abandon local retry")).clicked() {
                        self.form.abandon_confirm = true;
                    }
                }
                if let Some(notice) = &self.form.notice {
                    ui.label(notice);
                }
            });
    }

    pub(crate) fn show(&mut self, ui: &mut Ui) {
        self.poll();
        if self.pending.is_none() && self.connected {
            if let Some(deadline) = self.refresh_at {
                if Instant::now() >= deadline {
                    if let Some(id) = self.selected.clone() {
                        self.start(Some(id), true);
                    }
                } else {
                    ui.ctx()
                        .request_repaint_after(deadline.saturating_duration_since(Instant::now()));
                }
            }
        }
        if self.pending.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        CollapsingHeader::new("Hermes-Doofus task connection")
            .id_salt("hermes-doofus-task-connection")
            .show(ui, |ui| {
                ui.label(
                    "Connect to the authorized project scope. Credentials stay in this session.",
                );
                if self.endpoint.is_empty() {
                    self.endpoint = "http://127.0.0.1:32146/mcp".into();
                }
                let endpoint_label = ui.label("Local MCP endpoint");
                let endpoint_changed = ui
                    .add_enabled(
                        !self.connected && self.pending.is_none(),
                        egui::TextEdit::singleline(&mut self.endpoint),
                    )
                    .labelled_by(endpoint_label.id)
                    .changed();
                let scope_label = ui.label("Project scope ID");
                let scope_changed = ui
                    .add_enabled(
                        !self.connected && self.pending.is_none(),
                        egui::TextEdit::singleline(&mut self.scope),
                    )
                    .labelled_by(scope_label.id)
                    .changed();
                let credential_label = ui.label("Bridge credential (this session only)");
                let credential_changed = ui
                    .add_enabled(
                        !self.connected && self.pending.is_none(),
                        egui::TextEdit::singleline(&mut *self.credential).password(true),
                    )
                    .labelled_by(credential_label.id)
                    .changed();
                if endpoint_changed || scope_changed || credential_changed {
                    self.error = None;
                }
                if !self.connected {
                    if ui
                        .add_enabled(
                            self.pending.is_none()
                                && !self.scope.trim().is_empty()
                                && !self.credential.is_empty(),
                            egui::Button::new("Connect task reader"),
                        )
                        .clicked()
                    {
                        self.start(None, false);
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                self.pending.is_none() && self.form.unresolved.is_none(),
                                egui::Button::new("Refresh tasks"),
                            )
                            .clicked()
                        {
                            self.start(None, false);
                        }
                        if ui
                            .add_enabled(
                                self.pending.is_none() && self.form.unresolved.is_none(),
                                egui::Button::new("Disconnect task reader"),
                            )
                            .clicked()
                        {
                            self.disconnect();
                        }
                    });
                    let task_label = ui.label("Task ID");
                    ui.add(egui::TextEdit::singleline(&mut self.task_id_draft))
                        .labelled_by(task_label.id);
                    let id = self.task_id_draft.trim().to_owned();
                    if ui
                        .add_enabled(
                            self.pending.is_none()
                                && self.form.unresolved.is_none()
                                && crate::hermes_doofus_client::valid_id(&id),
                            egui::Button::new("Open task by ID"),
                        )
                        .clicked()
                    {
                        self.start(Some(id), false);
                    }
                    if !self.tasks.is_empty() {
                        let mut chosen = None;
                        egui::ScrollArea::vertical()
                            .id_salt("hermes-doofus-task-list")
                            .max_height(160.0)
                            .show(ui, |ui| {
                                for row in &self.tasks {
                                    if ui
                                        .add_enabled(
                                            self.pending.is_none()
                                                && self.form.unresolved.is_none(),
                                            egui::Button::new(format!(
                                                "{} · {} · {}",
                                                row.task_id, row.title, row.state
                                            )),
                                        )
                                        .clicked()
                                    {
                                        chosen = Some(row.task_id.clone());
                                    }
                                }
                            });
                        if let Some(id) = chosen {
                            self.start(Some(id), false);
                        }
                    } else if self.pending.is_none() {
                        ui.label("No tasks returned for this scope.");
                    }
                    if let Some(id) = self.selected.clone() {
                        if ui
                            .add_enabled(
                                self.pending.is_none() && self.form.unresolved.is_none(),
                                egui::Button::new("Refresh selected task"),
                            )
                            .clicked()
                        {
                            self.start(Some(id), false);
                        }
                    }
                }
                if self.pending.is_some() {
                    ui.spinner();
                    ui.label("Reading Hermes-Doofus…");
                }
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::YELLOW, error);
                }
            });
        if self.connected {
            self.show_actions(ui);
        }
        if let Some(task) = self.snapshot.as_ref() {
            ui.group(|ui| {
                ui.strong("Hermes-Doofus task");
                ui.label(format!("{} · {}", task.task_id, task.state));
                if let Some((done, total)) = task.progress {
                    ui.label(format!("Measured progress · {done} / {total}"));
                    ui.add(egui::ProgressBar::new(done as f32 / total as f32));
                } else {
                    ui.label("Measured progress · unavailable");
                }
                if let Some(reason) = &task.blocking_reason {
                    ui.colored_label(egui::Color32::YELLOW, format!("Blocker · {reason}"));
                }
                ui.label(format!("Service completion verdict · {}", if task.complete { "verified" } else { "open" }));
                if let Some(status) = &task.audit_status {
                    let freshness = match task.audit_stale {
                        Some(true) => "stale",
                        Some(false) => "current",
                        None => "freshness unavailable",
                    };
                    ui.label(format!("Service audit · {status} · {freshness}"));
                }
                if let Some((verified, total)) = task.evidence_progress {
                    ui.label(format!("Evidence candidates · {verified} / {total}"));
                }
                if task.review_required == Some(true) {
                    ui.label("Service requests review");
                }
                for issue in &task.plan_review_issues {
                    ui.colored_label(egui::Color32::YELLOW, issue);
                }
                if let Some(details) = &task.plan_details {
                    CollapsingHeader::new("Plan scope and validation")
                        .id_salt("hermes-doofus-plan-details").show(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(details).monospace()).wrap());
                        });
                }
                if let Some(id) = &task.plan_id {
                    ui.label(format!("Plan · {id}"));
                    if let Some(revision) = task.plan_revision {
                        ui.label(format!("Revision · {revision}"));
                    }
                    if let Some(accepted) = task.plan_accepted {
                        ui.label(if accepted { "Plan accepted" } else { "Plan awaiting acceptance" });
                    }
                } else if task.plan_pending {
                    ui.label("Plan · planning in progress");
                } else if let Some(error) = &task.plan_error {
                    ui.label(format!("Plan unavailable · {error}"));
                } else {
                    ui.label("Plan · no revision returned");
                }
                if !task.steps.is_empty() {
                    CollapsingHeader::new("Plan steps").id_salt("hermes-doofus-steps").show(ui, |ui| {
                        for step in &task.steps { ui.label(step); }
                        if let Some(schedule) = &task.plan_schedule {
                            if schedule["ok"] == true {
                                ui.label(format!("Ready steps · {}", schedule["ready"].as_array().map_or(0, Vec::len)));
                            } else if let Some(reason) = schedule["reason"].as_str() {
                                ui.colored_label(egui::Color32::YELLOW, reason);
                            }
                        }
                    });
                }
                CollapsingHeader::new(format!("Requirements · {}", task.requirements.len()))
                    .id_salt("hermes-doofus-requirements").show(ui, |ui| {
                        for req in &task.requirements {
                            ui.label(format!("{} · {}", req.req_id, req.status));
                            ui.label(&req.text);
                        }
                    });
                ui.label(format!("Evidence references returned · {}", task.evidence_count));
                ui.weak("Requirement states and completion come from the service. Test output remains separate.");
            });
        }
    }
}

#[cfg(all(test, feature = "agent-automation"))]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;

    fn snapshot() -> TaskSnapshot {
        TaskSnapshot {
            task_id: "task-1".into(),
            state: "active".into(),
            plan_id: Some("plan-1".into()),
            plan_revision: Some(1),
            plan_accepted: Some(false),
            steps: vec!["Inspect source".into()],
            requirements: Vec::new(),
            plan_error: None,
            plan_pending: false,
            plan_details: Some(r#"{"goal":"Inspect source"}"#.into()),
            plan_schedule: Some(serde_json::json!({"ok":true,"ready":["step-1"]})),
            plan_review_issues: Vec::new(),
            audit_status: None,
            audit_stale: None,
            audit_verified: None,
            evidence_progress: None,
            review_required: None,
            complete: false,
            progress: None,
            blocking_reason: None,
            evidence_count: 0,
        }
    }

    #[test]
    fn rendered_plan_review_rejects_changed_revision_and_keeps_command_unsent() {
        let panel = std::cell::RefCell::new(TaskPanel {
            connected: true,
            snapshot: Some(snapshot()),
            ..Default::default()
        });
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(900.0, 1400.0))
            .build_ui(|ui| panel.borrow_mut().show_actions(ui));
        harness.get_by_label("Task and plan actions").click();
        harness.run();
        harness.get_by_label("Review plan acceptance").click();
        harness.run();
        assert!(panel.borrow().form.reviewing.is_some());
        assert!(panel.borrow().form.unresolved.is_none());
        {
            let mut panel = panel.borrow_mut();
            let task = panel.snapshot.as_mut().unwrap();
            task.plan_revision = Some(2);
            task.plan_details = Some(r#"{"goal":"Changed scope"}"#.into());
        }
        harness.run();
        assert!(
            harness
                .query_by_label("The selected task or plan changed. Cancel and review again.")
                .is_some()
        );
        harness.get_by_label("Confirm service action").click();
        harness.run();
        assert!(panel.borrow().form.unresolved.is_none());
        harness.get_by_label("Cancel service action").click();
        harness.run();
        assert!(panel.borrow().form.reviewing.is_none());
    }

    #[test]
    fn failed_plan_read_allows_reviewing_a_new_creation_request() {
        let mut task = snapshot();
        task.plan_id = None;
        task.plan_error = Some("Hermes-Doofus refused the read (state_unavailable)".into());
        let panel = std::cell::RefCell::new(TaskPanel {
            connected: true,
            snapshot: Some(task),
            ..Default::default()
        });
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(900.0, 1400.0))
            .build_ui(|ui| panel.borrow_mut().show_actions(ui));
        harness.get_by_label("Task and plan actions").click();
        harness.run();
        harness.get_by_label("Review plan creation retry").click();
        harness.run();
        assert!(matches!(
            panel.borrow().form.reviewing,
            Some(Mutation::CreatePlan { .. })
        ));
        assert!(panel.borrow().form.unresolved.is_none());
    }

    #[test]
    fn incomplete_plan_cannot_be_accepted_or_executed() {
        let mut task = snapshot();
        task.plan_review_issues
            .push("uncovered mandatory requirement: REQ-001".into());
        let panel = std::cell::RefCell::new(TaskPanel {
            connected: true,
            snapshot: Some(task),
            ..Default::default()
        });
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(900.0, 1400.0))
            .build_ui(|ui| panel.borrow_mut().show_actions(ui));
        harness.get_by_label("Task and plan actions").click();
        harness.run();
        harness.get_by_label("Review plan acceptance").click();
        harness.run();
        assert!(panel.borrow().form.reviewing.is_none());
        assert!(panel.borrow().form.unresolved.is_none());
    }
}
