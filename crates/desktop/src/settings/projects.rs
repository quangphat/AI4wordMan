//! Projects card: one row per registered Workspace, then an "add" row.

use ai4wardman_application::services::DiscoveredWorkspace;
use ai4wardman_domain::models::Workspace;
use iced::widget::text::Wrapping;
use iced::widget::{Column, column, container, row, text};
use iced::{Alignment, Element, Length, padding};

use super::components::{
    action_button, body, flush_card, hint, icon_button, link_button, provider_picker,
    section as titled, separator, strong, text_input,
};
use super::form::SettingsForm;
use super::view::SettingsView;
use crate::app::Message;
use crate::constants::labels::{
    BUTTON_ADD, BUTTON_DISCOVER, BUTTON_DISCOVERING, DISCOVERED_TITLE, EMPTY_PROJECTS_HINT,
    EMPTY_PROJECTS_TITLE, HINT_DISCOVER_EMPTY, ICON_CLOSE, PLACEHOLDER_ADD_PROJECT,
    SECTION_PROJECTS, TOOLTIP_CLOSE, TOOLTIP_REMOVE,
};
use crate::constants::layout::{
    AVATAR_SIZE, AVATAR_TEXT_SIZE, BUTTON_SPACING, CARD_PADDING, CHIP_PADDING, EMPTY_STATE_PADDING,
    FIELD_SPACING, LINE_SPACING, LIST_ROW_PADDING, PATH_MAX_CHARS, ROW_SPACING, SMALL_TEXT_SIZE,
};
use crate::constants::theme::{AVATAR_COLORS, AVATAR_RADIUS, FONT_SEMIBOLD};
use crate::infrastructures::formatters::{display_path, initial, stable_index};
use crate::infrastructures::styles::{self, Tint};
use crate::infrastructures::validators::optional_text;

pub fn section<'a>(model: &SettingsView<'a>) -> Element<'a, Message> {
    let title = match model.workspaces.len() {
        0 => SECTION_PROJECTS.to_string(),
        count => format!("{SECTION_PROJECTS} · {count}"),
    };
    let discover = link_button(
        if model.discovering {
            BUTTON_DISCOVERING
        } else {
            BUTTON_DISCOVER
        },
        (!model.discovering).then_some(Message::DiscoverPressed),
    );

    let mut list = Column::new();
    if model.workspaces.is_empty() {
        list = list.push(empty_state());
    }
    for (index, workspace) in model.workspaces.iter().enumerate() {
        if index > 0 {
            list = list.push(inset_separator());
        }
        list = list.push(project_row(workspace, model.home));
    }
    list = list.push(separator()).push(add_row(model.form));

    let mut content = Column::new().spacing(ROW_SPACING).push(flush_card(list));
    if let Some(discovered) = model.discovered {
        content = content.push(discovered_card(discovered, model.home));
    }
    titled(title, Some(discover), content)
}

fn project_row<'a>(workspace: &'a Workspace, home: Option<&str>) -> Element<'a, Message> {
    let id = workspace.id.clone();
    let mut name = row![strong(&workspace.name).wrapping(Wrapping::None)]
        .spacing(FIELD_SPACING)
        .align_y(Alignment::Center);
    // The alias only adds information when it is not just the name in lower case.
    if !workspace.alias.eq_ignore_ascii_case(&workspace.name) {
        name = name.push(
            container(text(&workspace.alias).size(SMALL_TEXT_SIZE))
                .padding(CHIP_PADDING)
                .style(styles::chip),
        );
    }
    let details = column![
        name,
        hint(display_path(&workspace.project_path, home, PATH_MAX_CHARS)).wrapping(Wrapping::None),
    ]
    .spacing(LINE_SPACING);

    row![
        avatar(&workspace.name),
        container(details).width(Length::Fill).clip(true),
        provider_picker(workspace.default_provider, move |provider| {
            Message::WorkspaceProviderSelected(id.clone(), provider)
        }),
        icon_button(
            ICON_CLOSE,
            TOOLTIP_REMOVE,
            styles::remove_button,
            Message::RemoveWorkspace(workspace.id.clone()),
        ),
    ]
    .spacing(ROW_SPACING)
    .align_y(Alignment::Center)
    .padding([LIST_ROW_PADDING, CARD_PADDING])
    .into()
}

