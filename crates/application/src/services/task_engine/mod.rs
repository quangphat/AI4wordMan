//! Task Orchestrator + Session Monitor Scheduler + Approval Manager (L2 §3.6-3.9).
//!
//! - `execution`: resolve target → create/continue session → submit (L3 §6.1-6.3)
//! - `monitor`: global polling of visible sessions, LIFO scheduling, result
//!   collection, liveness of VS Code processes/windows (L3 §6.4-6.5, §8)
//! - `approvals`: permission requests, first action wins (L3 §6.6)
//! - `recovery`: resume or fail interrupted Tasks at startup (L3 §9)

mod approvals;
mod execution;
mod monitor;
mod recovery;

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};

use ai4wardman_domain::base::StateMachine;
use ai4wardman_domain::enums::{ApprovalState, ErrorCode, ProviderType, TaskMode, TaskState};
use ai4wardman_domain::models::{AppConfig, ChatSession, Task, TaskMetadataDocument, Workspace};
use ai4wardman_domain::{AppError, AppResult};
use tokio::sync::watch;

use crate::constants::messages::NOTE_APPROVAL_CANCELLED;
use crate::ports::{
    ChatAutomation, DocumentRepository, VisibleSession, VscodeController, WindowRef,
};
use crate::services::locks::AutomationLocks;
use crate::services::notifier::Notifier;

pub struct TaskEngineDeps {
    pub config: Arc<dyn DocumentRepository<AppConfig>>,
    pub tasks: Arc<dyn DocumentRepository<TaskMetadataDocument>>,
    pub vscode: Arc<dyn VscodeController>,
    pub chat: Arc<dyn ChatAutomation>,
    pub notifier: Arc<Notifier>,
}

/// A user request to run a prompt in a Workspace.
#[derive(Debug, Clone)]
pub struct TaskRequest {
    pub workspace: Workspace,
    pub provider: ProviderType,
    /// Kept in memory only, never persisted (L3 §2.3).
    pub prompt: String,
    pub mode: TaskMode,
    pub prompt_message_id: Option<i64>,
}

pub struct TaskEngine {
    deps: TaskEngineDeps,
    /// In-memory mirror of `tasks.json`; every change is persisted first.
    document: Mutex<TaskMetadataDocument>,
    /// Tasks kept for manual inspection after an unidentifiable restart.
    parked: Mutex<HashSet<String>>,
    startup_error: Mutex<Option<AppError>>,
    locks: AutomationLocks,
    busy: watch::Sender<bool>,
}

impl TaskEngine {
    pub fn new(deps: TaskEngineDeps) -> Arc<Self> {
        let (document, startup_error) = match deps.tasks.load() {
            Ok(document) => (document.unwrap_or_default(), None),
            // Corrupt tasks.json: keep the file untouched (L2 §9); saving will
            // keep failing until the user fixes it, so no Task is lost silently.
            Err(error) => (TaskMetadataDocument::default(), Some(error)),
        };
        let (busy, _) = watch::channel(false);
        let engine = Arc::new(Self {
            deps,
            document: Mutex::new(document),
            parked: Mutex::new(HashSet::new()),
            startup_error: Mutex::new(startup_error),
            locks: AutomationLocks::default(),
            busy,
        });
        engine.refresh_busy();
        engine
    }

    /// `true` while any Task is active or an approval is pending (used to
    /// defer update installation, L2 §3.14).
    pub fn subscribe_busy(&self) -> watch::Receiver<bool> {
        self.busy.subscribe()
    }

    /// Newest active Task of a Workspace (target of supplementary input).
    pub fn active_task_in_workspace(&self, workspace_id: &str) -> Option<Task> {
        let parked = self.parked_ids();
        self.document()
            .tasks
            .iter()
            .filter(|task| {
                task.workspace_id == workspace_id
                    && !task.state().is_terminal()
                    && !parked.contains(&task.id)
            })
            .max_by_key(|task| task.created_at)
            .cloned()
    }

    // ----- shared helpers -----

    fn document(&self) -> MutexGuard<'_, TaskMetadataDocument> {
        self.document
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn snapshot(&self) -> TaskMetadataDocument {
        self.document().clone()
    }

