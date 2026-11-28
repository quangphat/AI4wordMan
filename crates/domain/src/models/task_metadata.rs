use serde::{Deserialize, Serialize};

use crate::base::{Entity, VersionedDocument, find_by_id, find_by_id_mut};
use crate::constants::sessions::MAX_REMEMBERED_SESSIONS;
use crate::constants::storage::{TASK_METADATA_FILE_NAME, TASK_METADATA_SCHEMA_VERSION};
use crate::enums::{ApprovalState, ProviderType};
use crate::errors::{AppError, AppResult};
use crate::models::{approval::ApprovalRequest, session::ChatSession, task::Task};

/// Content of `tasks.json`: active/recoverable Tasks, their Approvals and the
/// chat sessions AI4WardMan created (L3 §3.2). Never contains prompts or responses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskMetadataDocument {
    pub schema_version: u32,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub approvals: Vec<ApprovalRequest>,
    #[serde(default)]
    pub sessions: Vec<ChatSession>,
}

impl Default for TaskMetadataDocument {
    fn default() -> Self {
        Self {
            schema_version: Self::SCHEMA_VERSION,
            tasks: Vec::new(),
            approvals: Vec::new(),
            sessions: Vec::new(),
        }
    }
}

impl TaskMetadataDocument {
    pub fn find_task(&self, id: &str) -> Option<&Task> {
        find_by_id(&self.tasks, id)
    }

    pub fn find_task_mut(&mut self, id: &str) -> Option<&mut Task> {
        find_by_id_mut(&mut self.tasks, id)
    }

    pub fn find_approval_mut(&mut self, id: &str) -> Option<&mut ApprovalRequest> {
        find_by_id_mut(&mut self.approvals, id)
    }

    pub fn find_session(&self, id: &str) -> Option<&ChatSession> {
        find_by_id(&self.sessions, id)
    }

    pub fn find_session_mut(&mut self, id: &str) -> Option<&mut ChatSession> {
        find_by_id_mut(&mut self.sessions, id)
    }

    pub fn pending_approval_for_task(&self, task_id: &str) -> Option<&ApprovalRequest> {
        self.approvals.iter().find(|approval| {
            approval.task_id == task_id && approval.state() == ApprovalState::Pending
        })
    }

    /// Most recently created session of a Workspace + Provider (L2 §3.6).
    pub fn latest_session(
        &self,
        workspace_id: &str,
        provider: ProviderType,
    ) -> Option<&ChatSession> {
        self.sessions
            .iter()
            .filter(|session| session.workspace_id == workspace_id && session.provider == provider)
            .max_by_key(|session| session.created_at)
    }

    /// Adds or refreshes a session and prunes the oldest beyond the cap.
    pub fn remember_session(&mut self, session: ChatSession) {
        self.sessions.retain(|existing| existing.id != session.id);
        self.sessions.push(session);
        if self.sessions.len() > MAX_REMEMBERED_SESSIONS {
            self.sessions.sort_by_key(|session| session.created_at);
            let excess = self.sessions.len() - MAX_REMEMBERED_SESSIONS;
            self.sessions.drain(..excess);
        }
    }

    /// Drops a finished Task and its approvals (L3 §3.2 "remove after handled").
    pub fn remove_task(&mut self, task_id: &str) {
        self.tasks.retain(|task| task.id() != task_id);
        self.approvals
            .retain(|approval| approval.task_id != task_id);
    }
}

impl VersionedDocument for TaskMetadataDocument {
    const SCHEMA_VERSION: u32 = TASK_METADATA_SCHEMA_VERSION;
    const FILE_NAME: &'static str = TASK_METADATA_FILE_NAME;

    fn schema_version(&self) -> u32 {
        self.schema_version
    }

    fn validate(&self) -> AppResult<()> {
        for approval in &self.approvals {
            if find_by_id(&self.tasks, &approval.task_id).is_none() {
                return Err(AppError::invalid_input(format!(
                    "approval {} references unknown task",
                    approval.id()
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::ProviderType;

    fn session(id: &str, created_at: i64) -> ChatSession {
        let mut session = ChatSession::new(id, "ws", ProviderType::Claude, "1", 1);
        session.created_at = created_at;
        session
    }

    #[test]
    fn latest_session_and_pruning() {
        let mut document = TaskMetadataDocument::default();
        for index in 0..(MAX_REMEMBERED_SESSIONS as i64 + 5) {
            document.remember_session(session(&format!("s{index}"), index));
        }
        assert_eq!(document.sessions.len(), MAX_REMEMBERED_SESSIONS);
        assert_eq!(
            document
                .latest_session("ws", ProviderType::Claude)
                .map(|s| s.id.as_str()),
            Some("s54")
        );
        assert!(document.find_session("s0").is_none());
        assert!(
            document
                .latest_session("ws", ProviderType::Copilot)
                .is_none()
        );
    }

    #[test]
    fn remove_task_drops_its_approvals() {
        let mut document = TaskMetadataDocument::default();
        let task = Task::new("ws", ProviderType::Claude, None);
        let task_id = task.id.clone();
        document.tasks.push(task);
        document
            .approvals
            .push(ApprovalRequest::new(task_id.clone(), None));
        assert!(document.pending_approval_for_task(&task_id).is_some());
        assert!(document.validate().is_ok());
        document.remove_task(&task_id);
        assert!(document.tasks.is_empty() && document.approvals.is_empty());
    }
}
