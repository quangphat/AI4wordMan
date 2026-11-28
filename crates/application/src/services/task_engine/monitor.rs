use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use ai4wardman_domain::AppError;
use ai4wardman_domain::enums::{ErrorCode, GenerationState, ProviderType, TaskState};
use ai4wardman_domain::models::{ChatSession, Task};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{Instant, MissedTickBehavior};

use super::TaskEngine;
use crate::constants::engine::LIFECYCLE_CHECK_INTERVAL_SECONDS;
use crate::ports::WindowRef;
use crate::services::locks::WindowUiGuard;

/// One Provider chat panel in one VS Code window.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PanelKey {
    window: WindowRef,
    provider: ProviderType,
}

const MONITORED_STATES: [TaskState; 4] = [
    TaskState::Submitted,
    TaskState::Running,
    TaskState::AwaitingApproval,
    TaskState::Collecting,
];

impl TaskEngine {
    /// Global polling loop (default 30 s). Missed ticks during sleep are not
    /// replayed, so after wake the normal cadence simply resumes (L2 §3.8).
    pub async fn run_monitor(self: Arc<Self>, interval: Duration, mut stop: watch::Receiver<bool>) {
        let mut ticker = tokio::time::interval_at(Instant::now() + interval, interval);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = stop.changed() => return,
                _ = ticker.tick() => self.check_all_panels().await,
            }
        }
    }

    /// Fast liveness loop for VS Code processes and windows (L3 §8.2-8.3).
    pub async fn run_lifecycle_watch(self: Arc<Self>, mut stop: watch::Receiver<bool>) {
        let period = Duration::from_secs(LIFECYCLE_CHECK_INTERVAL_SECONDS);
        let mut ticker = tokio::time::interval_at(Instant::now() + period, period);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = stop.changed() => return,
                _ = ticker.tick() => self.check_lifecycle().await,
            }
        }
    }

    fn monitored_tasks(&self) -> Vec<Task> {
        let parked = self.parked_ids();
        self.document()
            .tasks
            .iter()
            .filter(|task| MONITORED_STATES.contains(&task.state()) && !parked.contains(&task.id))
            .filter(|task| task.window_id.is_some() && task.session_id.is_some())
            .cloned()
            .collect()
    }

    pub(crate) async fn check_all_panels(self: &Arc<Self>) {
        let panels: HashSet<PanelKey> = self
            .monitored_tasks()
            .into_iter()
            .filter_map(|task| {
                Some(PanelKey {
                    window: WindowRef {
                        window_id: task.window_id?,
                        pid: task.vscode_process_id?,
                    },
                    provider: task.provider,
                })
            })
            .collect();
        // Different windows are checked in parallel; one window is serialized by its UI lock.
        let mut checks = JoinSet::new();
        for panel in panels {
            let engine = Arc::clone(self);
            checks.spawn(async move { engine.check_panel(panel).await });
        }
        while checks.join_next().await.is_some() {}
    }

    async fn check_panel(self: &Arc<Self>, key: PanelKey) {
        let ui = self.locks.window(&key.window.window_id).await;
        let document = self.snapshot();
        let mut waiting: Vec<(Task, ChatSession)> = self
            .monitored_tasks()
            .into_iter()
            .filter(|task| {
                task.window_id.as_deref() == Some(key.window.window_id.as_str())
                    && task.provider == key.provider
            })
            .filter_map(|task| {
                let session = document.find_session(task.session_id.as_deref()?)?.clone();
                Some((task, session))
            })
            .collect();
        // Newest session first: LIFO (L2 §3.8).
        waiting.sort_by_key(|(_, session)| Reverse(session.created_at));
        let Some((newest_task, newest_session)) = waiting.first().cloned() else {
            return;
        };

        let provider = key.provider;
        let visible = match self
            .chat_call(&key.window, move |chat, window| {
                chat.visible_session(window, provider)
            })
            .await
        {
            Ok(visible) => visible,
            Err(error) => return self.fail_task(&newest_task.id, error).await,
        };

        let current = waiting
            .iter()
            .find(|(_, session)| visible.fingerprint.as_deref() == Some(session.id.as_str()))
            .cloned();
        let (task, session, visible) = match current {
            // The visible session is still one of ours: never rotate away from it.
            Some((task, session)) => (task, session, visible),
            None if newest_session.title.is_none() => {
                // The user is looking at another session and ours has no title yet:
                // we cannot navigate back, so wait for the next tick.
                return;
            }
            None => match self
                .show_session(&key.window, provider, &newest_session)
                .await
            {
                Ok(visible) => (newest_task, newest_session, visible),
                Err(error) => return self.fail_task(&newest_task.id, error).await,
            },
        };
        self.refresh_session_title(&session.id, &visible);

        if let Err(error) = self.check_task(&task, &key, &ui).await {
            self.fail_task(&task.id, error).await;
        }
    }

    async fn check_task(
        self: &Arc<Self>,
        task: &Task,
        key: &PanelKey,
        ui: &WindowUiGuard,
    ) -> Result<(), AppError> {
        let provider = key.provider;
        let prompt = self
            .chat_call(&key.window, move |chat, window| {
                chat.permission_prompt(window, provider)
            })
            .await?;
        if task.state() == TaskState::AwaitingApproval {
            return self.check_pending_approval(task, prompt).await;
        }
        if let Some(prompt) = prompt {
            return self.open_approval(task, prompt).await;
        }
        match self
            .chat_call(&key.window, move |chat, window| {
                chat.generation_state(window, provider)
            })
            .await?
        {
            GenerationState::Generating => {
                if task.state() == TaskState::Submitted {
                    self.transition(&task.id, TaskState::Running)?;
                }
                Ok(())
            }
            GenerationState::Idle => self.collect(task, key, ui).await,
        }
    }

    /// Generation finished: copy the answer, deliver it, forget the Task (L3 §6.5).
    async fn collect(
        self: &Arc<Self>,
        task: &Task,
        key: &PanelKey,
        ui: &WindowUiGuard,
    ) -> Result<(), AppError> {
        if task.state() == TaskState::Submitted {
            self.transition(&task.id, TaskState::Running)?;
        }
        if task.state() != TaskState::Collecting {
            self.transition(&task.id, TaskState::Collecting)?;
        }
        let provider = key.provider;
        let answer = {
            let _clipboard = self.locks.clipboard(ui).await;
            self.chat_call(&key.window, move |chat, window| {
                chat.copy_last_response(window, provider)
            })
            .await
        };
        let final_state = if answer.is_ok() {
            TaskState::Completed
        } else {
            TaskState::CompletedResultUnavailable
        };
        self.transition(&task.id, final_state)?;

        let workspace = self.workspace(&task.workspace_id);
        if let Some(workspace) = &workspace {
            match answer {
                Ok(text) => self
                    .deps
                    .notifier
                    .task_completed(workspace, &task.id, &text),
                Err(error) => {
                    // No retry: report the completed task without its answer (L2 §3.10).
                    log::error!("{error}");
                    self.deps.notifier.result_unavailable(workspace);
                }
            }
        }

        if let Err(error) = self.update(|document| {
            document.remove_task(&task.id);
            Ok(())
        }) {
            log::error!("{error}");
        }
        Ok(())
    }

    /// Fails every Task whose VS Code process or window is gone.
    pub(crate) async fn check_lifecycle(self: &Arc<Self>) {
        let parked = self.parked_ids();
        let tasks: Vec<Task> = self
            .document()
            .tasks
            .iter()
            .filter(|task| !task.state().is_terminal() && !parked.contains(&task.id))
            .filter(|task| task.window_id.is_some() && task.vscode_process_id.is_some())
            .cloned()
            .collect();
        if tasks.is_empty() {
            return;
        }
        let windows: Vec<WindowRef> = tasks
            .iter()
            .filter_map(|task| {
                Some(WindowRef {
                    window_id: task.window_id.clone()?,
                    pid: task.vscode_process_id?,
                })
            })
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let verdicts = self
            .vscode_call(move |vscode| {
                let mut verdicts = HashMap::new();
                for window in windows {
                    let verdict = if !vscode.is_process_alive(window.pid) {
                        Some(ErrorCode::ProcessExited)
                    } else {
                        match vscode.window_exists(&window) {
                            Ok(true) => None,
                            Ok(false) => Some(ErrorCode::WindowClosed),
                            // Unknown → do not guess; the monitor will notice real UI problems.
                            Err(_) => None,
                        }
                    };
                    verdicts.insert(window.window_id.clone(), verdict);
                }
                Ok(verdicts)
            })
            .await
            .unwrap_or_default();

        for task in tasks {
            let verdict = task
                .window_id
                .as_ref()
                .and_then(|window_id| verdicts.get(window_id).copied().flatten());
            if let Some(code) = verdict {
                let detail = match code {
                    ErrorCode::ProcessExited => "VS Code process exited",
                    _ => "VS Code window closed",
                };
                self.fail_task(&task.id, AppError::new(code, detail)).await;
            }
        }
    }
}
