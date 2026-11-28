//! VS Code built-in Chat view (GitHub Copilot Chat) driver.
//! Validated end to end on VS Code 1.146 (see docs/decisions/0005).

use std::thread::sleep;
use std::time::Duration;

use ai4wardman_domain::enums::GenerationState;

use super::{PermissionUi, ProviderUi, texts_of};
use crate::constants::ax::{
    ACTION_PRESS, ACTION_SHOW_MENU, ROLE_BUTTON, ROLE_MENU_ITEM, ROLE_STATIC_TEXT, ROLE_TEXT_AREA,
};
use crate::constants::copilot::*;
use crate::constants::timing::MENU_OPEN_MILLIS;
use crate::macos::ax::AxElement;
use crate::macos::query::{Selector, find_all, find_first, label_of, text_content};

const SUMMARY_MAX_CHARS: usize = 800;
/// Enough rendered text to cover the fingerprint prefix even with Markdown.
const MESSAGE_MAX_CHARS: usize = 2_000;
const TITLE_MAX_CHARS: usize = 400;

#[derive(Default)]
pub(crate) struct CopilotUi;

impl CopilotUi {
    fn class(class: &str) -> Selector<'_> {
        Selector {
            class: Some(class),
            ..Selector::default()
        }
    }

    fn session_picker(window: &AxElement) -> Option<AxElement> {
        find_first(
            window,
            &Selector {
                description: Some(SESSION_PICKER_DESCRIPTION),
                ..Selector::default()
            },
        )
    }
}

impl ProviderUi for CopilotUi {
    fn find_panel(&self, window: &AxElement) -> Option<AxElement> {
        let view = find_first(
            window,
            &Selector {
                dom_id: Some(PANEL_DOM_ID),
                ..Selector::default()
            },
        );
        // Chat view in the secondary side bar, else a chat editor anywhere.
        view.and_then(|view| find_first(&view, &Self::class(SESSION_CLASS)))
            .or_else(|| find_first(window, &Self::class(SESSION_CLASS)))
    }

    fn find_input(&self, panel: &AxElement) -> Option<AxElement> {
        let container = find_first(panel, &Self::class(INPUT_CONTAINER_CLASS))?;
        find_first(
            &container,
            &Selector {
                role: Some(ROLE_TEXT_AREA),
                ..Selector::default()
            },
        )
    }

    fn find_new_session_button(&self, window: &AxElement, _panel: &AxElement) -> Option<AxElement> {
        find_first(
            window,
            &Selector {
                role: Some(ROLE_BUTTON),
                class: Some(NEW_CHAT_ICON_CLASS),
                description_prefix: Some(NEW_CHAT_DESCRIPTION_PREFIX),
                ..Selector::default()
            },
        )
    }

    fn generation_state(&self, panel: &AxElement) -> Option<GenerationState> {
        let buttons = find_all(
            panel,
            &Selector {
                role: Some(ROLE_BUTTON),
                ..Selector::default()
            },
        );
        let busy = buttons.iter().any(|(_, info)| {
            info.has_class(CANCEL_ICON_CLASS)
                || CANCEL_DESCRIPTION_PREFIXES
                    .iter()
                    .any(|prefix| info.description.starts_with(prefix))
        });
        if busy {
            return Some(GenerationState::Generating);
        }
        buttons
            .iter()
            .any(|(_, info)| info.description.starts_with(SEND_DESCRIPTION_PREFIX))
            .then_some(GenerationState::Idle)
    }

    fn first_user_message(&self, panel: &AxElement) -> Option<String> {
        let request = find_first(panel, &Self::class(REQUEST_CLASS))?;
        let text = text_content(&request, MESSAGE_MAX_CHARS);
        let text = if text.trim().is_empty() {
            request.info().name().to_string()
        } else {
            text
        };
        (!text.trim().is_empty()).then_some(text)
    }

