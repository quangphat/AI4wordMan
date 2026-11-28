//! Ports for VS Code and Provider chat UI automation (L3 §5).
//!
//! All methods are synchronous (Accessibility calls block); the Task engine
//! runs them on blocking threads while holding the Window UI / Clipboard locks.

use ai4wardman_domain::AppResult;
use ai4wardman_domain::enums::{ApprovalDecision, GenerationState, ProviderType};

/// Runtime identity of one VS Code window.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WindowRef {
    /// Stable for the window's lifetime (CGWindowID on macOS).
    pub window_id: String,
    pub pid: u32,
}

/// A VS Code window as seen by discovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VscodeWindow {
    pub window: WindowRef,
    pub title: String,
    /// Path of the active editor file, when the OS exposes it.
    pub document_path: Option<String>,
}

/// The session currently shown in a Provider chat panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VisibleSession {
    /// Fingerprint of its first user message (`None` for an empty session).
    pub fingerprint: Option<String>,
    pub title: Option<String>,
}

/// A permission request shown by the Provider UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionPrompt {
    /// Short human-readable description of what is requested.
    pub summary: String,
}

pub trait VscodeController: Send + Sync {
    /// Accessibility permission must be granted manually (L2 §9).
    fn ensure_permissions(&self) -> AppResult<()>;

    /// Open VS Code Stable windows, most recently used first.
    fn list_windows(&self) -> AppResult<Vec<VscodeWindow>>;

    /// Folder paths VS Code reports as currently/recently open (discovery).
    fn known_workspace_paths(&self) -> AppResult<Vec<String>>;

    /// Opens the folder in VS Code (new window or focus an existing one).
    fn launch_workspace(&self, project_path: &str) -> AppResult<()>;

    fn is_process_alive(&self, pid: u32) -> bool;

    fn window_exists(&self, window: &WindowRef) -> AppResult<bool>;

    fn is_provider_installed(&self, provider: ProviderType) -> bool;
}

pub trait ChatAutomation: Send + Sync {
    /// Fails with `ChatPanelNotFound` / `ProviderNotAuthenticated`.
    fn locate_panel(&self, window: &WindowRef, provider: ProviderType) -> AppResult<()>;

    fn create_session(&self, window: &WindowRef, provider: ProviderType) -> AppResult<()>;

    /// Clipboard write + paste + send. Caller holds Window UI + Clipboard locks.
    fn submit_prompt(
        &self,
        window: &WindowRef,
        provider: ProviderType,
        prompt: &str,
    ) -> AppResult<()>;

    fn visible_session(
        &self,
        window: &WindowRef,
        provider: ProviderType,
    ) -> AppResult<VisibleSession>;

    /// Shows the session with this title; `Ok(false)` if it is not listed.
    fn switch_session(
        &self,
        window: &WindowRef,
        provider: ProviderType,
        title: &str,
    ) -> AppResult<bool>;

    fn generation_state(
        &self,
        window: &WindowRef,
        provider: ProviderType,
    ) -> AppResult<GenerationState>;

    fn permission_prompt(
        &self,
        window: &WindowRef,
        provider: ProviderType,
    ) -> AppResult<Option<PermissionPrompt>>;

    fn answer_permission(
        &self,
        window: &WindowRef,
        provider: ProviderType,
        decision: ApprovalDecision,
    ) -> AppResult<()>;

    /// Copies the last response via the Provider UI + Clipboard (never the
    /// Accessibility tree). Caller holds Window UI + Clipboard locks.
    fn copy_last_response(&self, window: &WindowRef, provider: ProviderType) -> AppResult<String>;
}
