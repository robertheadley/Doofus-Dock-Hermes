//! Read-only normalization at the Hermes transport boundary. The native event
//! dispatcher retains ownership of delivery, approvals and generation fencing.
use doofus_core::agent::{AgentEvent, ApprovalChoice, ApprovalRequest, SessionRef, TurnOutcome};
use serde_json::Value;

/// Translate only choices supported by the Hermes protocol.
pub fn approval_choices(payload: &Value, allow_permanent: bool) -> Vec<ApprovalChoice> {
    payload
        .get("choices")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|choice| match choice.as_str()? {
            "once" => Some(ApprovalChoice::Once),
            "session" => Some(ApprovalChoice::Session),
            "always" if allow_permanent => Some(ApprovalChoice::Persistent),
            "deny" => Some(ApprovalChoice::Deny),
            _ => None,
        })
        .collect()
}

/// Wire names are confined to the adapter.
pub fn approval_choice_wire(choice: &ApprovalChoice) -> Option<&'static str> {
    match choice {
        ApprovalChoice::Once => Some("once"),
        ApprovalChoice::Session => Some("session"),
        ApprovalChoice::Persistent => Some("always"),
        ApprovalChoice::Deny => Some("deny"),
        ApprovalChoice::Workspace => None,
    }
}

/// A missing tool verdict stays unknown. Conflicting explicit verdicts fail closed.
fn tool_outcome(payload: &Value) -> Option<bool> {
    let result = payload.get("result");
    let mut verdicts = Vec::new();
    for record in [Some(payload), result].into_iter().flatten() {
        for field in ["success", "ok"] {
            if let Some(value) = record.get(field).and_then(Value::as_bool) {
                verdicts.push(value);
            }
        }
        for field in ["exit_code", "exitCode"] {
            if let Some(value) = record.get(field).and_then(Value::as_i64) {
                verdicts.push(value == 0);
            }
        }
        if let Some(status) = record.get("status").and_then(Value::as_str) {
            match status.to_ascii_lowercase().as_str() {
                "error" | "failed" | "failure" | "fatal" | "exception" => verdicts.push(false),
                "success" | "succeeded" => verdicts.push(true),
                _ => {}
            }
        }
        if record.get("error").is_some_and(|error| match error {
            Value::Null => false,
            Value::Bool(value) => *value,
            Value::String(value) => !value.trim().is_empty(),
            Value::Array(value) => !value.is_empty(),
            Value::Object(value) => !value.is_empty(),
            _ => true,
        }) {
            verdicts.push(false);
        }
    }
    if verdicts.contains(&false) {
        Some(false)
    } else if verdicts.contains(&true) {
        Some(true)
    } else {
        None
    }
}

/// Transport metadata remains attached until the owner processes the event.
#[derive(Debug, PartialEq, Eq)]
pub struct NormalizedEvent {
    pub event: AgentEvent,
    pub execution_generation: Option<u64>,
}

/// Reject ambiguous ownership. An absent profile is accepted only for the
/// explicitly selected default profile. An absent connection never matches a tag.
pub fn normalize(
    event: &Value,
    connection: Option<&str>,
    owner: &SessionRef,
) -> Option<NormalizedEvent> {
    if connection != owner.owner.connection_id()
        || event.get("session_id").and_then(Value::as_str) != Some(owner.session_id.as_str())
        || owner.owner.session_identity_key(&owner.session_id).is_err()
    {
        return None;
    }
    let payload = event.get("payload")?;
    let profile = event
        .get("profile")
        .or_else(|| payload.get("profile"))
        .and_then(Value::as_str)
        .unwrap_or("default");
    if profile != owner.owner.profile() {
        return None;
    }
    let generation = event
        .get("execution_generation")
        .or_else(|| payload.get("execution_generation"))
        .and_then(Value::as_u64);
    let normalized = match event.get("type")?.as_str()? {
        "message.delta" => AgentEvent::TextDelta {
            session: owner.clone(),
            text: payload.get("text")?.as_str()?.to_owned(),
        },
        "tool.start" => AgentEvent::ToolStarted {
            session: owner.clone(),
            call_id: payload.get("tool_id")?.as_str()?.to_owned(),
            name: payload.get("name")?.as_str()?.to_owned(),
        },
        "tool.complete" => {
            let success = tool_outcome(payload);
            AgentEvent::ToolFinished {
                session: owner.clone(),
                call_id: payload.get("tool_id")?.as_str()?.to_owned(),
                success,
            }
        }
        "message.complete" => {
            let outcome = match payload.get("status").and_then(Value::as_str) {
                Some("error") => TurnOutcome::Failed,
                Some("cancelled" | "canceled" | "interrupted") => TurnOutcome::Cancelled,
                Some("complete" | "completed" | "success") => TurnOutcome::Completed,
                _ => TurnOutcome::Unknown,
            };
            AgentEvent::TurnFinished {
                session: owner.clone(),
                outcome,
            }
        }
        "approval.request" => {
            generation?;
            let id = payload
                .get("prompt_id")
                .or_else(|| payload.get("request_id"))?
                .as_str()?;
            if id.is_empty() {
                return None;
            }
            let allow_permanent =
                payload.get("allow_permanent").and_then(Value::as_bool) != Some(false);
            let choices = approval_choices(payload, allow_permanent);
            if choices.is_empty() {
                return None;
            }
            AgentEvent::ApprovalRequested {
                request: ApprovalRequest {
                    session: owner.clone(),
                    request_id: id.into(),
                    description: payload
                        .get("description")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    choices,
                },
            }
        }
        _ => return None,
    };
    Some(NormalizedEvent {
        event: normalized,
        execution_generation: generation,
    })
}

