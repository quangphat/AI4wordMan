//! Provider-specific UI drivers (L2 §3.4): only selectors and navigation live
//! here; the shared flow is in `macos::chat`.

mod claude;
mod copilot;

pub(crate) use claude::ClaudeUi;
pub(crate) use copilot::CopilotUi;

use ai4wardman_domain::enums::GenerationState;

use super::ax::AxElement;
use super::query::{Selector, find_all, find_first, text_content};
use crate::constants::ax::{
    ACTIVITY_BAR_ITEM_CLASS, ROLE_BUTTON, ROLE_RADIO_BUTTON, SUBROLE_TAB_BUTTON, VALUE_SELECTED,
};

/// Buttons of a visible permission request.
pub(crate) struct PermissionUi {
    pub summary: String,
    pub approve: AxElement,
    pub reject: AxElement,
}

pub(crate) trait ProviderUi: Send + Sync {
    /// Root element of the chat panel inside a window.
    fn find_panel(&self, window: &AxElement) -> Option<AxElement>;
    fn find_input(&self, panel: &AxElement) -> Option<AxElement>;
    fn find_new_session_button(&self, window: &AxElement, panel: &AxElement) -> Option<AxElement>;
    fn generation_state(&self, panel: &AxElement) -> Option<GenerationState>;
    /// Text of the first user message of the visible session.
    fn first_user_message(&self, panel: &AxElement) -> Option<String>;
    fn session_title(&self, window: &AxElement, panel: &AxElement) -> Option<String>;
    /// Element whose press copies the last response (button or menu item).
    /// May open a menu first; the window is already in front.
    fn prepare_copy(&self, window: &AxElement, panel: &AxElement) -> Option<AxElement>;
    fn permission(&self, panel: &AxElement) -> Option<PermissionUi>;
    /// Opens the session list and returns the entry with this title.
    fn find_session_entry(
        &self,
        window: &AxElement,
        panel: &AxElement,
        title: &str,
    ) -> Option<AxElement>;
    /// Sign-in labels shown instead of a chat input.
    fn sign_in_labels(&self) -> &'static [&'static str];

    /// Whether a tab label belongs to this provider's (already open) panel.
    fn is_panel_tab(&self, label: &str) -> bool;

    /// A view/editor tab that would show this provider's panel, when the
    /// panel exists but another tab is in front (e.g. Copilot Chat and Claude
    /// Code sharing the secondary side bar).
    fn hidden_panel_tab(&self, window: &AxElement) -> Option<AxElement> {
        find_all(
            window,
            &Selector {
                role: Some(ROLE_RADIO_BUTTON),
                subrole: Some(SUBROLE_TAB_BUTTON),
                ..Selector::default()
            },
        )
        .into_iter()
        .find(|(_, info)| {
            !info.has_class(ACTIVITY_BAR_ITEM_CLASS)
                && info.value != VALUE_SELECTED
                && self.is_panel_tab(info.name())
        })
        .map(|(tab, _)| tab)
    }

    /// Shared default: a sign-in button is visible in the window.
    fn sign_in_required(&self, root: &AxElement) -> bool {
        self.sign_in_labels().iter().any(|label| {
            find_first(
                root,
                &Selector {
                    role: Some(ROLE_BUTTON),
                    name_prefix: Some(label),
                    ..Selector::default()
                },
            )
            .is_some()
        })
    }
}

/// Text helper shared by drivers.
pub(crate) fn texts_of(element: Option<AxElement>, max_chars: usize) -> String {
    element
        .map(|element| text_content(&element, max_chars))
        .unwrap_or_default()
}
