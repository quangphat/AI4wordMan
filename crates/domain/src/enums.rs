//! Every backend enum lives in this single file (project convention, see CLAUDE.md).
//!
//! Sections: Provider · Task · Approval · Secrets · Tasks & sessions ·
//! Telegram commands & callbacks · Errors.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::constants::callbacks::{
    CALLBACK_APPROVAL, CALLBACK_APPROVE_SUFFIX, CALLBACK_REGISTER_PROVIDER, CALLBACK_REJECT_SUFFIX,
    CALLBACK_SELECT_WORKSPACE,
};
use crate::constants::security::TELEGRAM_BOT_TOKEN_ACCOUNT;
use crate::errors::AppError;

// ---------------------------------------------------------------------------
// Provider
// ---------------------------------------------------------------------------

/// AI chat provider automated inside VS Code (L3 §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderType {
    Claude,
    Copilot,
}

impl ProviderType {
    pub const ALL: [ProviderType; 2] = [ProviderType::Claude, ProviderType::Copilot];

    /// Stable identifier used in JSON and Telegram commands (`/ai claude`).
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderType::Claude => "claude",
            ProviderType::Copilot => "copilot",
        }
    }

    /// Human-readable name for UI and notifications.
    pub fn display_name(self) -> &'static str {
        match self {
            ProviderType::Claude => "Claude Code",
            ProviderType::Copilot => "GitHub Copilot Chat",
        }
    }
}

impl fmt::Display for ProviderType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

impl FromStr for ProviderType {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let normalized = value.trim();
        ProviderType::ALL
            .into_iter()
            .find(|provider| provider.as_str().eq_ignore_ascii_case(normalized))
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::InvalidInput,
                    format!("unknown provider '{normalized}'"),
                )
            })
    }
}

// ---------------------------------------------------------------------------
// Task
// ---------------------------------------------------------------------------

/// Task lifecycle state (L2 §8, L3 §2.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskState {
    Created,
    Resolving,
    Preparing,
    Submitted,
    Running,
    AwaitingApproval,
    Collecting,
    Completed,
    CompletedResultUnavailable,
    Failed,
}

impl TaskState {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            TaskState::Completed | TaskState::CompletedResultUnavailable | TaskState::Failed
        )
    }
}

// ---------------------------------------------------------------------------
// Approval
// ---------------------------------------------------------------------------

/// Provider permission request state (L3 §2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalState {
    Pending,
    Approved,
    Rejected,
    Cancelled,
}

/// Action chosen by the user via the Telegram Approve/Reject buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApprovalDecision {
    Approve,
    Reject,
}

impl ApprovalDecision {
    pub fn resulting_state(self) -> ApprovalState {
        match self {
            ApprovalDecision::Approve => ApprovalState::Approved,
            ApprovalDecision::Reject => ApprovalState::Rejected,
        }
    }
}

// ---------------------------------------------------------------------------
// Secrets
// ---------------------------------------------------------------------------

/// Secrets kept in the OS secret store (macOS Keychain), never in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecretKey {
    TelegramBotToken,
}

impl SecretKey {
    pub fn account(self) -> &'static str {
        match self {
            SecretKey::TelegramBotToken => TELEGRAM_BOT_TOKEN_ACCOUNT,
        }
    }
}

// ---------------------------------------------------------------------------
// Tasks & sessions
// ---------------------------------------------------------------------------

/// Generation state of the visible Provider chat session (L3 §6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GenerationState {
    Idle,
    Generating,
}

/// Which chat session a new Task is submitted to (L1 §5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TaskMode {
    /// `/new`: always open a new chat session.
    NewSession,
    /// Normal message after completion: continue the most recently created session.
    ContinueLatest,
}

// ---------------------------------------------------------------------------
// Telegram commands & callbacks
// ---------------------------------------------------------------------------

/// Telegram command understood by the Command Router (L3 §4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BotCommand {
    Start,
    Help,
    Projects,
    /// `/list`: registered Workspaces with their folder paths.
    List,
    /// `/register` with an optional absolute path written after the command.
    Register(Option<String>),
    /// `/new` with an optional prompt written after the command.
    New(Option<String>),
    Ai(ProviderType),
}

