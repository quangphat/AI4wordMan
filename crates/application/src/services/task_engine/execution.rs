use std::path::Path;
use std::sync::Arc;

use ai4wardman_domain::base::StateMachine;
use ai4wardman_domain::enums::{ErrorCode, TaskMode, TaskState};
use ai4wardman_domain::models::{ChatSession, Task};
use ai4wardman_domain::utils::fingerprint::session_fingerprint;
use ai4wardman_domain::{AppError, AppResult};

use super::{TaskEngine, TaskRequest, task_missing};
use crate::constants::engine::{WINDOW_WAIT_POLL_MILLIS, WINDOW_WAIT_TIMEOUT_SECONDS};
use crate::ports::WindowRef;
use crate::services::notifier::sleep_millis;
use crate::services::window_matcher::select_window;

impl TaskEngine {
    /// Persists a new Task and runs it in the background. Returns its id.
    pub fn start_task(self: &Arc<Self>, request: TaskRequest) -> AppResult<String> {
        let task = Task::new(
            request.workspace.id.clone(),
            request.provider,
            request.prompt_message_id,
        );
        let task_id = task.id.clone();
        self.update(|document| {
            document.tasks.push(task);
            Ok(())
        })?;
        let engine = Arc::clone(self);
        let id = task_id.clone();
        tokio::spawn(async move {
            if let Err(error) = engine.execute(&id, &request).await {
                engine.fail_task(&id, error).await;
            }
        });
        Ok(task_id)
    }

    async fn execute(&self, task_id: &str, request: &TaskRequest) -> AppResult<()> {
        self.transition(task_id, TaskState::Resolving)?;
        let window = self.resolve_window(request).await?;
        self.update(|document| {
            let task = document.find_task_mut(task_id).ok_or_else(task_missing)?;
            task.window_id = Some(window.window_id.clone());
            task.vscode_process_id = Some(window.pid);
            task.transition_to(TaskState::Preparing)
        })?;

        let (session, continued) = self.prepare_and_submit(request, &window).await?;
        let session_id = session.id.clone();
        self.update(|document| {
            document.remember_session(session);
            let task = document.find_task_mut(task_id).ok_or_else(task_missing)?;
            task.session_id = Some(session_id);
            task.transition_to(TaskState::Submitted)
        })?;
        self.deps
            .notifier
            .task_started(&request.workspace, request.provider, continued);
        Ok(())
    }

    /// Workspace → VS Code window, opening VS Code when needed (L3 §6.1).
    async fn resolve_window(&self, request: &TaskRequest) -> AppResult<WindowRef> {
        let path = request.workspace.project_path.clone();
        if !Path::new(&path).is_dir() {
            return Err(AppError::new(
                ErrorCode::WorkspacePathMissing,
                "workspace folder does not exist",
            ));
        }
        let provider = request.provider;
        let (installed, windows) = self
            .vscode_call(move |vscode| {
                vscode.ensure_permissions()?;
                Ok((
                    vscode.is_provider_installed(provider),
                    vscode.list_windows()?,
                ))
            })
            .await?;
        if !installed {
            return Err(AppError::new(
                ErrorCode::ProviderNotInstalled,
                format!("{} is not installed", provider.as_str()),
            ));
        }
        if let Some(found) = select_window(&windows, &path) {
            return Ok(found.window.clone());
        }

        let launch_path = path.clone();
        self.vscode_call(move |vscode| vscode.launch_workspace(&launch_path))
            .await?;
        let attempts = WINDOW_WAIT_TIMEOUT_SECONDS * 1_000 / WINDOW_WAIT_POLL_MILLIS;
        for _ in 0..attempts {
            sleep_millis(WINDOW_WAIT_POLL_MILLIS).await;
            let windows = self.vscode_call(|vscode| vscode.list_windows()).await?;
            if let Some(found) = select_window(&windows, &path) {
                return Ok(found.window.clone());
            }
        }
        Err(AppError::new(
            ErrorCode::VscodeWindowNotFound,
            "no VS Code window appeared for the workspace",
        ))
    }

    /// Short UI critical section: create or reuse a session and submit
    /// (L3 §6.2-6.3). Locks are released before generation starts.
    async fn prepare_and_submit(
        &self,
        request: &TaskRequest,
        window: &WindowRef,
    ) -> AppResult<(ChatSession, bool)> {
        let fingerprint = session_fingerprint(&request.prompt)
            .ok_or_else(|| AppError::invalid_input("the prompt has no text"))?;
        let provider = request.provider;
        let (_ui, _clipboard) = self.locks.window_and_clipboard(&window.window_id).await;

        self.chat_call(window, move |chat, window| {
            chat.locate_panel(window, provider)
        })
        .await?;

        let latest = match request.mode {
            TaskMode::ContinueLatest => self
                .document()
                .latest_session(&request.workspace.id, provider)
                .filter(|session| session.window_id == window.window_id)
                .cloned(),
            TaskMode::NewSession => None,
        };
        // A closed/unavailable latest session means: start a new one (L2 §3.6).
        let continued = match latest {
            Some(session) => self
                .show_session(window, provider, &session)
                .await
                .ok()
                .map(|_| session),
            None => None,
        };
        if continued.is_none() {
            self.chat_call(window, move |chat, window| {
                chat.create_session(window, provider)
            })
            .await?;
        }

        let prompt = request.prompt.clone();
        self.chat_call(window, move |chat, window| {
            chat.submit_prompt(window, provider, &prompt)
        })
        .await?;

        Ok(match continued {
            Some(session) => (session, true),
            None => (
                ChatSession::new(
                    fingerprint,
                    request.workspace.id.clone(),
                    provider,
                    window.window_id.clone(),
                    window.pid,
                ),
                false,
            ),
        })
    }

    /// Message received while a Task runs: extra input for its session (L1 §5.2).
    pub async fn supplement(&self, task_id: &str, text: &str) -> AppResult<()> {
        let task = self.task(task_id).ok_or_else(task_missing)?;
        let (window, session) = self.task_target(&task)?;
        let (_ui, _clipboard) = self.locks.window_and_clipboard(&window.window_id).await;
        self.show_session(&window, task.provider, &session).await?;
        let provider = task.provider;
        let text = text.to_string();
        self.chat_call(&window, move |chat, window| {
            chat.submit_prompt(window, provider, &text)
        })
        .await
    }
}