    fn session_title(&self, window: &AxElement, _panel: &AxElement) -> Option<String> {
        // The button shows an agent label ("Copilot") plus the title: keep the longest text.
        let picker = Self::session_picker(window)?;
        find_all(
            &picker,
            &Selector {
                role: Some(ROLE_STATIC_TEXT),
                ..Selector::default()
            },
        )
        .into_iter()
        .map(|(_, info)| info.value.trim().to_string())
        .max_by_key(|text| text.chars().count())
        .filter(|title| !title.is_empty())
    }

    fn prepare_copy(&self, window: &AxElement, panel: &AxElement) -> Option<AxElement> {
        let row = find_all(panel, &Self::class(RESPONSE_ROW_CLASS))
            .into_iter()
            .filter(|(_, info)| info.has_class(LIST_ROW_CLASS))
            .map(|(row, _)| row)
            .next_back()?;
        row.perform(ACTION_SHOW_MENU).ok()?;
        sleep(Duration::from_millis(MENU_OPEN_MILLIS));
        let items = find_all(
            window,
            &Selector {
                role: Some(ROLE_MENU_ITEM),
                ..Selector::default()
            },
        );
        COPY_MENU_LABELS.iter().find_map(|label| {
            items
                .iter()
                .find(|(item, info)| label_of(item, info) == *label)
                .map(|(item, _)| item.clone())
        })
    }

    fn permission(&self, panel: &AxElement) -> Option<PermissionUi> {
        // The newest confirmation that still offers buttons.
        let confirmations = find_all(panel, &Self::class(CONFIRMATION_CLASS));
        confirmations.into_iter().rev().find_map(|(widget, _)| {
            let buttons_area = find_first(&widget, &Self::class(CONFIRMATION_BUTTONS_CLASS))?;
            let buttons: Vec<(AxElement, String)> = find_all(
                &buttons_area,
                &Selector {
                    role: Some(ROLE_BUTTON),
                    ..Selector::default()
                },
            )
            .into_iter()
            .map(|(element, info)| {
                let label = label_of(&element, &info);
                (element, label)
            })
            .filter(|(_, label)| !label.is_empty())
            .collect();
            let is_reject = |label: &str| {
                REJECT_LABEL_PREFIXES
                    .iter()
                    .any(|prefix| label.starts_with(prefix))
            };
            let reject = buttons
                .iter()
                .find(|(_, label)| is_reject(label))?
                .0
                .clone();
            let approve = buttons
                .iter()
                .find(|(_, label)| !is_reject(label))?
                .0
                .clone();
            let title = find_first(&widget, &Self::class(CONFIRMATION_TITLE_CLASS));
            let message = find_first(&widget, &Self::class(CONFIRMATION_MESSAGE_CLASS));
            let summary = [
                texts_of(title, SUMMARY_MAX_CHARS),
                texts_of(message, SUMMARY_MAX_CHARS),
            ]
            .into_iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
            Some(PermissionUi {
                summary,
                approve,
                reject,
            })
        })
    }

    fn find_session_entry(
        &self,
        window: &AxElement,
        _panel: &AxElement,
        title: &str,
    ) -> Option<AxElement> {
        let matches = |element: &AxElement| text_content(element, TITLE_MAX_CHARS).contains(title);
        // Empty session: the inline "Agent Sessions" list is visible.
        if let Some((row, _)) = find_all(window, &Self::class(SESSION_ROW_CLASS))
            .into_iter()
            .find(|(row, _)| matches(row))
        {
            return Some(row);
        }
        // Otherwise the title button opens a quick pick of sessions.
        let picker = Self::session_picker(window)?;
        picker.perform(ACTION_PRESS).ok()?;
        sleep(Duration::from_millis(MENU_OPEN_MILLIS));
        find_all(window, &Self::class(QUICK_PICK_ENTRY_CLASS))
            .into_iter()
            .find(|(entry, _)| matches(entry))
            .map(|(entry, _)| entry)
    }

    fn sign_in_labels(&self) -> &'static [&'static str] {
        SIGN_IN_LABELS
    }

    fn is_panel_tab(&self, label: &str) -> bool {
        label == PANEL_TAB_LABEL || label.starts_with(PANEL_TAB_SHORTCUT_PREFIX)
    }
}
