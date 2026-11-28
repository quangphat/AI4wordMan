use serde::{Deserialize, Serialize};

use crate::base::{Entity, StateMachine};
use crate::enums::{ApprovalDecision, ApprovalState};
use crate::utils::{ids::new_id, time::now_unix_ms};

/// Provider permission request relayed to Telegram (L3 §2.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRequest {
    pub id: String,
    pub task_id: String,
    #[serde(default)]
    pub provider_request_key: Option<String>,
    state: ApprovalState,
    pub created_at: i64,
    #[serde(default)]
    pub resolved_at: Option<i64>,
    /// Telegram message carrying the Approve/Reject buttons, once delivered.
    #[serde(default)]
    pub telegram_message_id: Option<i64>,
}

impl ApprovalRequest {
    pub fn new(task_id: impl Into<String>, provider_request_key: Option<String>) -> Self {
        Self {
            id: new_id(),
            task_id: task_id.into(),
            provider_request_key,
            state: ApprovalState::Pending,
            created_at: now_unix_ms(),
            resolved_at: None,
            telegram_message_id: None,
        }
    }

    pub fn state(&self) -> ApprovalState {
        self.state
    }

    /// First action wins (L1 §5.4): returns `true` if this call resolved the
    /// request, `false` if it was already resolved (the click is a no-op).
    pub fn resolve(&mut self, decision: ApprovalDecision) -> bool {
        self.transition_to(decision.resulting_state()).is_ok()
    }

    /// Used on restart when an approval was pending at crash time (L2 §3.9).
    pub fn cancel(&mut self) -> bool {
        self.transition_to(ApprovalState::Cancelled).is_ok()
    }
}

impl Entity for ApprovalRequest {
    fn id(&self) -> &str {
        &self.id
    }

    fn created_at(&self) -> i64 {
        self.created_at
    }
}

impl StateMachine for ApprovalRequest {
    type State = ApprovalState;

    fn current_state(&self) -> ApprovalState {
        self.state
    }

    fn allows(from: ApprovalState, to: ApprovalState) -> bool {
        from == ApprovalState::Pending && to != ApprovalState::Pending
    }

    fn apply_state(&mut self, next: ApprovalState, at_unix_ms: i64) {
        self.state = next;
        self.resolved_at = Some(at_unix_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_action_wins() {
        let mut approval = ApprovalRequest::new("task", None);
        assert!(approval.resolve(ApprovalDecision::Approve));
        assert!(!approval.resolve(ApprovalDecision::Reject));
        assert!(!approval.cancel());
        assert_eq!(approval.state(), ApprovalState::Approved);
        assert!(approval.resolved_at.is_some());
    }

    #[test]
    fn cancel_pending_request() {
        let mut approval = ApprovalRequest::new("task", Some("key".into()));
        assert!(approval.cancel());
        assert!(!approval.resolve(ApprovalDecision::Approve));
        assert_eq!(approval.state(), ApprovalState::Cancelled);
    }
}
