//! AI4WardMan VS Code UI automation (L2 §3.4-3.5, L3 §5-6).
//!
//! Automates the existing Claude Code and GitHub Copilot Chat UIs through the
//! macOS Accessibility API, CGEvent keystrokes and the system clipboard. All
//! OS specifics stay in this crate behind the application's automation ports.

mod constants;
pub mod storage_discovery;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod unsupported;

use std::sync::Arc;

use ai4wardman_application::ports::{ChatAutomation, VscodeController};

/// Platform adapters for the automation ports.
pub struct PlatformAutomation {
    pub vscode: Arc<dyn VscodeController>,
    pub chat: Arc<dyn ChatAutomation>,
}

#[cfg(target_os = "macos")]
pub fn platform_automation() -> PlatformAutomation {
    PlatformAutomation {
        vscode: Arc::new(macos::MacVscodeController),
        chat: Arc::new(macos::MacChatAutomation::default()),
    }
}

#[cfg(not(target_os = "macos"))]
pub fn platform_automation() -> PlatformAutomation {
    PlatformAutomation {
        vscode: Arc::new(unsupported::UnsupportedVscodeController),
        chat: Arc::new(unsupported::UnsupportedChatAutomation),
    }
}

/// Shows the system Accessibility dialog if permission is missing; the user
/// grants it manually. Returns whether the app is already trusted.
#[cfg(target_os = "macos")]
pub fn request_accessibility_permission() -> bool {
    macos::ax::request_trust_prompt()
}

#[cfg(not(target_os = "macos"))]
pub fn request_accessibility_permission() -> bool {
    false
}
