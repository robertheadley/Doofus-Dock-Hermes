//! Read-only normalization at the Hermes transport boundary. The native event
//! dispatcher retains ownership of delivery, approvals and generation fencing.
use doofus_core::agent::{AgentEvent, ApprovalChoice, ApprovalRequest, SessionRef, TurnOutcome};
use serde_json::Value;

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
            let success = payload.get("success").and_then(Value::as_bool)?;
            AgentEvent::ToolFinished {
                session: owner.clone(),
                call_id: payload.get("tool_id")?.as_str()?.to_owned(),
                success,
            }
        }
        "message.complete" => {
            let outcome = match payload.get("status").and_then(Value::as_str) {
                Some("error") => TurnOutcome::Failed,
                Some("cancelled" | "canceled") => TurnOutcome::Cancelled,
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
            let choices: Vec<_> = payload
                .get("choices")?
                .as_array()?
                .iter()
                .filter_map(|choice| match choice.as_str()? {
                    "once" => Some(ApprovalChoice::Once),
                    "session" => Some(ApprovalChoice::Session),
                    "always" => Some(ApprovalChoice::Persistent),
                    "deny" => Some(ApprovalChoice::Deny),
                    _ => None,
                })
                .collect();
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
