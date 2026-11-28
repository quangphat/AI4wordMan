//! Placeholder adapters for platforms without an implementation yet.
//! Windows (UI Automation) is planned for a separate validation phase (L3 §15 Phase 7).

use ai4wardman_application::ports::{
    ChatAutomation, PermissionPrompt, VisibleSession, VscodeController, VscodeWindow, WindowRef,
};
use ai4wardman_domain::enums::{ApprovalDecision, ErrorCode, GenerationState, ProviderType};
use ai4wardman_domain::{AppError, AppResult};

fn unsupported<T>() -> AppResult<T> {
    Err(AppError::new(
        ErrorCode::UnsupportedPlatform,
        "VS Code automation is not implemented on this platform yet",
    ))
}

#[derive(Default)]
pub struct UnsupportedVscodeController;

impl VscodeController for UnsupportedVscodeController {
    fn ensure_permissions(&self) -> AppResult<()> {
        unsupported()
    }
    fn list_windows(&self) -> AppResult<Vec<VscodeWindow>> {
        unsupported()
    }
    fn known_workspace_paths(&self) -> AppResult<Vec<String>> {
        unsupported()
    }
    fn launch_workspace(&self, _project_path: &str) -> AppResult<()> {
        unsupported()
    }
    fn is_process_alive(&self, _pid: u32) -> bool {
        false
    }
    fn window_exists(&self, _window: &WindowRef) -> AppResult<bool> {
        unsupported()
    }
    fn is_provider_installed(&self, _provider: ProviderType) -> bool {
        false
    }
}

#[derive(Default)]
pub struct UnsupportedChatAutomation;

impl ChatAutomation for UnsupportedChatAutomation {
    fn locate_panel(&self, _: &WindowRef, _: ProviderType) -> AppResult<()> {
        unsupported()
    }
    fn create_session(&self, _: &WindowRef, _: ProviderType) -> AppResult<()> {
        unsupported()
    }
    fn submit_prompt(&self, _: &WindowRef, _: ProviderType, _: &str) -> AppResult<()> {
        unsupported()
    }
    fn visible_session(&self, _: &WindowRef, _: ProviderType) -> AppResult<VisibleSession> {
        unsupported()
    }
    fn switch_session(&self, _: &WindowRef, _: ProviderType, _: &str) -> AppResult<bool> {
        unsupported()
    }
    fn generation_state(&self, _: &WindowRef, _: ProviderType) -> AppResult<GenerationState> {
        unsupported()
    }
    fn permission_prompt(
        &self,
        _: &WindowRef,
        _: ProviderType,
    ) -> AppResult<Option<PermissionPrompt>> {
        unsupported()
    }
    fn answer_permission(
        &self,
        _: &WindowRef,
        _: ProviderType,
        _: ApprovalDecision,
    ) -> AppResult<()> {
        unsupported()
    }
    fn copy_last_response(&self, _: &WindowRef, _: ProviderType) -> AppResult<String> {
        unsupported()
    }
}
