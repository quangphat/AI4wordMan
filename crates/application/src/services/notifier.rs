//! User notifications (L3 §11) with an outbox that keeps retrying while
//! Telegram is unreachable (L3 §8.5).

use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use ai4wardman_domain::enums::{
    ApprovalDecision, CallbackAction, ErrorCode, OutboundMessage, ProviderType,
};
use ai4wardman_domain::models::Workspace;
use ai4wardman_domain::utils::backoff::ExponentialBackoff;
use ai4wardman_domain::utils::text::truncate_chars;
use ai4wardman_domain::{AppError, AppResult};
use async_trait::async_trait;
use tokio::sync::{mpsc, watch};

use crate::constants::engine::{
    ANSWER_FILE_PREFIX, MARKDOWN_EXTENSION, OUTBOX_RETRY_INITIAL_MILLIS, OUTBOX_RETRY_MAX_MILLIS,
    PERMISSION_SUMMARY_MAX_CHARS, SHORT_ID_LEN, TELEGRAM_TEXT_LIMIT,
};
use crate::constants::messages::*;
use crate::ports::{ChatMessenger, Clock, InlineButton};

/// Where notifications go: the configured bot + the allowed user's chat.
#[derive(Clone)]
struct Target {
    messenger: Arc<dyn ChatMessenger>,
    chat_id: i64,
}

pub struct Notifier {
    clock: Arc<dyn Clock>,
    target: RwLock<Option<Target>>,
    outbox_tx: mpsc::UnboundedSender<OutboundMessage>,
    outbox_rx: Mutex<Option<mpsc::UnboundedReceiver<OutboundMessage>>>,
}

impl Notifier {
    pub fn new(clock: Arc<dyn Clock>) -> Arc<Self> {
        let (outbox_tx, outbox_rx) = mpsc::unbounded_channel();
        Arc::new(Self {
            clock,
            target: RwLock::new(None),
            outbox_tx,
            outbox_rx: Mutex::new(Some(outbox_rx)),
        })
    }

    /// Points notifications at a (re)configured bot. `None` pauses delivery.
    pub fn set_target(&self, messenger: Option<Arc<dyn ChatMessenger>>, chat_id: i64) {
        let mut target = self
            .target
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *target = messenger.map(|messenger| Target { messenger, chat_id });
    }

