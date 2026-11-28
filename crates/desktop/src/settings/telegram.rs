//! Telegram card: a one-line summary once configured, the form while editing.

use iced::widget::{Column, column, row};
use iced::{Alignment, Element, Length};

use super::components::{
    action_button, card, dot, field, hint, link_button, section as titled, separator, spread,
    strong, text_input,
};
use super::status::Connection;
use super::view::SettingsView;
use crate::app::Message;
use crate::constants::labels::{
    BUTTON_CANCEL, BUTTON_EDIT, BUTTON_SAVE, BUTTON_TEST_CONNECTION, BUTTON_TESTING,
    HINT_ALLOWED_USER_ID, HINT_TELEGRAM_SETUP, HINT_TOKEN_MISSING, HINT_TOKEN_STORED,
    LABEL_ALLOWED_USER_ID, LABEL_BOT_TOKEN, PLACEHOLDER_ALLOWED_USER_ID, PLACEHOLDER_BOT_TOKEN_NEW,
    PLACEHOLDER_BOT_TOKEN_STORED, SECTION_TELEGRAM, SUMMARY_CHECKING, SUMMARY_CONFIGURED,
    SUMMARY_CONNECTED_PREFIX, SUMMARY_TOKEN_SUFFIX, SUMMARY_USER_PREFIX,
};
use crate::constants::layout::{BUTTON_SPACING, LINE_SPACING, ROW_SPACING, STACK_SPACING};
use crate::infrastructures::styles::{self, Tint};

pub fn section<'a>(model: &SettingsView<'a>) -> Element<'a, Message> {
    let content = if model.configured() && !model.editing_telegram {
        summary(model)
    } else {
        editor(model)
    };
    titled(SECTION_TELEGRAM, None, card(content))
}

fn summary<'a>(model: &SettingsView<'a>) -> Element<'a, Message> {
    let (tint, title) = match model.connection {
        Connection::Connected(bot) => (Tint::Success, format!("{SUMMARY_CONNECTED_PREFIX}{bot}")),
        Connection::Checking => (Tint::Muted, SUMMARY_CHECKING.to_string()),
        Connection::Failed(reason) => (Tint::Danger, reason.clone()),
        Connection::Unknown => (Tint::Muted, SUMMARY_CONFIGURED.to_string()),
    };
    let user = model
        .saved
        .and_then(|saved| saved.allowed_telegram_user_id)
        .map(|id| id.to_string())
        .unwrap_or_default();
    row![
        dot(tint),
        column![
            strong(title),
            hint(format!("{SUMMARY_USER_PREFIX}{user}{SUMMARY_TOKEN_SUFFIX}")),
        ]
        .spacing(LINE_SPACING)
        .width(Length::Fill),
        action_button(
            BUTTON_EDIT,
            styles::secondary_button,
            Some(Message::EditTelegram)
        ),
    ]
    .spacing(ROW_SPACING)
    .align_y(Alignment::Center)
    .into()
}

fn editor<'a>(model: &SettingsView<'a>) -> Element<'a, Message> {
    let form = model.form;
    let configured = model.configured();
    let (placeholder, token_hint) = if model.saved.is_some_and(|saved| saved.has_bot_token) {
        (PLACEHOLDER_BOT_TOKEN_STORED, HINT_TOKEN_STORED)
    } else {
        (PLACEHOLDER_BOT_TOKEN_NEW, HINT_TOKEN_MISSING)
    };

    let mut body = Column::new().spacing(STACK_SPACING);
    if !configured {
        body = body.push(hint(HINT_TELEGRAM_SETUP));
    }
    let test_label = if model.testing {
        BUTTON_TESTING
    } else {
        BUTTON_TEST_CONNECTION
    };
    let mut buttons = row![].spacing(BUTTON_SPACING);
    if configured {
        buttons = buttons.push(action_button(
            BUTTON_CANCEL,
            styles::secondary_button,
            Some(Message::CancelTelegram),
        ));
    }
    buttons = buttons.push(action_button(
        BUTTON_SAVE,
        styles::primary_button,
        Some(Message::SaveTelegram),
    ));

    body.push(field(
        LABEL_BOT_TOKEN,
        text_input(placeholder, &form.bot_token)
            .on_input(Message::BotTokenChanged)
            .on_submit(Message::SaveTelegram)
            .secure(true),
        Some(token_hint),
    ))
    .push(field(
        LABEL_ALLOWED_USER_ID,
        text_input(PLACEHOLDER_ALLOWED_USER_ID, &form.allowed_user_id)
            .on_input(Message::AllowedUserIdChanged)
            .on_submit(Message::SaveTelegram),
        Some(HINT_ALLOWED_USER_ID),
    ))
    .push(separator())
    .push(spread(
        link_button(
            test_label,
            (!model.testing).then_some(Message::TestConnectionPressed),
        ),
        buttons,
    ))
    .into()
}
