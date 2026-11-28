use std::sync::Arc;

use ai4wardman_domain::base::StateMachine;
use ai4wardman_domain::enums::{ApprovalDecision, ErrorCode, TaskState};
use ai4wardman_domain::models::{ApprovalRequest, Task};
use ai4wardman_domain::utils::fingerprint::session_fingerprint;
use ai4wardman_domain::{AppError, AppResult};

use super::{TaskEngine, task_missing};
use crate::constants::messages::{NOTE_APPROVED, NOTE_HANDLED_IN_VSCODE, NOTE_REJECTED};
use crate::ports::PermissionPrompt;

impl TaskEngine {
    /// Permission UI detected: persist, then ask in Telegram (L3 §6.6).
    pub(super) async fn open_approval(
        &self,
        task: &Task,
        prompt: PermissionPrompt,
    ) -> AppResult<()> {
        let approval = ApprovalRequest::new(task.id.clone(), session_fingerprint(&prompt.summary));
        let approval_id = approval.id.clone();
        self.update(|document| {
            let current = document.find_task_mut(&task.id).ok_or_else(task_missing)?;
            if current.state() == TaskState::Submitted {
                current.transition_to(TaskState::Running)?;
            }
            current.approval_id = Some(approval_id.clone());
            current.transition_to(TaskState::AwaitingApproval)?;
            document.approvals.push(approval);
            Ok(())
        })?;
        self.deliver_approval(task, &approval_id, &prompt.summary)
            .await;
        Ok(())
    }

    async fn deliver_approval(&self, task: &Task, approval_id: &str, summary: &str) {
        let Some(workspace) = self.workspace(&task.workspace_id) else {
            return;
        };
        match self
            .deps
            .notifier
            .approval_requested(&workspace, task.provider, approval_id, summary)
            .await
        {
            Ok(message_id) => {
                let stored = self.update(|document| {
                    if let Some(approval) = document.find_approval_mut(approval_id) {
                        approval.telegram_message_id = Some(message_id);
                    }
                    Ok(())
                });
                if let Err(error) = stored {
                    log::error!("{error}");
                }
            }
            // Retried on the next monitor tick while the approval is pending.
            Err(error) => log::error!("{error}"),
        }
    }

    /// Task waits for the user indefinitely (L1 §5.4) unless the prompt was
    /// answered directly in VS Code.
    pub(super) async fn check_pending_approval(
        &self,
        task: &Task,
        prompt: Option<PermissionPrompt>,
    ) -> AppResult<()> {
        let Some(approval) = self.document().pending_approval_for_task(&task.id).cloned() else {
            // Already resolved from Telegram; `resolve_approval` finishes the transition.
            return Ok(());
        };
        match prompt {
            None => {
                self.update(|document| {
                    if let Some(approval) = document.find_approval_mut(&approval.id) {
                        approval.cancel();
                    }
                    let current = document.find_task_mut(&task.id).ok_or_else(task_missing)?;
                    current.approval_id = None;
                    current.transition_to(TaskState::Running)
                })?;
                self.deps
                    .notifier
                    .approval_closed(approval.telegram_message_id, NOTE_HANDLED_IN_VSCODE)
                    .await;
            }
            Some(prompt) if approval.telegram_message_id.is_none() => {
                self.deliver_approval(task, &approval.id, &prompt.summary)
                    .await;
            }
            Some(_) => {}
        }
        Ok(())
    }

    /// Approve/Reject button. The first action wins; later ones return `false`.
    pub async fn resolve_approval(
        self: &Arc<Self>,
        approval_id: &str,
        decision: ApprovalDecision,
    ) -> AppResult<bool> {
        let resolved = self.update(|document| {
            let approval = document
                .find_approval_mut(approval_id)
                .ok_or_else(|| AppError::new(ErrorCode::ApprovalNotFound, "approval not found"))?;
            if !approval.resolve(decision) {
                return Ok(None);
            }
            let approval = approval.clone();
            let task = document
                .find_task(&approval.task_id)
                .cloned()
                .ok_or_else(task_missing)?;
            Ok(Some((approval, task)))
        })?;
        let Some((approval, task)) = resolved else {
            return Ok(false);
        };

        let outcome = match decision {
            ApprovalDecision::Approve => NOTE_APPROVED,
            ApprovalDecision::Reject => NOTE_REJECTED,
        };
        self.deps
            .notifier
            .approval_closed(approval.telegram_message_id, outcome)
            .await;

        if let Err(error) = self.apply_decision(&task, decision).await {
            self.fail_task(&task.id, error).await;
            return Ok(true);
        }
        match decision {
            ApprovalDecision::Approve => {
                self.update(|document| {
                    let current = document.find_task_mut(&task.id).ok_or_else(task_missing)?;
                    current.approval_id = None;
                    if current.state() == TaskState::AwaitingApproval {
                        current.transition_to(TaskState::Running)?;
                    }
                    Ok(())
                })?;
            }
            // L2 §8: AwaitingApproval → Failed when rejected.
            ApprovalDecision::Reject => {
                self.fail_task(
                    &task.id,
                    AppError::new(
                        ErrorCode::ApprovalRejected,
                        "permission rejected by the user",
                    ),
                )
                .await;
            }
        }
        Ok(true)
    }

    async fn apply_decision(&self, task: &Task, decision: ApprovalDecision) -> AppResult<()> {
        let (window, session) = self.task_target(task)?;
        let _ui = self.locks.window(&window.window_id).await;
        self.show_session(&window, task.provider, &session).await?;
        let provider = task.provider;
        self.chat_call(&window, move |chat, window| {
            chat.answer_permission(window, provider, decision)
        })
        .await
    }
}
