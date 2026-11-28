//! Claude Code extension webview driver.

use std::thread::sleep;
use std::time::Duration;

use ai4wardman_domain::enums::GenerationState;

use super::{PermissionUi, ProviderUi, texts_of};
use crate::constants::ax::{
    ACTION_PRESS, ATTR_PARENT, ROLE_BUTTON, ROLE_GROUP, ROLE_HEADING, ROLE_TEXT_AREA,
    SUBROLE_DOCUMENT_ARTICLE,
};
use crate::constants::claude::*;
use crate::constants::timing::UI_SETTLE_MILLIS;
use crate::macos::ax::AxElement;
use crate::macos::query::{Selector, find_all, find_first, find_last, label_of, text_content};

const SUMMARY_MAX_CHARS: usize = 800;
/// Enough rendered text to cover the fingerprint prefix.
const MESSAGE_MAX_CHARS: usize = 2_000;
/// How far up from the conversation region the webview root may be.
const ROOT_SEARCH_DEPTH: usize = 12;

#[derive(Default)]
pub(crate) struct ClaudeUi;

impl ClaudeUi {
    fn button<'a>(description: &'a str) -> Selector<'a> {
        Selector {
            role: Some(ROLE_BUTTON),
            description: Some(description),
            ..Selector::default()
        }
    }
}

impl ProviderUi for ClaudeUi {
    fn find_panel(&self, window: &AxElement) -> Option<AxElement> {
        // The composer exists in every state (an empty session has no
        // conversation region yet); the conversation region is a fallback.
        let anchor = find_first(
            window,
            &Selector {
                role: Some(ROLE_TEXT_AREA),
                description: Some(INPUT_DESCRIPTION),
                ..Selector::default()
            },
        )
        .or_else(|| {
            find_first(
                window,
                &Selector {
                    description: Some(CONVERSATION_DESCRIPTION),
                    ..Selector::default()
                },
            )
        })?;
        // Walk up to the webview root that holds header, conversation and composer.
        let mut current = anchor;
        for _ in 0..ROOT_SEARCH_DEPTH {
            let parent = current.element(ATTR_PARENT)?;
            if parent.info().dom_id == PANEL_ROOT_DOM_ID {
                return Some(parent);
            }
            current = parent;
        }
        None
    }

    fn find_input(&self, panel: &AxElement) -> Option<AxElement> {
        find_first(
            panel,
            &Selector {
                role: Some(ROLE_TEXT_AREA),
                description: Some(INPUT_DESCRIPTION),
                ..Selector::default()
            },
        )
    }

    fn find_new_session_button(&self, _window: &AxElement, panel: &AxElement) -> Option<AxElement> {
        find_first(panel, &Self::button(NEW_SESSION_DESCRIPTION))
    }

    fn generation_state(&self, panel: &AxElement) -> Option<GenerationState> {
        let (_, info) = find_all(
            panel,
            &Selector {
                role: Some(ROLE_BUTTON),
                class_prefix: Some(SEND_BUTTON_CLASS_PREFIX),
                ..Selector::default()
            },
        )
        .pop()?;
        match info.name() {
            SEND_LABEL_BUSY => Some(GenerationState::Generating),
            SEND_LABEL_IDLE => Some(GenerationState::Idle),
            _ => None,
        }
    }

    fn first_user_message(&self, panel: &AxElement) -> Option<String> {
        let turn = find_first(
            panel,
            &Selector {
                role: Some(ROLE_GROUP),
                subrole: Some(SUBROLE_DOCUMENT_ARTICLE),
                description: Some(USER_MESSAGE_DESCRIPTION),
                ..Selector::default()
            },
        )?;
        let body = find_first(
            &turn,
            &Selector {
                class_prefix: Some(USER_BODY_CLASS_PREFIX),
                ..Selector::default()
            },
        )
        .map(|body| text_content(&body, MESSAGE_MAX_CHARS))
        .filter(|text| !text.trim().is_empty());
        if body.is_some() {
            return body;
        }
        let heading = find_first(
            &turn,
            &Selector {
                role: Some(ROLE_HEADING),
                name_prefix: Some(USER_HEADING_PREFIX),
                ..Selector::default()
            },
        )?;
        let info = heading.info();
        info.name()
            .strip_prefix(USER_HEADING_PREFIX)
            .map(str::to_string)
    }