    fn current_target(&self) -> Option<Target> {
        self.target
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn require_target(&self) -> AppResult<Target> {
        self.current_target().ok_or_else(|| {
            AppError::new(ErrorCode::BotTokenMissing, "Telegram bot is not configured")
        })
    }

    pub fn now(&self) -> String {
        self.clock.now_display()
    }

    // ----- Outbox -----

    fn enqueue(&self, message: OutboundMessage) {
        // The receiver lives as long as the runtime; a send error only happens at shutdown.
        let _ = self.outbox_tx.send(message);
    }

    /// Delivers queued notifications in order. Runs once for the app lifetime.
    pub async fn run_outbox(self: Arc<Self>, mut stop: watch::Receiver<bool>) {
        let Some(mut receiver) = self
            .outbox_rx
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
        else {
            return;
        };
        let mut backoff =
            ExponentialBackoff::new(OUTBOX_RETRY_INITIAL_MILLIS, OUTBOX_RETRY_MAX_MILLIS);
        loop {
            let message = tokio::select! {
                _ = stop.changed() => return,
                message = receiver.recv() => match message { Some(message) => message, None => return },
            };
            loop {
                match self.deliver(&message).await {
                    Ok(()) => {
                        backoff.reset();
                        break;
                    }
                    Err(error) if is_retryable(&error) => {
                        tokio::select! {
                            _ = stop.changed() => return,
                            () = tokio::time::sleep(backoff.next_delay()) => {}
                        }
                    }
                    Err(error) => {
                        log::error!("{error}");
                        break;
                    }
                }
            }
        }
    }

    async fn deliver(&self, message: &OutboundMessage) -> AppResult<()> {
        let target = self.require_target()?;
        match message {
            OutboundMessage::Text(text) => target
                .messenger
                .send_text(target.chat_id, text)
                .await
                .map(|_| ()),
            OutboundMessage::Document {
                file_name,
                content,
                caption,
            } => {
                target
                    .messenger
                    .send_document(target.chat_id, file_name, content, caption)
                    .await
            }
        }
    }

    // ----- Notifications -----

    pub fn notice(&self, text: impl Into<String>) {
        self.enqueue(OutboundMessage::Text(text.into()));
    }

    pub fn task_started(&self, workspace: &Workspace, provider: ProviderType, continued: bool) {
        let session = if continued {
            SESSION_CONTINUED
        } else {
            SESSION_NEW
        };
        self.notice(format!(
            "{NOTE_TASK_STARTED}\n{LABEL_WORKSPACE}{}\n{LABEL_PROVIDER}{provider}\n{LABEL_SESSION}{session}\n{LABEL_TIME}{}",
            workspace.name,
            self.now()
        ));
    }

    /// Short answers inline, long ones as a `.md` attachment (L1 FR-016).
    pub fn task_completed(&self, workspace: &Workspace, task_id: &str, answer: &str) {
        let header = format!(
            "{NOTE_TASK_COMPLETED}\n{LABEL_WORKSPACE}{}\n{LABEL_TIME}{}",
            workspace.name,
            self.now()
        );
        if answer.chars().count() <= TELEGRAM_TEXT_LIMIT {
            self.notice(format!("{header}\n\n{answer}"));
        } else {
            self.enqueue(OutboundMessage::Document {
                file_name: attachment_name(ANSWER_FILE_PREFIX, task_id),
                content: answer.as_bytes().to_vec(),
                caption: truncate_chars(&format!("{header}\n{NOTE_ANSWER_ATTACHED}"), 1_000),
            });
        }
    }

    pub fn result_unavailable(&self, workspace: &Workspace) {
        self.notice(format!(
            "{NOTE_RESULT_UNAVAILABLE}\n{LABEL_WORKSPACE}{}\n{LABEL_TIME}{}",
            workspace.name,
            self.now()
        ));
    }

    pub fn task_failed(&self, workspace_name: &str, provider: ProviderType, code: ErrorCode) {
        self.notice(format!(
            "{NOTE_TASK_FAILED}\n{LABEL_WORKSPACE}{workspace_name}\n{LABEL_PROVIDER}{provider}\n{LABEL_REASON}{}\n{LABEL_TIME}{}",
            failure_reason(code),
            self.now()
        ));
    }

    /// Sent directly (not queued) because the message id is needed later.
    pub async fn approval_requested(
        &self,
        workspace: &Workspace,
        provider: ProviderType,
        approval_id: &str,
        summary: &str,
    ) -> AppResult<i64> {
        let target = self.require_target()?;
        let text = approval_text(workspace, provider, summary, &self.now());
        let rows = vec![vec![
            InlineButton::new(
                BUTTON_APPROVE,
                CallbackAction::Approval {
                    approval_id: approval_id.to_string(),
                    decision: ApprovalDecision::Approve,
                }
                .encode(),
            ),
            InlineButton::new(
                BUTTON_REJECT,
                CallbackAction::Approval {
                    approval_id: approval_id.to_string(),
                    decision: ApprovalDecision::Reject,
                }
                .encode(),
            ),
        ]];
        target
            .messenger
            .send_with_buttons(target.chat_id, &text, &rows)
            .await
    }

    /// Replaces the approval message (and removes its buttons).
    pub async fn approval_closed(&self, message_id: Option<i64>, outcome: &str) {
        let (Some(message_id), Some(target)) = (message_id, self.current_target()) else {
            return;
        };
        let text = format!(
            "{NOTE_PERMISSION_REQUESTED}\n{outcome}\n{LABEL_TIME}{}",
            self.now()
        );
        if let Err(error) = target
            .messenger
            .edit_text(target.chat_id, message_id, &text)
            .await
        {
            log::error!("{error}");
        }
    }
}

/// Direct replies (command answers) use the current target without queuing.
#[async_trait]
impl ChatMessenger for Notifier {
    async fn send_text(&self, chat_id: i64, text: &str) -> AppResult<i64> {
        self.require_target()?
            .messenger
            .send_text(chat_id, text)
            .await
    }

    async fn send_with_buttons(
        &self,
        chat_id: i64,
        text: &str,
        rows: &[Vec<InlineButton>],
    ) -> AppResult<i64> {
        self.require_target()?
            .messenger
            .send_with_buttons(chat_id, text, rows)
            .await
    }

    async fn edit_text(&self, chat_id: i64, message_id: i64, text: &str) -> AppResult<()> {
        self.require_target()?
            .messenger
            .edit_text(chat_id, message_id, text)
            .await
    }