/// Result of parsing one incoming Telegram text message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedInput {
    Command(BotCommand),
    /// Natural-language task message.
    Text(String),
    /// Known command with wrong arguments; carries the usage hint.
    InvalidUsage(&'static str),
    UnknownCommand(String),
    Empty,
}

/// Payload of an Inline Keyboard button (Telegram limits it to 64 bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallbackAction {
    SelectWorkspace(String),
    Approval {
        approval_id: String,
        decision: ApprovalDecision,
    },
    RegisterWithProvider(ProviderType),
}

impl CallbackAction {
    pub fn encode(&self) -> String {
        match self {
            CallbackAction::SelectWorkspace(id) => format!("{CALLBACK_SELECT_WORKSPACE}{id}"),
            CallbackAction::Approval {
                approval_id,
                decision,
            } => {
                let suffix = match decision {
                    ApprovalDecision::Approve => CALLBACK_APPROVE_SUFFIX,
                    ApprovalDecision::Reject => CALLBACK_REJECT_SUFFIX,
                };
                format!("{CALLBACK_APPROVAL}{approval_id}{suffix}")
            }
            CallbackAction::RegisterWithProvider(provider) => {
                format!("{CALLBACK_REGISTER_PROVIDER}{}", provider.as_str())
            }
        }
    }

    pub fn decode(data: &str) -> Option<Self> {
        if let Some(id) = data.strip_prefix(CALLBACK_SELECT_WORKSPACE) {
            return (!id.is_empty()).then(|| CallbackAction::SelectWorkspace(id.to_string()));
        }
        if let Some(rest) = data.strip_prefix(CALLBACK_APPROVAL) {
            let (approval_id, decision) =
                if let Some(id) = rest.strip_suffix(CALLBACK_APPROVE_SUFFIX) {
                    (id, ApprovalDecision::Approve)
                } else {
                    (
                        rest.strip_suffix(CALLBACK_REJECT_SUFFIX)?,
                        ApprovalDecision::Reject,
                    )
                };
            return (!approval_id.is_empty()).then(|| CallbackAction::Approval {
                approval_id: approval_id.to_string(),
                decision,
            });
        }
        if let Some(provider) = data.strip_prefix(CALLBACK_REGISTER_PROVIDER) {
            return provider
                .parse()
                .ok()
                .map(CallbackAction::RegisterWithProvider);
        }
        None
    }
}

/// A notification waiting in the outbox until Telegram accepts it (L3 §8.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutboundMessage {
    Text(String),
    Document {
        file_name: String,
        content: Vec<u8>,
        caption: String,
    },
}

/// Step of the conversational `/register` flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistrationStep {
    AwaitingPath,
    AwaitingProvider { path: String },
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

