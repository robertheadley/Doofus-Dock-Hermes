//! Scoped client for the Hermes-Doofus HTTP MCP bridge.
//!
//! The bridge owns task, plan and evidence authority. Credentials are supplied
//! explicitly for the current UI session and are never persisted or displayed.

use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;
use std::time::Duration;
use zeroize::{Zeroize, Zeroizing};

const MAX_RESPONSE: u64 = 2 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct TaskRow {
    pub task_id: String,
    pub title: String,
    pub state: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Requirement {
    pub req_id: String,
    pub text: String,
    pub status: String,
    pub obligation_kind: Option<String>,
    pub verification_applicability: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct TaskSnapshot {
    pub task_id: String,
    pub state: String,
    pub plan_id: Option<String>,
    pub plan_revision: Option<u64>,
    pub plan_accepted: Option<bool>,
    pub steps: Vec<String>,
    pub requirements: Vec<Requirement>,
    pub plan_error: Option<String>,
    pub plan_pending: bool,
    pub plan_details: Option<String>,
    pub plan_schedule: Option<Value>,
    pub plan_review_issues: Vec<String>,
    pub audit_status: Option<String>,
    pub audit_stale: Option<bool>,
    pub audit_verified: Option<bool>,
    pub evidence_progress: Option<(u64, u64)>,
    pub review_required: Option<bool>,
    pub complete: bool,
    pub progress: Option<(u64, u64)>,
    pub blocking_reason: Option<String>,
    pub evidence_count: usize,
}

pub(crate) fn valid_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}

// Lifecycle evidence is a candidate projection. Only the audit can verify it.
fn audit_projection(
    data: &Value,
) -> (
    Option<String>,
    Option<bool>,
    Option<bool>,
    Option<(u64, u64)>,
    Option<bool>,
) {
    let audit = &data["lifecycle"]["audit"];
    let status = audit["status"]
        .as_str()
        .filter(|s| safe_text(s, 64))
        .map(str::to_owned);
    let stale = audit["stale"].as_bool();
    let verified = audit["verified"].as_bool().filter(|v| {
        if !*v {
            return true;
        }
        let (Some(status), Some(stale)) = (status.as_ref(), stale) else {
            return false;
        };
        let projection = doofus_core::governance::AuditProjection {
            status: status.clone(),
            stale,
            verified: *v,
        };
        doofus_core::governance::inspect_final_claim(&projection)["eligible"] == true
    });
    let evidence = &data["lifecycle"]["evidence"];
    let progress = evidence["verified"]
        .as_u64()
        .zip(evidence["total"].as_u64())
        .filter(|(n, total)| *total > 0 && n <= total);
    (
        status,
        stale,
        verified,
        progress,
        data["handoff"]["review_required"].as_bool(),
    )
}

/// Use the bridge's classifications to identify obligations owed in this task.
fn plan_coverage_issues(requirements: &[Requirement], offered: &Value) -> Vec<String> {
    let mut issues = Vec::new();
    let mut current = Vec::new();
    let mut known = Vec::new();
    for requirement in requirements {
        match (
            requirement.obligation_kind.as_deref(),
            requirement.verification_applicability.as_deref(),
        ) {
            (Some("requirement"), Some("current")) => {
                current.push(requirement.req_id.clone());
                known.push(requirement.req_id.clone());
            }
            (
                Some(
                    "requirement" | "question" | "proposal" | "preference" | "future_invariant"
                    | "informational",
                ),
                Some("current" | "future" | "non_verifiable"),
            ) => known.push(requirement.req_id.clone()),
            _ => issues.push(format!(
                "Requirement {} has no recognized classification",
                requirement.req_id
            )),
        }
    }
    issues.extend(doofus_core::governance::inspect_plan_coverage(
        &current, &known, offered,
    ));
    issues
}

fn safe_text(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.len() <= max && !value.chars().any(|c|
        (c.is_control() && !matches!(c, '\t' | '\n' | '\r')) || matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

fn checked_endpoint(endpoint: &str) -> Result<String, String> {
    let url = url::Url::parse(endpoint).map_err(|_| "Invalid MCP endpoint".to_owned())?;
    let loopback = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    };
    if url.scheme() != "http"
        || !loopback
        || url.port().is_none()
        || url.path() != "/mcp"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("Use an explicit loopback HTTP address with port and /mcp".into());
    }
    Ok(url.to_string())
}

pub(crate) fn request_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Could not create MCP request identity".to_owned())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Clone)]
pub(crate) enum Mutation {
    Submit {
        root: String,
        request: String,
    },
    CreatePlan {
        task: String,
        revision_feedback: Option<String>,
    },
    AcceptPlan {
        task: String,
        plan: String,
    },
    ExecutePlan {
        task: String,
        plan: String,
    },
}

impl Mutation {
    fn wire(&self) -> Result<(&'static str, Value), String> {
        match self {
            Self::Submit { root, request } => {
                if !std::path::Path::new(root).is_absolute()
                    || root.len() > 4096
                    || root.chars().any(char::is_control)
                    || request.trim().is_empty()
                    || request.len() > 64 * 1024
                    || request.contains('\0')
                {
                    return Err(
                        "An absolute project root and a request up to 64 KiB are required".into(),
                    );
                }
                Ok((
                    "hermes_submit_task",
                    json!({"project_root":root, "request_text":request}),
                ))
            }
            Self::CreatePlan {
                task,
                revision_feedback,
            } if valid_id(task) => {
                let mut fields = json!({"task_id":task});
                if let Some(feedback) = revision_feedback {
                    if !safe_text(feedback, 12_000) {
                        return Err("Correction feedback must contain 1..=12000 safe bytes".into());
                    }
                    fields["revision_feedback"] = json!(feedback.trim());
                }
                Ok(("hermes_create_plan", fields))
            }
            Self::AcceptPlan { task, plan } if valid_id(task) && valid_id(plan) => Ok((
                "hermes_accept_plan",
                json!({"task_id":task, "plan_id":plan,
                    "reason":"Operator reviewed this exact plan in Doofus Code"}),
            )),
            Self::ExecutePlan { task, plan } if valid_id(task) && valid_id(plan) => Ok((
                "hermes_execute_plan",
                json!({"task_id":task, "plan_id":plan}),
            )),
            _ => Err("Invalid task or plan identity".into()),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Receipt {
    pub ok: bool,
    pub task_id: Option<String>,
    pub run_id: Option<String>,
    pub plan_id: Option<String>,
    pub failure_code: Option<String>,
}

pub(crate) struct Client {
    endpoint: String,
    scope: String,
    credential: Zeroizing<String>,
}

impl Client {
    pub(crate) fn new(
        endpoint: &str,
        scope: &str,
        credential: Zeroizing<String>,
    ) -> Result<Self, String> {
        let endpoint = checked_endpoint(endpoint)?;
        if !valid_id(scope)
            || credential.is_empty()
            || credential.len() > 4096
            || credential.chars().any(char::is_control)
        {
            return Err("A valid project scope and bridge credential are required".into());
        }
        Ok(Self {
            endpoint,
            scope: scope.into(),
            credential,
        })
    }

    fn call(&self, name: &str, fields: Value) -> Result<Value, String> {
        if !matches!(
            name,
            "hermes_list_projects"
                | "hermes_list_tasks"
                | "hermes_get_task"
                | "hermes_get_plan"
                | "hermes_get_progress"
                | "hermes_get_evidence"
        ) {
            return Err("Unsupported read-only MCP action".into());
        }
        let id = request_id()?;
        let envelope = self.call_envelope(name, fields, &id)?;
        if envelope["ok"] != true {
            let code = envelope["failure_code"]
                .as_str()
                .filter(|s| valid_id(s))
                .unwrap_or("request_refused");
            // The canonical service uses this code when a task has no plan yet.
            if name == "hermes_get_plan" && code == "plan_not_accepted" {
                return Ok(envelope);
            }
            return Err(format!("Hermes-Doofus refused the read ({code})"));
        }
        Ok(envelope)
    }

    fn call_envelope(&self, name: &str, fields: Value, id: &str) -> Result<Value, String> {
        let mut arguments = fields.as_object().cloned().ok_or("Invalid MCP arguments")?;
        arguments.insert("project_scope_id".into(), json!(self.scope));
        arguments.insert("command_id".into(), json!(id));
        let mut request = json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
            "params":{"name":name,"arguments":arguments}});
        request["params"]["arguments"]["credential"] = json!(self.credential.as_str());
        let body = Zeroizing::new(request.to_string());
        if let Some(Value::String(secret)) = request.pointer_mut("/params/arguments/credential") {
            secret.zeroize();
        }
        // Do not use system proxies or follow redirects with a credential.
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_secs(12)))
            .max_redirects(0)
            .build()
            .into();
        let response = agent
            .post(&self.endpoint)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send(body.as_str())
            .map_err(|_| "Hermes-Doofus bridge request failed or is unavailable".to_owned())?;
        let mut bytes = Vec::new();
        response
            .into_body()
            .into_reader()
            .take(MAX_RESPONSE + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Could not read Hermes-Doofus response".to_owned())?;
        if bytes.len() as u64 > MAX_RESPONSE {
            return Err("Hermes-Doofus response exceeds the size limit".into());
        }
        let reply: Value =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid MCP response".to_owned())?;
        if reply["jsonrpc"] != "2.0" || reply["id"] != id {
            return Err("MCP response identity mismatch".into());
        }
        let envelope = &reply["result"]["structuredContent"];
        if envelope["ok"].as_bool().is_none()
            || envelope["command_id"] != id
            || (envelope["ok"] == true && reply["result"]["isError"] == true)
        {
            return Err("Invalid MCP command receipt".into());
        }
        Ok(envelope.clone())
    }

    pub(crate) fn validate_mutation(mutation: &Mutation) -> Result<(), String> {
        mutation.wire().map(|_| ())
    }

    // The caller retains the command ID on transport failure. Retrying the same
    // command uses the same identity, letting the bridge replay its durable receipt.
    pub(crate) fn mutate(&self, mutation: &Mutation, command_id: &str) -> Result<Receipt, String> {
        if !valid_id(command_id) {
            return Err("Invalid command identity".into());
        }
        let (name, fields) = mutation.wire()?;
        let envelope = self.call_envelope(name, fields, command_id)?;
        let id = |key: &str| {
            envelope[key]
                .as_str()
                .filter(|s| valid_id(s))
                .map(str::to_owned)
        };
        Ok(Receipt {
            ok: envelope["ok"] == true,
            task_id: id("task_id"),
            run_id: id("run_id"),
            plan_id: id("plan_id"),
            failure_code: id("failure_code"),
        })
    }

    pub(crate) fn list(&self) -> Result<Vec<TaskRow>, String> {
        let projects = self.call("hermes_list_projects", json!({}))?;
        let authorized = projects["data"]["projects"].as_array().is_some_and(|rows| {
            rows.iter()
                .any(|row| row["project_scope_id"] == self.scope && row["status"] == "active")
        });
        if !authorized {
            return Err("The requested project scope was not returned as active".into());
        }
        let result = self.call("hermes_list_tasks", json!({"limit": 50}))?;
        if result["data"]["project_scope_id"] != self.scope {
            return Err("MCP task list scope mismatch".into());
        }
        let rows: Vec<TaskRow> = serde_json::from_value(result["data"]["tasks"].clone())
            .map_err(|_| "Invalid MCP task list".to_owned())?;
        if rows.len() > 50
            || rows.iter().any(|r| {
                !valid_id(&r.task_id) || !safe_text(&r.title, 512) || !safe_text(&r.state, 64)
            })
        {
            return Err("Invalid or oversized MCP task list".into());
        }
        Ok(rows)
    }

    pub(crate) fn snapshot(&self, task_id: &str) -> Result<TaskSnapshot, String> {
        if !valid_id(task_id) {
            return Err("Invalid task ID".into());
        }
        let read = |name| {
            let value = self.call(name, json!({"task_id": task_id}))?;
            if value["task_id"] != task_id
                && !(name == "hermes_get_plan"
                    && value["ok"] == false
                    && value["failure_code"] == "plan_not_accepted"
                    && value["task_id"] == "")
            {
                return Err("MCP task response identity mismatch".into());
            }
            Ok(value)
        };
        let task = read("hermes_get_task")?;
        let state = task["state"]
            .as_str()
            .filter(|s| safe_text(s, 64))
            .ok_or("Invalid task state")?
            .to_owned();
        if task["data"]["task"]["task_id"] != task_id {
            return Err("MCP task detail identity mismatch".into());
        }
        if task["complete"].as_bool().is_none() {
            return Err("Missing MCP completion verdict".into());
        }
        let requirements: Vec<Requirement> =
            serde_json::from_value(task["data"]["requirements"].clone())
                .map_err(|_| "Invalid MCP requirements".to_owned())?;
        if requirements.len() > 512
            || requirements.iter().any(|r| {
                !valid_id(&r.req_id) || !safe_text(&r.text, 4096) || !safe_text(&r.status, 64)
            })
        {
            return Err("Invalid or oversized MCP requirements".into());
        }
        let (plan, plan_error) = match read("hermes_get_plan") {
            Ok(plan) if plan["ok"] == false => (None, None),
            Ok(plan) => (Some(plan), None),
            Err(error) => (None, Some(error)),
        };
        let progress = read("hermes_get_progress")?;
        let evidence = read("hermes_get_evidence")?;
        let plan_id = plan
            .as_ref()
            .and_then(|p| p["plan_id"].as_str())
            .filter(|s| valid_id(s))
            .map(str::to_owned);
        let plan_schedule = plan.as_ref().and_then(|p| {
            let offered = &p["data"]["offered"];
            offered
                .is_object()
                .then(|| doofus_core::planning::dependency_schedule(offered, &json!([])))
        });
        let plan_review_issues = plan.as_ref().map_or_else(Vec::new, |p| {
            plan_coverage_issues(&requirements, &p["data"]["offered"])
        });
        let plan_details = plan.as_ref().and_then(|p| {
            let data = &p["data"];
            let offered = &data["offered"];
            if offered["plan_id"] != p["plan_id"]
                || offered["revision"] != data["revision"]
                || ["steps", "goal", "scope", "completion_conditions"]
                    .iter()
                    .any(|field| offered[*field] != data[*field])
                || data["revision"].as_u64().is_none()
                || !data["steps"]
                    .as_array()
                    .is_some_and(|steps| !steps.is_empty())
                || !data["goal"]
                    .as_str()
                    .is_some_and(|goal| safe_text(goal, 4096))
                || !data["scope"].is_object()
                || !data["completion_conditions"]
                    .as_array()
                    .is_some_and(|items| !items.is_empty())
            {
                return None;
            }
            serde_json::to_string_pretty(offered)
                .ok()
                .filter(|s| s.len() <= 32 * 1024 && safe_text(s, 32 * 1024))
        });
        let (audit_status, audit_stale, audit_verified, evidence_progress, review_required) =
            audit_projection(&task["data"]);
        let plan_pending = plan
            .as_ref()
            .is_some_and(|p| p["data"]["planning_pending"] == true);
        let plan_revision = plan.as_ref().and_then(|p| p["data"]["revision"].as_u64());
        let plan_accepted = plan.as_ref().and_then(|p| p["data"]["accepted"].as_bool());
        if plan
            .as_ref()
            .and_then(|p| p["data"]["steps"].as_array())
            .is_some_and(|s| s.len() > 100)
        {
            return Err("Oversized MCP plan steps".into());
        }
        let steps = plan
            .as_ref()
            .and_then(|p| p["data"]["steps"].as_array())
            .into_iter()
            .flatten()
            .take(100)
            .filter_map(|s| {
                s.as_str()
                    .or_else(|| s["intent"].as_str())
                    .or_else(|| s["title"].as_str())
                    .or_else(|| s["description"].as_str())
            })
            .filter(|s| safe_text(s, 1024))
            .map(str::to_owned)
            .collect();
        let progress_data = &progress["data"]["progress"];
        let units = if progress_data["indeterminate"] == false {
            progress_data["completed"]
                .as_u64()
                .zip(progress_data["total"].as_u64())
                .filter(|(done, total)| *total > 0 && done <= total)
        } else {
            None
        };
        let blocking_reason = progress["data"]["blocking_reason"]
            .as_str()
            .filter(|s| safe_text(s, 1024))
            .map(str::to_owned);
        let evidence_rows = evidence["data"]["evidence"]
            .as_array()
            .ok_or("Invalid MCP evidence list")?;
        if evidence_rows.len() > 200 {
            return Err("Oversized MCP evidence list".into());
        }
        let evidence_count = evidence_rows.len();
        Ok(TaskSnapshot {
            task_id: task_id.into(),
            state,
            plan_id,
            plan_revision,
            plan_accepted,
            steps,
            requirements,
            plan_error,
            plan_pending,
            plan_details,
            plan_schedule,
            plan_review_issues,
            audit_status,
            audit_stale,
            audit_verified,
            evidence_progress,
            review_required,
            complete: task["complete"] == true && audit_verified == Some(true),
            progress: units,
            blocking_reason,
            evidence_count,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Run by tools/test_hermes_doofus_bridge.py against an isolated real bridge.
    #[test]
    #[ignore = "requires the isolated Hermes-Doofus bridge fixture"]
    fn isolated_real_bridge_round_trip() {
        let endpoint = std::env::var("DOOFUS_TEST_ENDPOINT").expect("fixture endpoint");
        let scope = std::env::var("DOOFUS_TEST_SCOPE").expect("fixture scope");
        let credential =
            Zeroizing::new(std::env::var("DOOFUS_TEST_CREDENTIAL").expect("fixture credential"));
        let client =
            Client::new(&endpoint, &scope, credential).expect("valid fixture configuration");
        let tasks = client.list().expect("authorized task list");
        assert_eq!(tasks.len(), 1);
        let task = client
            .snapshot(&tasks[0].task_id)
            .expect("authorized task snapshot");
        assert_eq!(task.task_id, "fixture-task");
        assert_eq!(task.requirements.len(), 1);
        assert_eq!(task.requirements[0].req_id, "REQ-001");
        assert_eq!(task.evidence_count, 1);
        assert!(!task.complete);
        assert_eq!(task.audit_stale, Some(true));
        assert_eq!(task.audit_verified, Some(false));
        assert!(task.review_required.is_some());
        assert!(client.snapshot("other-task").is_err());
        let wrong_scope = Client::new(&endpoint, "other-scope", client.credential.clone()).unwrap();
        assert!(wrong_scope.list().is_err());
        assert_eq!(task.plan_id.as_deref(), Some("fixture-plan"));
        assert_eq!(task.plan_revision, Some(1));
        assert_eq!(task.plan_accepted, Some(true));
        assert!(
            task.plan_details
                .as_deref()
                .is_some_and(|s| s.contains("Inspect task"))
        );
        let command = request_id().unwrap();
        let mutation = Mutation::CreatePlan {
            task: "fixture-task".into(),
            revision_feedback: Some("Clarify the scoped validation".into()),
        };
        let receipt = client
            .mutate(&mutation, &command)
            .expect("policy refusal receipt");
        assert!(!receipt.ok && receipt.failure_code.is_some());
        let retry = client
            .mutate(&mutation, &command)
            .expect("same command refusal");
        assert!(!retry.ok && retry.failure_code == receipt.failure_code);
        assert!(
            Client::validate_mutation(&Mutation::ExecutePlan {
                task: "fixture-task".into(),
                plan: "../other".into()
            })
            .is_err()
        );
    }

    #[test]
    fn plan_review_requires_classified_current_obligations() {
        let row = |id: &str, kind: Option<&str>, applicability: Option<&str>| Requirement {
            req_id: id.into(),
            text: "Requirement".into(),
            status: "captured".into(),
            obligation_kind: kind.map(str::to_owned),
            verification_applicability: applicability.map(str::to_owned),
        };
        let rows = [
            row("R1", Some("requirement"), Some("current")),
            row("Q1", Some("question"), Some("non_verifiable")),
        ];
        let plan = json!({"steps":[{"requirements":["R1"]}]});
        assert!(plan_coverage_issues(&rows, &plan).is_empty());
        let issues = plan_coverage_issues(&rows, &json!({"steps":[{"requirements":["Q1"]}]}));
        assert!(
            issues
                .iter()
                .any(|s| s.contains("uncovered mandatory requirement: R1"))
        );
        assert!(!plan_coverage_issues(&[row("R1", None, None)], &plan).is_empty());
    }

    #[test]
    fn audit_projection_respects_freshness_and_separates_candidate_evidence() {
        let mut data = json!({"lifecycle": {
            "audit": {"status":"verified","stale":false,"verified":true},
            "evidence": {"verified":3,"total":4}
        }, "handoff":{"review_required":true}});
        let (status, stale, verified, progress, review) = audit_projection(&data);
        assert_eq!(status.as_deref(), Some("verified"));
        assert_eq!(
            (stale, verified, progress, review),
            (Some(false), Some(true), Some((3, 4)), Some(true))
        );
        data["lifecycle"]["audit"]["stale"] = json!(true);
        data["lifecycle"]["evidence"]["verified"] = json!(5);
        let (_, stale, verified, progress, _) = audit_projection(&data);
        assert_eq!((stale, verified, progress), (Some(true), None, None));
        data["lifecycle"]["audit"] = json!({"status":"partial","stale":false,"verified":true});
        assert_eq!(audit_projection(&data).2, None);
        assert_eq!(audit_projection(&json!({})), (None, None, None, None, None));
    }

    #[test]
    fn endpoint_and_identity_are_strictly_scoped() {
        assert!(checked_endpoint("http://127.0.0.1:32146/mcp").is_ok());
        assert!(checked_endpoint("http://[::1]:32146/mcp").is_ok());
        for url in [
            "http://localhost:32146/mcp",
            "http://example.com:32146/mcp",
            "http://127.0.0.1:32146/mcp?token=x",
            "http://user@127.0.0.1:32146/mcp",
            "https://127.0.0.1:32146/mcp",
            "http://127.0.0.1:32146/other",
        ] {
            assert!(checked_endpoint(url).is_err(), "{url}");
        }
        let correction = Mutation::CreatePlan {
            task: "task-1".into(),
            revision_feedback: Some("Clarify validation".into()),
        };
        let (name, fields) = correction.wire().unwrap();
        assert_eq!(name, "hermes_create_plan");
        assert_eq!(fields["revision_feedback"], "Clarify validation");
        assert!(
            Mutation::CreatePlan {
                task: "task-1".into(),
                revision_feedback: Some(" ".into()),
            }
            .wire()
            .is_err()
        );
        assert!(!valid_id("../other"));
        assert!(valid_id("task_123-abc"));
    }
}