    fn parked_ids(&self) -> HashSet<String> {
        self.parked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn set_parked(&self, task_id: &str, parked: bool) {
        let mut set = self
            .parked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if parked {
            set.insert(task_id.to_string());
        } else {
            set.remove(task_id);
        }
    }

    /// Applies a change to a copy, persists it, then commits it in memory
    /// (L2 §3.7 "persist on every state transition").
    fn update<R>(
        &self,
        change: impl FnOnce(&mut TaskMetadataDocument) -> AppResult<R>,
    ) -> AppResult<R> {
        let result = {
            let mut current = self.document();
            let mut next = current.clone();
            let result = change(&mut next)?;
            self.deps.tasks.save(&next)?;
            *current = next;
            result
        };
        self.refresh_busy();
        Ok(result)
    }

    fn task(&self, task_id: &str) -> Option<Task> {
        self.document().find_task(task_id).cloned()
    }

    fn transition(&self, task_id: &str, next: TaskState) -> AppResult<()> {
        self.update(|document| {
            document
                .find_task_mut(task_id)
                .ok_or_else(task_missing)?
                .transition_to(next)
        })
    }

    fn refresh_busy(&self) {
        let parked = self.parked_ids();
        let busy = {
            let document = self.document();
            document
                .tasks
                .iter()
                .any(|task| !task.state().is_terminal() && !parked.contains(&task.id))
                || document
                    .approvals
                    .iter()
                    .any(|approval| approval.state() == ApprovalState::Pending)
        };
        self.busy.send_if_modified(|current| {
            let changed = *current != busy;
            *current = busy;
            changed
        });
    }

    fn workspace(&self, workspace_id: &str) -> Option<Workspace> {
        self.deps
            .config
            .load()
            .ok()
            .flatten()
            .and_then(|config| config.find_workspace(workspace_id).cloned())
    }

    fn workspace_name(&self, workspace_id: &str) -> String {
        self.workspace(workspace_id)
            .map(|workspace| workspace.name)
            .unwrap_or_else(|| workspace_id.to_string())
    }

    /// Window + session of a submitted Task.
    fn task_target(&self, task: &Task) -> AppResult<(WindowRef, ChatSession)> {
        let (Some(window_id), Some(pid), Some(session_id)) = (
            task.window_id.clone(),
            task.vscode_process_id,
            task.session_id.as_deref(),
        ) else {
            return Err(AppError::new(
                ErrorCode::SessionUnavailable,
                "task has no recorded window or session",
            ));
        };
        let session = self
            .document()
            .find_session(session_id)
            .cloned()
            .ok_or_else(|| {
                AppError::new(ErrorCode::SessionUnavailable, "session metadata missing")
            })?;
        Ok((WindowRef { window_id, pid }, session))
    }

    /// Runs a blocking UI-automation call off the async threads.
    async fn chat_call<T: Send + 'static>(
        &self,
        window: &WindowRef,
        call: impl FnOnce(&dyn ChatAutomation, &WindowRef) -> AppResult<T> + Send + 'static,
    ) -> AppResult<T> {
        let chat = self.deps.chat.clone();
        let window = window.clone();
        blocking(move || call(chat.as_ref(), &window)).await
    }

    async fn vscode_call<T: Send + 'static>(
        &self,
        call: impl FnOnce(&dyn VscodeController) -> AppResult<T> + Send + 'static,
    ) -> AppResult<T> {
        let vscode = self.deps.vscode.clone();
        blocking(move || call(vscode.as_ref())).await
    }

    /// Makes `session` the visible one and confirms its identity (L3 §7.3).
    /// Caller must hold the Window UI lock.
    async fn show_session(
        &self,
        window: &WindowRef,
        provider: ProviderType,
        session: &ChatSession,
    ) -> AppResult<VisibleSession> {
        let visible = self
            .chat_call(window, move |chat, window| {
                chat.visible_session(window, provider)
            })
            .await?;
        if visible.fingerprint.as_deref() == Some(session.id.as_str()) {
            return Ok(visible);
        }
        let title = session.title.clone().ok_or_else(|| {
            AppError::new(
                ErrorCode::SessionUnavailable,
                "session title unknown, cannot switch",
            )
        })?;
        let switched = self
            .chat_call(window, move |chat, window| {
                chat.switch_session(window, provider, &title)
            })
            .await?;
        if !switched {
            return Err(AppError::new(
                ErrorCode::SessionUnavailable,
                "session is no longer listed",
            ));
        }
        let visible = self
            .chat_call(window, move |chat, window| {
                chat.visible_session(window, provider)
            })
            .await?;
        if visible.fingerprint.as_deref() == Some(session.id.as_str()) {
            Ok(visible)
        } else {
            Err(AppError::new(
                ErrorCode::SessionUnavailable,
                "switched session does not match the task",
            ))
        }
    }

    /// Fails a Task, cancels its pending approval, notifies, and drops its
    /// metadata. Idempotent.
    async fn fail_task(&self, task_id: &str, error: AppError) {
        log::error!("{error}");
        let Some(task) = self.task(task_id) else {
            return;
        };
        if task.state().is_terminal() {
            return;
        }
        let pending_message = self
            .document()
            .pending_approval_for_task(task_id)
            .map(|approval| approval.telegram_message_id);
        let persisted = self.update(|document| {
            for approval in document.approvals.iter_mut() {
                if approval.task_id == task_id {
                    approval.cancel();
                }
            }
            if let Some(task) = document.find_task_mut(task_id) {
                task.transition_to(TaskState::Failed)?;
            }
            document.remove_task(task_id);
            Ok(())
        });
        if let Err(storage_error) = persisted {
            log::error!("{storage_error}");
            self.document().remove_task(task_id);
            self.refresh_busy();
        }
        self.set_parked(task_id, false);
        if let Some(message_id) = pending_message {
            self.deps
                .notifier
                .approval_closed(message_id, NOTE_APPROVAL_CANCELLED)
                .await;
        }
        self.deps.notifier.task_failed(
            &self.workspace_name(&task.workspace_id),
            task.provider,
            error.code(),
        );
    }

    /// Records the provider-generated title while the session is visible.
    fn refresh_session_title(&self, session_id: &str, visible: &VisibleSession) {
        let Some(title) = visible.title.clone() else {
            return;
        };
        let unchanged = self
            .document()
            .find_session(session_id)
            .is_some_and(|session| session.title.as_deref() == Some(title.as_str()));
        if unchanged {
            return;
        }
        let result = self.update(|document| {
            if let Some(session) = document.find_session_mut(session_id) {
                session.title = Some(title);
            }
            Ok(())
        });
        if let Err(error) = result {
            log::error!("{error}");
        }
    }
}

fn task_missing() -> AppError {
    AppError::new(ErrorCode::TaskNotFound, "task metadata not found")
}

/// Runs blocking work (Accessibility, clipboard) on Tokio's blocking pool.
pub(crate) async fn blocking<T, F>(work: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| AppError::internal(format!("automation worker failed: {error}")))?
}

#[cfg(test)]
mod tests;
