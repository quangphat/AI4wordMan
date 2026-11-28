use std::sync::Arc;

use ai4wardman_domain::base::StateMachine;
use ai4wardman_domain::enums::{ErrorCode, TaskState};
use ai4wardman_domain::models::Task;
use ai4wardman_domain::{AppError, AppResult};

use super::{TaskEngine, task_missing};
use crate::constants::engine::OBSERVED_UNIDENTIFIED_AFTER_RESTART;
use crate::constants::messages::{
    LABEL_WORKSPACE, NOTE_APPROVAL_CANCELLED, NOTE_RECOVERY_KEPT, NOTE_RECOVERY_RESUMED,
    NOTE_TASK_METADATA_CORRUPT,
};

impl TaskEngine {
    /// Startup recovery of interrupted Tasks (L2 §10, L3 §9). Never resends a
    /// prompt and never restores old approval messages.
    pub async fn recover(self: &Arc<Self>) {
        let startup_error = self
            .startup_error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(error) = startup_error {
            log::error!("{error}");
            self.deps.notifier.notice(NOTE_TASK_METADATA_CORRUPT);
            return;
        }

        // Finished Tasks whose cleanup was interrupted.
        let finished: Vec<String> = self
            .document()
            .tasks
            .iter()
            .filter(|task| task.state().is_terminal())
            .map(|task| task.id.clone())
            .collect();
        if !finished.is_empty()
            && let Err(error) = self.update(|document| {
                for task_id in &finished {
                    document.remove_task(task_id);
                }
                Ok(())
            })
        {
            log::error!("{error}");
        }

        let interrupted: Vec<Task> = self.snapshot().tasks;
        for task in interrupted {
            if let Err(error) = self.recover_task(&task).await {
                self.fail_task(&task.id, error).await;
            }
        }
        self.refresh_busy();
    }

    async fn recover_task(&self, task: &Task) -> AppResult<()> {
        // Bind first: a guard inside an `if let` scrutinee would live through the body.
        let pending = self.document().pending_approval_for_task(&task.id).cloned();
        if let Some(approval) = pending {
            // Approval pending at crash time: cancel it and fail the Task (L2 §3.9).
            self.update(|document| {
                if let Some(approval) = document.find_approval_mut(&approval.id) {
                    approval.cancel();
                }
                Ok(())
            })?;
            self.deps
                .notifier
                .approval_closed(approval.telegram_message_id, NOTE_APPROVAL_CANCELLED)
                .await;
            return Err(recovery_error("approval was pending at restart"));
        }
        if matches!(
            task.state(),
            TaskState::Created | TaskState::Resolving | TaskState::Preparing
        ) {
            // The prompt may or may not have been sent: never resend it.
            return Err(recovery_error("task was starting at restart"));
        }

        let (window, session) = self
            .task_target(task)
            .map_err(|_| recovery_error("task has no recorded session"))?;
        let pid = window.pid;
        let probe = window.clone();
        let (alive, exists) = self
            .vscode_call(move |vscode| {
                let alive = vscode.is_process_alive(pid);
                let exists = alive && vscode.window_exists(&probe)?;
                Ok((alive, exists))
            })
            .await?;
        if !alive {
            return Err(AppError::new(
                ErrorCode::ProcessExited,
                "VS Code exited before restart",
            ));
        }
        if !exists {
            return Err(AppError::new(
                ErrorCode::WindowClosed,
                "VS Code window closed before restart",
            ));
        }

        let _ui = self.locks.window(&window.window_id).await;
        let workspace_name = self.workspace_name(&task.workspace_id);
        match self.show_session(&window, task.provider, &session).await {
            Ok(visible) => {
                self.refresh_session_title(&session.id, &visible);
                if task.state() == TaskState::AwaitingApproval {
                    self.update(|document| {
                        document
                            .find_task_mut(&task.id)
                            .ok_or_else(task_missing)?
                            .transition_to(TaskState::Running)
                    })?;
                }
                self.deps.notifier.notice(format!(
                    "{NOTE_RECOVERY_RESUMED}\n{LABEL_WORKSPACE}{workspace_name}"
                ));
            }
            Err(_) => {
                // Keep the metadata for manual inspection (L3 §9.7).
                self.set_parked(&task.id, true);
                let marked = self.update(|document| {
                    if let Some(current) = document.find_task_mut(&task.id) {
                        current.last_observed_state =
                            Some(OBSERVED_UNIDENTIFIED_AFTER_RESTART.to_string());
                    }
                    Ok(())
                });
                if let Err(error) = marked {
                    log::error!("{error}");
                }
                self.deps.notifier.notice(format!(
                    "{NOTE_RECOVERY_KEPT}\n{LABEL_WORKSPACE}{workspace_name}"
                ));
            }
        }
        Ok(())
    }
}

fn recovery_error(detail: &str) -> AppError {
    AppError::new(ErrorCode::RecoveryFailed, detail)
}
