//! Universal agent contracts. Adapters own wire formats and process supervision.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    Hermes,
    Codex,
    Antigravity,
    Other(String),
}

/// Harness identity and inference identity are independent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterIdentity {
    pub harness: BackendKind,
    pub adapter_version: String,
    pub protocol_tier: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelIdentity {
    pub provider: String,
    pub model_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionRef {
    pub owner: crate::session_owner::SessionOwnerIdentity,
    pub session_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub session: SessionRef,
    pub request_id: String,
    pub description: String,
    pub choices: Vec<ApprovalChoice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalChoice {
    Once,
    Session,
    Workspace,
    Persistent,
    Deny,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalDecision {
    pub request_id: String,
    pub choice: ApprovalChoice,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AgentEvent {
    TextDelta {
        session: SessionRef,
        text: String,
    },
    ToolStarted {
        session: SessionRef,
        call_id: String,
        name: String,
    },
    ToolFinished {
        session: SessionRef,
        call_id: String,
        /// None means the adapter received no explicit outcome.
        success: Option<bool>,
    },
    ApprovalRequested {
        request: ApprovalRequest,
    },
    TurnFinished {
        session: SessionRef,
        outcome: TurnOutcome,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnOutcome {
    Completed,
    Failed,
    Cancelled,
    Unknown,
}

/// Transport-neutral interface. Implementations must preserve ownership and
/// reject decisions that do not match an outstanding request and its choices.
pub trait AgentSession {
    type Error;
    fn identity(&self) -> &AdapterIdentity;
    fn submit(&mut self, session: &SessionRef, prompt: &str) -> Result<(), Self::Error>;
    fn next_event(&mut self) -> Result<Option<AgentEvent>, Self::Error>;
    fn decide(&mut self, decision: &ApprovalDecision) -> Result<(), Self::Error>;
    fn cancel(&mut self, session: &SessionRef) -> Result<(), Self::Error>;
}

impl ApprovalRequest {
    pub fn accepts(&self, decision: &ApprovalDecision) -> bool {
        self.request_id == decision.request_id && self.choices.contains(&decision.choice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decisions_require_an_offered_choice_and_matching_request() {
        let request = ApprovalRequest {
            session: SessionRef {
                owner: crate::session_owner::SessionOwnerIdentity::new(
                    Some("owner"),
                    Some("default"),
                )
                .unwrap(),
                session_id: "s".into(),
            },
            request_id: "r".into(),
            description: "Run tests".into(),
            choices: vec![ApprovalChoice::Once, ApprovalChoice::Deny],
        };
        assert!(request.accepts(&ApprovalDecision {
            request_id: "r".into(),
            choice: ApprovalChoice::Once
        }));
        assert!(!request.accepts(&ApprovalDecision {
            request_id: "other".into(),
            choice: ApprovalChoice::Once
        }));
        assert!(!request.accepts(&ApprovalDecision {
            request_id: "r".into(),
            choice: ApprovalChoice::Workspace
        }));
    }

    #[test]
    fn event_round_trip_keeps_harness_and_model_distinct() {
        let adapter = AdapterIdentity {
            harness: BackendKind::Hermes,
            adapter_version: "1".into(),
            protocol_tier: "stdio".into(),
        };
        let model = ModelIdentity {
            provider: "example".into(),
            model_id: "model-x".into(),
        };
        let encoded = serde_json::to_value((&adapter, &model)).unwrap();
        assert_eq!(encoded[0]["harness"], "hermes");
        assert_eq!(encoded[1]["model_id"], "model-x");
        let event = AgentEvent::TextDelta {
            session: SessionRef {
                owner: crate::session_owner::SessionOwnerIdentity::new(
                    Some("owner"),
                    Some("default"),
                )
                .unwrap(),
                session_id: "s".into(),
            },
            text: "hello".into(),
        };
        assert_eq!(
            serde_json::from_value::<AgentEvent>(serde_json::to_value(&event).unwrap()).unwrap(),
            event
        );
    }
}
