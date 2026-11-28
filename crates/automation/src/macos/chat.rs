//! Provider-independent chat automation flow (L3 §6.2-6.6).

use std::collections::HashSet;
use std::sync::Mutex;
use std::thread::sleep;
use std::time::Duration;

use ai4wardman_application::ports::{ChatAutomation, PermissionPrompt, VisibleSession, WindowRef};
use ai4wardman_domain::enums::{ApprovalDecision, ErrorCode, GenerationState, ProviderType};
use ai4wardman_domain::utils::fingerprint::session_fingerprint;
use ai4wardman_domain::utils::time::now_unix_ms;
use ai4wardman_domain::{AppError, AppResult};

use super::ax::AxElement;
use super::clipboard;
use super::input::{
    activate_window, focus, frontmost_pid, paste_and_send, press_escape, press_return,
    restore_frontmost,
};
use super::providers::{ClaudeUi, CopilotUi, ProviderUi};
use super::query::{Selector, find_first};
use super::vscode::resolve_window;
use crate::constants::ax::{ACTION_PRESS, ATTR_MANUAL_ACCESSIBILITY};
use crate::constants::timing::{
    AFTER_SEND_MILLIS, CLIPBOARD_POLL_ATTEMPTS, CLIPBOARD_POLL_MILLIS, NEW_SESSION_WAIT_ATTEMPTS,
    NEW_SESSION_WAIT_MILLIS, PANEL_WAIT_ATTEMPTS, PANEL_WAIT_MILLIS, REVEAL_WAIT_ATTEMPTS,
    UI_SETTLE_MILLIS,
};
use crate::constants::vscode::{CLIPBOARD_SENTINEL_PREFIX, WORKSPACE_TRUST_STATUS_DOM_ID};

/// Live elements for one call.
struct PanelContext {
    pid: i32,
    app: AxElement,
    window: AxElement,
    panel: AxElement,
}

#[derive(Default)]
pub struct MacChatAutomation {
    claude: ClaudeUi,
    copilot: CopilotUi,
    /// VS Code processes whose web accessibility tree has been enabled.
    prepared: Mutex<HashSet<i32>>,
}

fn ui_error(detail: &str) -> AppError {
    AppError::new(ErrorCode::UiStateUnknown, detail)
}

fn pause(millis: u64) {
    sleep(Duration::from_millis(millis));
}

impl MacChatAutomation {
    fn driver(&self, provider: ProviderType) -> &dyn ProviderUi {
        match provider {
            ProviderType::Claude => &self.claude,
            ProviderType::Copilot => &self.copilot,
        }
    }

    /// Electron builds the web content tree only when asked to (once per process).
    fn ensure_web_tree(&self, app: &AxElement, pid: i32) {
        let mut prepared = self
            .prepared
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if prepared.insert(pid) {
            let _ = app.set_bool(ATTR_MANUAL_ACCESSIBILITY, true);
        }
    }

    fn context(&self, window: &WindowRef, provider: ProviderType) -> AppResult<PanelContext> {
        let (app, window_element) = resolve_window(window)?;
        let pid = app.pid().unwrap_or_default();
        self.ensure_web_tree(&app, pid);
        let driver = self.driver(provider);
        let mut attempts = PANEL_WAIT_ATTEMPTS;
        let mut restore_focus = None;
        let mut attempt = 0;
        let found = loop {
            if let Some(panel) = driver.find_panel(&window_element) {
                break Some(panel);
            }
            // The panel is open but behind another tab: show it (this reveals an
            // existing panel, it never opens a new one, L1 §5.3). A webview shown
            // for the first time loads slowly, and only while its window is
            // visible, so the window is brought forward and the wait extended.
            if attempt == 0
                && let Some(tab) = driver.hidden_panel_tab(&window_element)
                && tab.perform(ACTION_PRESS).is_ok()
            {
                restore_focus = Some(frontmost_pid());
                let _ = activate_window(&app, &window_element, pid);
                attempts = REVEAL_WAIT_ATTEMPTS;
            }
            attempt += 1;
            if attempt >= attempts {
                break None;
            }
            pause(PANEL_WAIT_MILLIS);
        };
        if let Some(previous) = restore_focus {
            restore_frontmost(previous, pid);
        }
        if let Some(panel) = found {
            return Ok(PanelContext {
                pid,
                app,
                window: window_element,
                panel,
            });
        }
        let untrusted = find_first(
            &window_element,
            &Selector {
                dom_id: Some(WORKSPACE_TRUST_STATUS_DOM_ID),
                ..Selector::default()
            },
        );
        if untrusted.is_some() {
            Err(AppError::new(
                ErrorCode::WorkspaceUntrusted,
                "folder opened in Restricted Mode",
            ))
        } else if driver.sign_in_required(&window_element) {
            Err(AppError::new(
                ErrorCode::ProviderNotAuthenticated,
                "provider asks to sign in",
            ))
        } else {
            Err(AppError::new(
                ErrorCode::ChatPanelNotFound,
                "chat panel not found in the window",
            ))
        }
    }

    /// Runs `work` with the VS Code window in front, then gives focus back.
    fn in_front<T>(
        &self,
        context: &PanelContext,
        work: impl FnOnce() -> AppResult<T>,
    ) -> AppResult<T> {
        let previous = frontmost_pid();
        activate_window(&context.app, &context.window, context.pid)?;
        let result = work();
        restore_frontmost(previous, context.pid);
        result
    }
}

