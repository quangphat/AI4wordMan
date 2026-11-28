//! General card: launch at login, check interval, update feed.

use iced::widget::{Column, column, row, space, toggler};
use iced::{Alignment, Element, alignment};

use super::components::{
    action_button, body, card, field, hint, section as titled, separator, spread, text_input,
};
use super::view::SettingsView;
use crate::app::Message;
use crate::constants::labels::{
    BUTTON_REVERT, BUTTON_SAVE, HINT_POLLING_INTERVAL, HINT_UPDATE_FEED, LABEL_LAUNCH_AT_LOGIN,
    LABEL_POLLING_INTERVAL, LABEL_UPDATE_FEED, PLACEHOLDER_UPDATE_FEED, SECTION_GENERAL,
    UNIT_SECONDS,
};
use crate::constants::layout::{
    BUTTON_SPACING, FIELD_SPACING, LINE_SPACING, POLLING_INPUT_WIDTH, STACK_SPACING, TOGGLER_SIZE,
};
use crate::infrastructures::styles;

pub fn section<'a>(model: &SettingsView<'a>) -> Element<'a, Message> {
    let form = model.form;
    let mut content = Column::new()
        .spacing(STACK_SPACING)
        .push(spread(
            body(LABEL_LAUNCH_AT_LOGIN),
            toggler(form.launch_at_login)
                .on_toggle(Message::LaunchAtLoginToggled)
                .size(TOGGLER_SIZE)
                .style(styles::toggle),
        ))
        .push(separator())
        .push(spread(
            column![body(LABEL_POLLING_INTERVAL), hint(HINT_POLLING_INTERVAL)]
                .spacing(LINE_SPACING),
            row![
                text_input("", &form.polling_interval)
                    .on_input(Message::PollingIntervalChanged)
                    .on_submit(Message::SaveGeneral)
                    .align_x(alignment::Horizontal::Right)
                    .width(POLLING_INPUT_WIDTH),
                hint(UNIT_SECONDS),
            ]
            .spacing(FIELD_SPACING)
            .align_y(Alignment::Center),
        ))
        .push(separator())
        .push(field(
            LABEL_UPDATE_FEED,
            text_input(PLACEHOLDER_UPDATE_FEED, &form.update_feed_url)
                .on_input(Message::UpdateFeedChanged)
                .on_submit(Message::SaveGeneral),
            Some(HINT_UPDATE_FEED),
        ));

    // Save and Revert appear only when something changed.
    if model.saved.is_some_and(|saved| form.general_changed(saved)) {
        content = content.push(separator()).push(
            row![
                space::horizontal(),
                action_button(
                    BUTTON_REVERT,
                    styles::secondary_button,
                    Some(Message::RevertGeneral)
                ),
                action_button(
                    BUTTON_SAVE,
                    styles::primary_button,
                    Some(Message::SaveGeneral)
                ),
            ]
            .spacing(BUTTON_SPACING),
        );
    }
    titled(SECTION_GENERAL, None, card(content))
}
