//! Small building blocks shared by the Settings cards.

use ai4wardman_domain::enums::ProviderType;
use iced::widget::{
    Column, Container, Text, button, container, pick_list, row, rule, space, text, tooltip,
};
use iced::{Alignment, Element, Length};

use crate::app::Message;
use crate::constants::labels::{PROVIDER_LABEL_CLAUDE, PROVIDER_LABEL_COPILOT};
use crate::constants::layout::{
    BODY_TEXT_SIZE, BUTTON_PADDING, CARD_PADDING, CONTROL_TEXT_SIZE, DOT_SIZE, FIELD_SPACING,
    ICON_BUTTON_PADDING, ICON_TEXT_SIZE, INPUT_PADDING, LINK_BUTTON_PADDING, PICKER_HANDLE_SIZE,
    PILL_PADDING, PROVIDER_PICKER_WIDTH, ROW_SPACING, SECTION_TITLE_SPACING, SEPARATOR_HEIGHT,
    SMALL_TEXT_SIZE, TOOLTIP_PADDING,
};
use crate::constants::theme::{FONT_SEMIBOLD, PILL_RADIUS};
use crate::infrastructures::styles::{self, Tint};

pub type ButtonStyle = fn(&iced::Theme, button::Status) -> button::Style;

/// Section title with an optional action on the right, above its content.
pub fn section<'a>(
    title: impl text::IntoFragment<'a>,
    action: Option<Element<'a, Message>>,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut header = row![
        text(title)
            .size(CONTROL_TEXT_SIZE)
            .font(FONT_SEMIBOLD)
            .style(styles::muted_text)
            .width(Length::Fill)
    ]
    .align_y(Alignment::Center);
    if let Some(action) = action {
        header = header.push(action);
    }
    Column::new()
        .spacing(SECTION_TITLE_SPACING)
        .push(header)
        .push(content)
        .into()
}

/// Padded card.
pub fn card<'a>(content: impl Into<Element<'a, Message>>) -> Container<'a, Message> {
    flush_card(content).padding(CARD_PADDING)
}

/// Card without padding, for lists whose rows pad themselves.
pub fn flush_card<'a>(content: impl Into<Element<'a, Message>>) -> Container<'a, Message> {
    container(content).width(Length::Fill).style(styles::card)
}

pub fn separator<'a>() -> Element<'a, Message> {
    rule::horizontal(SEPARATOR_HEIGHT)
        .style(styles::separator)
        .into()
}

pub fn strong<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content).size(BODY_TEXT_SIZE).font(FONT_SEMIBOLD)
}

pub fn body<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content).size(BODY_TEXT_SIZE)
}

pub fn hint<'a>(content: impl text::IntoFragment<'a>) -> Text<'a> {
    text(content)
        .size(SMALL_TEXT_SIZE)
        .style(styles::muted_text)
}

/// Label, input and optional hint stacked.
pub fn field<'a>(
    label: &'a str,
    input: impl Into<Element<'a, Message>>,
    hint_text: Option<&'a str>,
) -> Element<'a, Message> {
    let mut body = Column::new()
        .spacing(FIELD_SPACING)
        .push(body(label))
        .push(input);
    if let Some(hint_text) = hint_text {
        body = body.push(hint(hint_text));
    }
    body.into()
}

pub fn text_input<'a>(placeholder: &str, value: &str) -> iced::widget::TextInput<'a, Message> {
    iced::widget::text_input(placeholder, value)
        .padding(INPUT_PADDING)
        .size(CONTROL_TEXT_SIZE)
        .style(styles::input)
}

pub fn action_button<'a>(
    label: impl text::IntoFragment<'a>,
    style: ButtonStyle,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    button(text(label).size(CONTROL_TEXT_SIZE))
        .padding(BUTTON_PADDING)
        .style(style)
        .on_press_maybe(on_press)
        .into()
}

/// Borderless accent text, for secondary actions.
pub fn link_button<'a>(
    label: impl text::IntoFragment<'a>,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    button(text(label).size(CONTROL_TEXT_SIZE))
        .padding(LINK_BUTTON_PADDING)
        .style(styles::quiet_button)
        .on_press_maybe(on_press)
        .into()
}

/// Small glyph button with a tooltip.
pub fn icon_button<'a>(
    glyph: &'a str,
    tip: &'a str,
    style: ButtonStyle,
    on_press: Message,
) -> Element<'a, Message> {
    tooltip(
        button(text(glyph).size(ICON_TEXT_SIZE).line_height(1.0))
            .padding(ICON_BUTTON_PADDING)
            .style(style)
            .on_press(on_press),
        container(text(tip).size(SMALL_TEXT_SIZE))
            .padding(TOOLTIP_PADDING)
            .style(styles::tooltip),
        tooltip::Position::Left,
    )
    .into()
}

pub fn dot<'a>(tint: Tint) -> Element<'a, Message> {
    container(space())
        .width(DOT_SIZE)
        .height(DOT_SIZE)
        .style(styles::dot(tint))
        .into()
}

/// Dot + short label on a tinted rounded background.
pub fn pill<'a>(tint: Tint, label: &'a str) -> Element<'a, Message> {
    container(
        row![
            dot(tint),
            text(label).size(SMALL_TEXT_SIZE).font(FONT_SEMIBOLD)
        ]
        .spacing(FIELD_SPACING)
        .align_y(Alignment::Center),
    )
    .padding(PILL_PADDING)
    .style(styles::tinted(tint, PILL_RADIUS))
    .into()
}

/// Content pushed to both ends of a row.
pub fn spread<'a>(
    left: impl Into<Element<'a, Message>>,
    right: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![left.into(), space::horizontal(), right.into()]
        .spacing(ROW_SPACING)
        .align_y(Alignment::Center)
        .into()
}

/// Provider names short enough for a compact picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderChoice(pub ProviderType);

impl std::fmt::Display for ProviderChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            ProviderType::Claude => PROVIDER_LABEL_CLAUDE,
            ProviderType::Copilot => PROVIDER_LABEL_COPILOT,
        })
    }
}

pub fn provider_picker<'a>(
    selected: ProviderType,
    on_select: impl Fn(ProviderType) -> Message + 'a,
) -> Element<'a, Message> {
    pick_list(
        ProviderType::ALL.map(ProviderChoice).to_vec(),
        Some(ProviderChoice(selected)),
        move |choice: ProviderChoice| on_select(choice.0),
    )
    .width(PROVIDER_PICKER_WIDTH)
    .padding(INPUT_PADDING)
    .text_size(CONTROL_TEXT_SIZE)
    .handle(pick_list::Handle::Arrow {
        size: Some(PICKER_HANDLE_SIZE.into()),
    })
    .style(styles::picker)
    .menu_style(styles::picker_menu)
    .into()
}