    async fn send_document(
        &self,
        chat_id: i64,
        file_name: &str,
        content: &[u8],
        caption: &str,
    ) -> AppResult<()> {
        self.require_target()?
            .messenger
            .send_document(chat_id, file_name, content, caption)
            .await
    }
}

fn is_retryable(error: &AppError) -> bool {
    matches!(
        error.code(),
        ErrorCode::TelegramUnreachable | ErrorCode::BotTokenMissing | ErrorCode::TelegramConflict
    )
}

fn attachment_name(prefix: &str, task_id: &str) -> String {
    let short: String = task_id.chars().take(SHORT_ID_LEN).collect();
    format!("{prefix}{short}{MARKDOWN_EXTENSION}")
}

fn approval_text(
    workspace: &Workspace,
    provider: ProviderType,
    summary: &str,
    now: &str,
) -> String {
    let mut text = format!(
        "{NOTE_PERMISSION_REQUESTED}\n{LABEL_WORKSPACE}{}\n{LABEL_PROVIDER}{provider}\n{LABEL_TIME}{now}",
        workspace.name
    );
    let summary = summary.trim();
    if !summary.is_empty() {
        text.push_str("\n\n");
        text.push_str(&truncate_chars(summary, PERMISSION_SUMMARY_MAX_CHARS));
    }
    text
}

/// Generic, user-facing reason for an error code (no error body, L3 §11).
pub fn failure_reason(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::WorkspacePathMissing => REASON_WORKSPACE_PATH_MISSING,
        ErrorCode::NoActiveWorkspace => REASON_NO_ACTIVE_WORKSPACE,
        ErrorCode::NoWorkspaceRegistered => REASON_NO_WORKSPACE,
        ErrorCode::WorkspaceNotFound => REASON_WORKSPACE_NOT_FOUND,
        ErrorCode::WorkspaceAlreadyRegistered => REASON_WORKSPACE_ALREADY_REGISTERED,
        ErrorCode::VscodeNotInstalled => REASON_VSCODE_NOT_INSTALLED,
        ErrorCode::VscodeLaunchFailed | ErrorCode::VscodeWindowNotFound => REASON_VSCODE_WINDOW,
        ErrorCode::ProviderNotInstalled => REASON_PROVIDER_NOT_INSTALLED,
        ErrorCode::ProviderNotAuthenticated => REASON_PROVIDER_NOT_AUTHENTICATED,
        ErrorCode::ChatPanelNotFound => REASON_CHAT_PANEL_NOT_FOUND,
        ErrorCode::WorkspaceUntrusted => REASON_WORKSPACE_UNTRUSTED,
        ErrorCode::AccessibilityPermissionMissing => REASON_ACCESSIBILITY,
        ErrorCode::AutomationPermissionMissing => REASON_AUTOMATION,
        ErrorCode::UiStateUnknown => REASON_UI_STATE_UNKNOWN,
        ErrorCode::SessionUnavailable => REASON_SESSION_UNAVAILABLE,
        ErrorCode::SessionClosed => REASON_SESSION_CLOSED,
        ErrorCode::WindowClosed => REASON_WINDOW_CLOSED,
        ErrorCode::ProcessExited => REASON_PROCESS_EXITED,
        ErrorCode::ClipboardFailed | ErrorCode::ResultUnavailable => REASON_CLIPBOARD,
        ErrorCode::ApprovalRejected => REASON_APPROVAL_REJECTED,
        ErrorCode::RecoveryFailed => REASON_RECOVERY,
        ErrorCode::StorageIo | ErrorCode::StorageCorrupt | ErrorCode::StorageUnsupportedSchema => {
            REASON_STORAGE
        }
        ErrorCode::InvalidInput => REASON_INVALID_INPUT,
        _ => REASON_GENERIC,
    }
}

/// Wait helper used by the engine while VS Code opens a window.
pub(crate) async fn sleep_millis(millis: u64) {
    tokio::time::sleep(Duration::from_millis(millis)).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{FixedClock, RecordingMessenger};

    fn workspace() -> Workspace {
        Workspace::new("App", "app", "/work/app", ProviderType::Claude).unwrap()
    }

    async fn delivered(notifier: Arc<Notifier>, messenger: &RecordingMessenger, expected: usize) {
        let (stop_tx, stop_rx) = watch::channel(false);
        let worker = tokio::spawn(notifier.run_outbox(stop_rx));
        for _ in 0..100 {
            if messenger.sent().len() + messenger.documents().len() >= expected {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let _ = stop_tx.send(true);
        let _ = worker.await;
    }

    #[tokio::test]
    async fn long_answer_becomes_markdown_attachment() {
        let messenger = Arc::new(RecordingMessenger::default());
        let notifier = Notifier::new(Arc::new(FixedClock));
        notifier.set_target(Some(messenger.clone()), 42);
        notifier.task_completed(
            &workspace(),
            "abcdef123456",
            &"x".repeat(TELEGRAM_TEXT_LIMIT + 1),
        );
        notifier.task_completed(&workspace(), "abcdef123456", "short answer");
        delivered(notifier, &messenger, 2).await;

        let documents = messenger.documents();
        assert_eq!(documents.len(), 1);
        assert_eq!(documents[0].0, "answer-abcdef12.md");
        let sent = messenger.sent();
        assert_eq!(sent.len(), 1);
        assert!(sent[0].1.ends_with("short answer"));
    }

    #[tokio::test]
    async fn failure_notification_has_generic_reason_only() {
        let messenger = Arc::new(RecordingMessenger::default());
        let notifier = Notifier::new(Arc::new(FixedClock));
        notifier.set_target(Some(messenger.clone()), 42);
        notifier.task_failed("App", ProviderType::Claude, ErrorCode::ChatPanelNotFound);
        delivered(notifier, &messenger, 1).await;
        let text = &messenger.sent()[0].1;
        assert!(text.contains(REASON_CHAT_PANEL_NOT_FOUND));
        assert!(text.contains("Provider: Claude Code"));
        assert!(text.contains("Time: 27 Nov 2026"));
    }
}