/// Translate the active transcript's existing status labels at the adapter boundary.
/// Legacy frames without owner metadata retain their previous display behavior.
pub fn activity_status(
    event: &Value,
    connection: Option<&str>,
    session_id: &str,
    profile: Option<&str>,
) -> Option<String> {
    let owner = doofus_core::session_owner::SessionOwnerIdentity::new(connection, profile).ok()?;
    let session = SessionRef {
        owner,
        session_id: session_id.to_owned(),
    };
    if let Some(normalized) = normalize(event, connection, &session) {
        match normalized.event {
            AgentEvent::ToolStarted { name, .. } => return Some(format!("Running {name}…")),
            AgentEvent::TurnFinished { outcome, .. } => {
                return Some(if outcome == TurnOutcome::Failed {
                    "Hermes turn failed".into()
                } else {
                    "Hermes response complete".into()
                });
            }
            _ => {}
        }
    }
    match event.get("type").and_then(Value::as_str)? {
        "tool.start" => Some(format!(
            "Running {}…",
            event["payload"]["name"].as_str().unwrap_or("tool")
        )),
        "message.start" => Some("Hermes is thinking…".into()),
        "message.complete" => Some(if event["payload"]["status"] == "error" {
            "Hermes turn failed".into()
        } else {
            "Hermes response complete".into()
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofus_core::session_owner::SessionOwnerIdentity;
    use serde_json::json;
    fn owner() -> SessionRef {
        SessionRef {
            owner: SessionOwnerIdentity::new(Some("connection"), Some("work")).unwrap(),
            session_id: "session".into(),
        }
    }
    #[test]
    fn approval_requires_exact_owner_generation_and_offered_choices() {
        let event = json!({"type":"approval.request","session_id":"session","profile":"work","execution_generation":7,
            "payload":{"prompt_id":"p","choices":["once","deny","unknown"],"description":"Run tests"}});
        assert!(normalize(&event, Some("other"), &owner()).is_none());
        let normalized = normalize(&event, Some("connection"), &owner()).unwrap();
        assert_eq!(normalized.execution_generation, Some(7));
        let AgentEvent::ApprovalRequested { request } = normalized.event else {
            panic!("expected approval")
        };
        assert_eq!(
            request.choices,
            [ApprovalChoice::Once, ApprovalChoice::Deny]
        );
        let mut stale = event;
        stale
            .as_object_mut()
            .unwrap()
            .remove("execution_generation");
        assert!(normalize(&stale, Some("connection"), &owner()).is_none());
    }
    #[test]
    fn real_tool_payloads_preserve_unknown_and_conflicting_outcomes() {
        let event = |payload| json!({"type":"tool.complete","session_id":"session","profile":"work","payload":payload});
        for (payload, expected) in [
            (json!({"tool_id":"t","result":"plain output"}), None),
            (json!({"tool_id":"t","result":{"exit_code":0}}), Some(true)),
            (json!({"tool_id":"t","result":{"exit_code":2}}), Some(false)),
            (
                json!({"tool_id":"t","success":true,"result":{"error":"denied"}}),
                Some(false),
            ),
            (json!({"tool_id":"t","result":{"ok":false}}), Some(false)),
        ] {
            let normalized = normalize(&event(payload), Some("connection"), &owner()).unwrap();
            let AgentEvent::ToolFinished { success, .. } = normalized.event else {
                panic!("expected tool completion")
            };
            assert_eq!(success, expected);
        }
    }

    #[test]
    fn interrupted_turn_and_restricted_approval_are_preserved() {
        let event = json!({"type":"message.complete","session_id":"session","profile":"work","payload":{"status":"interrupted"}});
        assert!(matches!(
            normalize(&event, Some("connection"), &owner())
                .unwrap()
                .event,
            AgentEvent::TurnFinished {
                outcome: TurnOutcome::Cancelled,
                ..
            }
        ));
        let payload = json!({"choices":["once","always","deny","unknown"]});
        let choices = approval_choices(&payload, false);
        assert_eq!(choices, [ApprovalChoice::Once, ApprovalChoice::Deny]);
        assert_eq!(
            approval_choice_wire(&ApprovalChoice::Persistent),
            Some("always")
        );
        assert_eq!(approval_choice_wire(&ApprovalChoice::Workspace), None);
    }

    #[test]
    fn active_status_uses_normalized_events_and_preserves_legacy_frames() {
        let event = json!({"type":"tool.start","session_id":"session","profile":"work",
            "payload":{"tool_id":"t","name":"read"}});
        assert_eq!(
            activity_status(&event, Some("connection"), "session", Some("work")).as_deref(),
            Some("Running read…")
        );
        let legacy = json!({"type":"message.start","payload":{}});
        assert_eq!(
            activity_status(&legacy, None, "session", None).as_deref(),
            Some("Hermes is thinking…")
        );
    }

    #[test]
    fn stream_events_never_cross_profiles_or_sessions() {
        let mut event = json!({"type":"message.delta","session_id":"session","profile":"work","payload":{"text":"hello"}});
        assert!(matches!(
            normalize(&event, Some("connection"), &owner())
                .unwrap()
                .event,
            AgentEvent::TextDelta { .. }
        ));
        event["profile"] = json!("other");
        assert!(normalize(&event, Some("connection"), &owner()).is_none());
        event["profile"] = json!("work");
        event["session_id"] = json!("other");
        assert!(normalize(&event, Some("connection"), &owner()).is_none());
    }
}
