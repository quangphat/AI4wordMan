//! Settings window: header, Telegram, Projects and General cards, status footer.

use ai4wardman_application::services::{DiscoveredWorkspace, SettingsSnapshot};
use ai4wardman_domain::models::Workspace;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Column, column, container, row, scrollable, text};
use iced::{Alignment, Element, Length};

use super::components::{dot, hint, icon_button, pill, separator};
use super::form::SettingsForm;
use super::status::{Connection, StatusKind, StatusLine};
use super::{general, projects, telegram};
use crate::app::Message;
use crate::constants::labels::{
    ICON_CLOSE, PAGE_SUBTITLE, PAGE_TITLE, PILL_READY, PILL_SETUP_NEEDED, TOOLTIP_CLOSE,
};
use crate::constants::layout::{
    BANNER_PADDING, BODY_TEXT_SIZE, LINE_SPACING, PAGE_PADDING, ROW_SPACING, SCROLLBAR_MARGIN,
    SCROLLBAR_WIDTH, SECTION_SPACING, TITLE_TEXT_SIZE,
};
use crate::constants::theme::FONT_SEMIBOLD;
use crate::infrastructures::styles::{self, Tint};

/// Everything the Settings view needs to draw itself.
pub struct SettingsView<'a> {
    pub form: &'a SettingsForm,
    /// Settings as last loaded or saved; `None` if they could not be read.
    pub saved: Option<&'a SettingsSnapshot>,
    pub editing_telegram: bool,
    pub connection: &'a Connection,
    pub testing: bool,
    pub workspaces: &'a [Workspace],
    pub discovered: Option<&'a [DiscoveredWorkspace]>,
    pub discovering: bool,
    pub status: Option<&'a StatusLine>,
    /// Home folder, to show project paths as `~/…`.
    pub home: Option<&'a str>,
}

impl SettingsView<'_> {
    /// Bot token and allowed user are both saved.
    pub fn configured(&self) -> bool {
        self.saved
            .is_some_and(|saved| saved.has_bot_token && saved.allowed_telegram_user_id.is_some())
    }
}

pub fn render(model: SettingsView<'_>) -> Element<'_, Message> {
    let page = column![
        header(&model),
        telegram::section(&model),
        projects::section(&model),
        general::section(&model),
    ]
    .spacing(SECTION_SPACING)
    .padding(PAGE_PADDING)
    .width(Length::Fill);

    let scrollbar = Scrollbar::new()
        .width(SCROLLBAR_WIDTH)
        .scroller_width(SCROLLBAR_WIDTH)
        .margin(SCROLLBAR_MARGIN);
    let mut root = Column::new().push(
        scrollable(page)
            .direction(Direction::Vertical(scrollbar))
            .style(styles::scrollbar)
            .height(Length::Fill),
    );
    if let Some(status) = model.status {
        root = root.push(separator()).push(footer(status));
    }
    root.into()
}

fn header<'a>(model: &SettingsView<'a>) -> Element<'a, Message> {
    let state = if model.configured() {
        pill(Tint::Success, PILL_READY)
    } else {
        pill(Tint::Warning, PILL_SETUP_NEEDED)
    };
    row![
        column![
            text(PAGE_TITLE).size(TITLE_TEXT_SIZE).font(FONT_SEMIBOLD),
            hint(PAGE_SUBTITLE),
        ]
        .spacing(LINE_SPACING)
        .width(Length::Fill),
        state,
    ]
    .spacing(ROW_SPACING)
    .align_y(Alignment::Center)
    .into()
}

fn footer(status: &StatusLine) -> Element<'_, Message> {
    let tint = match status.kind {
        StatusKind::Success => Tint::Success,
        StatusKind::Error => Tint::Danger,
    };
    let mut message = text(&status.text).size(BODY_TEXT_SIZE).width(Length::Fill);
    if status.kind == StatusKind::Error {
        message = message.style(styles::tinted_text(tint));
    }
    container(
        row![
            dot(tint),
            message,
            icon_button(
                ICON_CLOSE,
                TOOLTIP_CLOSE,
                styles::close_button,
                Message::DismissStatus
            ),
        ]
        .spacing(ROW_SPACING)
        .align_y(Alignment::Center),
    )
    .padding(BANNER_PADDING)
    .width(Length::Fill)
    .style(styles::footer)
    .into()
}