macro_rules! error_codes {
    ($($(#[$doc:meta])* $variant:ident => $text:literal),* $(,)?) => {
        /// Stable error codes written to the error log (L2 §6, L3 §12) and
        /// mapped to generic user notifications (L3 §11).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
        pub enum ErrorCode {
            $($(#[$doc])* $variant),*
        }

        impl ErrorCode {
            pub fn as_str(self) -> &'static str {
                match self {
                    $(ErrorCode::$variant => $text),*
                }
            }
        }
    };
}

error_codes! {
    // Storage
    DataDirUnavailable => "DATA_DIR_UNAVAILABLE",
    StorageIo => "STORAGE_IO",
    StorageCorrupt => "STORAGE_CORRUPT",
    StorageUnsupportedSchema => "STORAGE_UNSUPPORTED_SCHEMA",
    // Secrets
    KeychainAccess => "KEYCHAIN_ACCESS",
    // Configuration / input
    InvalidInput => "INVALID_INPUT",
    BotTokenMissing => "BOT_TOKEN_MISSING",
    AllowedUserMissing => "ALLOWED_USER_MISSING",
    // Telegram
    TelegramUnauthorized => "TELEGRAM_UNAUTHORIZED",
    TelegramConflict => "TELEGRAM_CONFLICT",
    TelegramUnreachable => "TELEGRAM_UNREACHABLE",
    TelegramApi => "TELEGRAM_API",
    // Workspaces
    NoWorkspaceRegistered => "NO_WORKSPACE_REGISTERED",
    NoActiveWorkspace => "NO_ACTIVE_WORKSPACE",
    WorkspaceNotFound => "WORKSPACE_NOT_FOUND",
    WorkspacePathMissing => "WORKSPACE_PATH_MISSING",
    WorkspaceAlreadyRegistered => "WORKSPACE_ALREADY_REGISTERED",
    // VS Code & UI automation
    VscodeNotInstalled => "VSCODE_NOT_INSTALLED",
    VscodeLaunchFailed => "VSCODE_LAUNCH_FAILED",
    VscodeWindowNotFound => "VSCODE_WINDOW_NOT_FOUND",
    ProviderNotInstalled => "PROVIDER_NOT_INSTALLED",
    ProviderNotAuthenticated => "PROVIDER_NOT_AUTHENTICATED",
    ChatPanelNotFound => "CHAT_PANEL_NOT_FOUND",
    WorkspaceUntrusted => "WORKSPACE_UNTRUSTED",
    AccessibilityPermissionMissing => "ACCESSIBILITY_PERMISSION_MISSING",
    AutomationPermissionMissing => "AUTOMATION_PERMISSION_MISSING",
    UiStateUnknown => "UI_STATE_UNKNOWN",
    SessionUnavailable => "SESSION_UNAVAILABLE",
    SessionClosed => "SESSION_CLOSED",
    WindowClosed => "WINDOW_CLOSED",
    ProcessExited => "PROCESS_EXITED",
    ClipboardFailed => "CLIPBOARD_FAILED",
    ResultUnavailable => "RESULT_UNAVAILABLE",
    // Tasks & approvals
    TaskNotFound => "TASK_NOT_FOUND",
    ApprovalNotFound => "APPROVAL_NOT_FOUND",
    ApprovalRejected => "APPROVAL_REJECTED",
    RecoveryFailed => "RECOVERY_FAILED",
    // Updates
    UpdateFailed => "UPDATE_FAILED",
    UpdateIntegrity => "UPDATE_INTEGRITY",
    // Platform
    UnsupportedPlatform => "UNSUPPORTED_PLATFORM",
    // Domain rules
    InvalidStateTransition => "INVALID_STATE_TRANSITION",
    // Fallback
    Internal => "INTERNAL",
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_parses_case_insensitively() {
        assert_eq!(
            "Claude".parse::<ProviderType>().unwrap(),
            ProviderType::Claude
        );
        assert_eq!(
            " copilot ".parse::<ProviderType>().unwrap(),
            ProviderType::Copilot
        );
        assert_eq!(
            "gemini".parse::<ProviderType>().unwrap_err().code(),
            ErrorCode::InvalidInput
        );
    }

    #[test]
    fn enums_serialize_to_documented_json_values() {
        assert_eq!(serde_json_like(ProviderType::Copilot), "\"copilot\"");
        assert_eq!(
            serde_json_like(TaskState::CompletedResultUnavailable),
            "\"completed_result_unavailable\""
        );
        assert_eq!(serde_json_like(ApprovalState::Pending), "\"pending\"");
    }

    #[test]
    fn terminal_states() {
        assert!(TaskState::Completed.is_terminal());
        assert!(TaskState::Failed.is_terminal());
        assert!(!TaskState::AwaitingApproval.is_terminal());
    }

    #[test]
    fn callback_actions_round_trip_within_telegram_limit() {
        let id = "0f8fad5b-d9cb-469f-a165-70867728950e".to_string();
        let actions = [
            CallbackAction::SelectWorkspace(id.clone()),
            CallbackAction::Approval {
                approval_id: id.clone(),
                decision: ApprovalDecision::Approve,
            },
            CallbackAction::Approval {
                approval_id: id,
                decision: ApprovalDecision::Reject,
            },
            CallbackAction::RegisterWithProvider(ProviderType::Copilot),
        ];
        for action in actions {
            let encoded = action.encode();
            assert!(encoded.len() <= 64, "{encoded}");
            assert_eq!(CallbackAction::decode(&encoded), Some(action));
        }
        assert_eq!(CallbackAction::decode("ap:"), None);
        assert_eq!(CallbackAction::decode("garbage"), None);
    }

    fn serde_json_like<T: Serialize>(value: T) -> String {
        serde_json::to_string(&value).unwrap()
    }
}