impl ChatAutomation for MacChatAutomation {
    fn locate_panel(&self, window: &WindowRef, provider: ProviderType) -> AppResult<()> {
        let context = self.context(window, provider)?;
        let driver = self.driver(provider);
        if driver.find_input(&context.panel).is_some() {
            return Ok(());
        }
        if driver.sign_in_required(&context.panel) {
            return Err(AppError::new(
                ErrorCode::ProviderNotAuthenticated,
                "provider asks to sign in",
            ));
        }
        Err(ui_error("chat input not found"))
    }

    fn create_session(&self, window: &WindowRef, provider: ProviderType) -> AppResult<()> {
        let context = self.context(window, provider)?;
        let driver = self.driver(provider);
        let button = driver
            .find_new_session_button(&context.window, &context.panel)
            .ok_or_else(|| ui_error("new-session button not found"))?;
        button.perform(ACTION_PRESS)?;
        for _ in 0..NEW_SESSION_WAIT_ATTEMPTS {
            pause(NEW_SESSION_WAIT_MILLIS);
            if let Ok(fresh) = self.context(window, provider)
                && driver.first_user_message(&fresh.panel).is_none()
                && driver.find_input(&fresh.panel).is_some()
            {
                return Ok(());
            }
        }
        Err(ui_error("new chat session did not open"))
    }

    fn submit_prompt(
        &self,
        window: &WindowRef,
        provider: ProviderType,
        prompt: &str,
    ) -> AppResult<()> {
        let context = self.context(window, provider)?;
        let input = self
            .driver(provider)
            .find_input(&context.panel)
            .ok_or_else(|| ui_error("chat input not found"))?;
        self.in_front(&context, || {
            focus(&context.app, &input)?;
            clipboard::write_text(prompt)?;
            paste_and_send()?;
            pause(AFTER_SEND_MILLIS);
            Ok(())
        })
    }

    fn visible_session(
        &self,
        window: &WindowRef,
        provider: ProviderType,
    ) -> AppResult<VisibleSession> {
        let context = self.context(window, provider)?;
        let driver = self.driver(provider);
        Ok(VisibleSession {
            fingerprint: driver
                .first_user_message(&context.panel)
                .as_deref()
                .and_then(session_fingerprint),
            title: driver.session_title(&context.window, &context.panel),
        })
    }

    fn switch_session(
        &self,
        window: &WindowRef,
        provider: ProviderType,
        title: &str,
    ) -> AppResult<bool> {
        let context = self.context(window, provider)?;
        let driver = self.driver(provider);
        if driver
            .session_title(&context.window, &context.panel)
            .as_deref()
            == Some(title)
        {
            return Ok(true);
        }
        self.in_front(&context, || {
            let Some(entry) = driver.find_session_entry(&context.window, &context.panel, title)
            else {
                // Close the session list we opened.
                let _ = press_escape();
                return Ok(false);
            };
            if entry.perform(ACTION_PRESS).is_err() {
                // List rows without a press action open on Return.
                focus(&context.app, &entry)?;
                press_return()?;
            }
            pause(UI_SETTLE_MILLIS);
            Ok(true)
        })
    }

    fn generation_state(
        &self,
        window: &WindowRef,
        provider: ProviderType,
    ) -> AppResult<GenerationState> {
        let context = self.context(window, provider)?;
        self.driver(provider)
            .generation_state(&context.panel)
            .ok_or_else(|| ui_error("cannot read the generation state"))
    }

    fn permission_prompt(
        &self,
        window: &WindowRef,
        provider: ProviderType,
    ) -> AppResult<Option<PermissionPrompt>> {
        let context = self.context(window, provider)?;
        Ok(self
            .driver(provider)
            .permission(&context.panel)
            .map(|permission| PermissionPrompt {
                summary: permission.summary,
            }))
    }

    fn answer_permission(
        &self,
        window: &WindowRef,
        provider: ProviderType,
        decision: ApprovalDecision,
    ) -> AppResult<()> {
        let context = self.context(window, provider)?;
        let permission = self
            .driver(provider)
            .permission(&context.panel)
            .ok_or_else(|| ui_error("permission request is no longer visible"))?;
        let button = match decision {
            ApprovalDecision::Approve => permission.approve,
            ApprovalDecision::Reject => permission.reject,
        };
        button.perform(ACTION_PRESS)
    }

    fn copy_last_response(&self, window: &WindowRef, provider: ProviderType) -> AppResult<String> {
        let context = self.context(window, provider)?;
        let driver = self.driver(provider);
        // A unique marker proves the clipboard was really replaced by the copy.
        let sentinel = format!("{CLIPBOARD_SENTINEL_PREFIX}{}", now_unix_ms());
        clipboard::write_text(&sentinel)?;
        self.in_front(&context, || {
            let Some(action) = driver.prepare_copy(&context.window, &context.panel) else {
                let _ = press_escape();
                return Err(AppError::new(
                    ErrorCode::ResultUnavailable,
                    "copy action not found",
                ));
            };
            action.perform(ACTION_PRESS)?;
            for _ in 0..CLIPBOARD_POLL_ATTEMPTS {
                pause(CLIPBOARD_POLL_MILLIS);
                let text = clipboard::read_text().unwrap_or_default();
                if text != sentinel && !text.trim().is_empty() {
                    return Ok(text);
                }
            }
            Err(AppError::new(
                ErrorCode::ResultUnavailable,
                "clipboard did not change after the copy action",
            ))
        })
    }
}