    fn session_title(&self, _window: &AxElement, panel: &AxElement) -> Option<String> {
        let (_, info) = find_all(
            panel,
            &Selector {
                role: Some(ROLE_BUTTON),
                class_prefix: Some(TITLE_CLASS_PREFIX),
                ..Selector::default()
            },
        )
        .into_iter()
        .next()?;
        let title = info.name().trim().to_string();
        (!title.is_empty() && !PLACEHOLDER_TITLES.contains(&title.as_str())).then_some(title)
    }

    fn prepare_copy(&self, _window: &AxElement, panel: &AxElement) -> Option<AxElement> {
        find_last(panel, &Self::button(COPY_RESPONSE_DESCRIPTION))
    }

    fn permission(&self, panel: &AxElement) -> Option<PermissionUi> {
        let container = find_first(
            panel,
            &Selector {
                class_prefix: Some(PERMISSION_CONTAINER_CLASS_PREFIX),
                ..Selector::default()
            },
        )?;
        let buttons = find_all(
            &container,
            &Selector {
                role: Some(ROLE_BUTTON),
                ..Selector::default()
            },
        );
        let labelled: Vec<(AxElement, String)> = buttons
            .into_iter()
            .map(|(element, info)| {
                let label = label_of(&element, &info);
                (element, label)
            })
            .collect();
        // Prefer the plain "Yes" (one-time approval) over "Yes, and don't ask again".
        let approve = labelled
            .iter()
            .find(|(_, label)| label == APPROVE_LABEL)
            .or_else(|| {
                labelled
                    .iter()
                    .find(|(_, label)| label.starts_with(APPROVE_LABEL))
            })?
            .0
            .clone();
        let reject = labelled
            .iter()
            .find(|(_, label)| label == REJECT_LABEL)
            .or_else(|| {
                labelled
                    .iter()
                    .find(|(_, label)| label.starts_with(REJECT_LABEL))
            })?
            .0
            .clone();
        let header = find_first(
            &container,
            &Selector {
                class_prefix: Some(PERMISSION_HEADER_CLASS_PREFIX),
                ..Selector::default()
            },
        );
        let content = find_first(
            &container,
            &Selector {
                class_prefix: Some(PERMISSION_CONTENT_CLASS_PREFIX),
                ..Selector::default()
            },
        );
        let summary = [
            texts_of(header, SUMMARY_MAX_CHARS),
            texts_of(content, SUMMARY_MAX_CHARS),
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
    }

    fn find_session_entry(
        &self,
        window: &AxElement,
        panel: &AxElement,
        title: &str,
    ) -> Option<AxElement> {
        let history = find_first(panel, &Self::button(SESSION_HISTORY_DESCRIPTION))?;
        history.perform(ACTION_PRESS).ok()?;
        sleep(Duration::from_millis(UI_SETTLE_MILLIS));
        // The history popover is rendered outside the panel root.
        find_all(
            window,
            &Selector {
                class_prefix: Some(SESSION_ITEM_CLASS_PREFIX),
                ..Selector::default()
            },
        )
        .into_iter()
        .find(|(item, _)| {
            find_first(
                item,
                &Selector {
                    class_prefix: Some(SESSION_NAME_CLASS_PREFIX),
                    ..Selector::default()
                },
            )
            .map(|name| label_of(&name, &name.info()) == title)
            .unwrap_or_else(|| text_content(item, 400).starts_with(title))
        })
        .map(|(item, _)| item)
    }

    fn sign_in_labels(&self) -> &'static [&'static str] {
        SIGN_IN_LABELS
    }

    fn is_panel_tab(&self, label: &str) -> bool {
        label == PANEL_TAB_LABEL || label.starts_with(PANEL_EDITOR_TAB_PREFIX)
    }
}
