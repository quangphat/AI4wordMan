use serde::{Deserialize, Serialize};

use crate::base::{Entity, StateMachine};
use crate::enums::{ProviderType, TaskState};
use crate::utils::{ids::new_id, time::now_unix_ms};

/// One unit of work submitted to a Provider chat (L3 §2.3).
///
/// Prompt and AI response are deliberately NOT part of this struct: Task
/// metadata is persisted to disk and must not contain them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub workspace_id: String,
    pub provider: ProviderType,
    /// Captured by automation once the Session is created.
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub vscode_process_id: Option<u32>,
    #[serde(default)]
    pub window_id: Option<String>,
    state: TaskState,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub prompt_message_id: Option<i64>,
    #[serde(default)]
    pub approval_id: Option<String>,
    /// Diagnostic UI state only, never prompt/response content.
    #[serde(default)]
    pub last_observed_state: Option<String>,
}

impl Task {
    pub fn new(
        workspace_id: impl Into<String>,
        provider: ProviderType,
        prompt_message_id: Option<i64>,
    ) -> Self {
        let now = now_unix_ms();
        Self {
            id: new_id(),
            workspace_id: workspace_id.into(),
            provider,
            session_id: None,
            vscode_process_id: None,
            window_id: None,
            state: TaskState::Created,
            created_at: now,
            updated_at: now,
            prompt_message_id,
            approval_id: None,
            last_observed_state: None,
        }
    }

    pub fn state(&self) -> TaskState {
        self.state
    }
}

impl Entity for Task {
    fn id(&self) -> &str {
        &self.id
    }

    fn created_at(&self) -> i64 {
        self.created_at
    }
}

impl StateMachine for Task {
    type State = TaskState;

    fn current_state(&self) -> TaskState {
        self.state
    }

    /// Transition table from L2 §8. Any non-terminal state may move to
    /// `Failed` because Session/Window/process closure, UI errors and crash
    /// recovery can happen at any point of the lifecycle (L2 §9).
    fn allows(from: TaskState, to: TaskState) -> bool {
        use TaskState::*;
        if from.is_terminal() {
            return false;
        }
        if to == Failed {
            return true;
        }
        matches!(
            (from, to),
            (Created, Resolving)
                | (Resolving, Preparing)
                | (Preparing, Submitted)
                | (Submitted, Running)
                | (Running, AwaitingApproval)
                | (AwaitingApproval, Running)
                | (Running, Collecting)
                | (Collecting, Completed)
                | (Collecting, CompletedResultUnavailable)
        )
    }

    fn apply_state(&mut self, next: TaskState, at_unix_ms: i64) {
        self.state = next;
        self.updated_at = at_unix_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::ErrorCode;

    fn new_task() -> Task {
        Task::new("workspace", ProviderType::Claude, Some(1))
    }

    #[test]
    fn happy_path_reaches_completed() {
        let mut task = new_task();
        for next in [
            TaskState::Resolving,
            TaskState::Preparing,
            TaskState::Submitted,
            TaskState::Running,
            TaskState::AwaitingApproval,
            TaskState::Running,
            TaskState::Collecting,
            TaskState::Completed,
        ] {
            task.transition_to(next).unwrap();
        }
        assert_eq!(task.state(), TaskState::Completed);
        assert!(task.updated_at >= task.created_at);
    }

    #[test]
    fn any_active_state_can_fail() {
        let mut task = new_task();
        task.transition_to(TaskState::Resolving).unwrap();
        task.transition_to(TaskState::Failed).unwrap();
        assert_eq!(task.state(), TaskState::Failed);
    }

    #[test]
    fn terminal_and_skipping_transitions_are_rejected() {
        let mut task = new_task();
        let error = task.transition_to(TaskState::Running).unwrap_err();
        assert_eq!(error.code(), ErrorCode::InvalidStateTransition);
        assert_eq!(task.state(), TaskState::Created);

        task.transition_to(TaskState::Failed).unwrap();
        assert!(!task.can_transition_to(TaskState::Resolving));
        assert!(task.transition_to(TaskState::Failed).is_err());
    }

    #[test]
    fn serializes_state_in_snake_case() {
        let json = serde_json::to_value(new_task()).unwrap();
        assert_eq!(json["state"], "created");
        assert_eq!(json["workspaceId"], "workspace");
    }
}