fn avatar<'a>(name: &str) -> Element<'a, Message> {
    let color = AVATAR_COLORS[stable_index(name, AVATAR_COLORS.len())];
    container(
        text(initial(name))
            .size(AVATAR_TEXT_SIZE)
            .font(FONT_SEMIBOLD),
    )
    .center(AVATAR_SIZE)
    .style(styles::tinted(Tint::Fixed(color), AVATAR_RADIUS))
    .into()
}

/// Separator aligned with the project names, as in macOS lists.
fn inset_separator<'a>() -> Element<'a, Message> {
    let inset = f32::from(CARD_PADDING) + AVATAR_SIZE + ROW_SPACING as f32;
    container(separator()).padding(padding::left(inset)).into()
}

fn empty_state<'a>() -> Element<'a, Message> {
    column![strong(EMPTY_PROJECTS_TITLE), hint(EMPTY_PROJECTS_HINT)]
        .spacing(LINE_SPACING * 2)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .padding(EMPTY_STATE_PADDING)
        .into()
}

fn add_row(form: &SettingsForm) -> Element<'_, Message> {
    let submit = optional_text(&form.new_workspace_path).map(|_| Message::RegisterPressed);
    row![
        text_input(PLACEHOLDER_ADD_PROJECT, &form.new_workspace_path)
            .on_input(Message::NewWorkspacePathChanged)
            .on_submit_maybe(submit.clone())
            .width(Length::Fill),
        provider_picker(
            form.new_workspace_provider,
            Message::NewWorkspaceProviderSelected
        ),
        action_button(BUTTON_ADD, styles::primary_button, submit),
    ]
    .spacing(BUTTON_SPACING)
    .align_y(Alignment::Center)
    .padding(CARD_PADDING)
    .into()
}

/// Folders open in VS Code that are not registered yet.
fn discovered_card<'a>(
    discovered: &'a [DiscoveredWorkspace],
    home: Option<&str>,
) -> Element<'a, Message> {
    let mut list = Column::new().push(
        row![
            strong(DISCOVERED_TITLE).width(Length::Fill),
            icon_button(
                ICON_CLOSE,
                TOOLTIP_CLOSE,
                styles::close_button,
                Message::DismissDiscovered
            ),
        ]
        .align_y(Alignment::Center)
        .padding([LIST_ROW_PADDING / 2, CARD_PADDING]),
    );
    let candidates: Vec<&DiscoveredWorkspace> = discovered
        .iter()
        .filter(|found| !found.registered)
        .collect();
    if candidates.is_empty() {
        list = list
            .push(separator())
            .push(container(hint(HINT_DISCOVER_EMPTY)).padding([LIST_ROW_PADDING, CARD_PADDING]));
    }
    for found in candidates {
        list = list.push(separator()).push(
            row![
                container(
                    column![
                        body(&found.name).wrapping(Wrapping::None),
                        hint(display_path(&found.path, home, PATH_MAX_CHARS))
                            .wrapping(Wrapping::None),
                    ]
                    .spacing(LINE_SPACING)
                )
                .width(Length::Fill)
                .clip(true),
                action_button(
                    BUTTON_ADD,
                    styles::secondary_button,
                    Some(Message::RegisterDiscovered(found.path.clone())),
                ),
            ]
            .spacing(ROW_SPACING)
            .align_y(Alignment::Center)
            .padding([LIST_ROW_PADDING, CARD_PADDING]),
        );
    }
    flush_card(list).into()
}
