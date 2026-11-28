//! Widget styles for the Settings window. Colours come from [`tones`].

use iced::overlay::menu;
use iced::widget::{button, container, pick_list, rule, scrollable, text, text_input, toggler};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

use super::theme::tones;
use crate::constants::theme::{CARD_RADIUS, CONTROL_RADIUS, PILL_RADIUS, TINT_ALPHA, Tones};

/// A colour chosen in the view and resolved against the current theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tint {
    Success,
    Warning,
    Danger,
    Muted,
    /// Same colour in light and dark (project avatars).
    Fixed(Color),
}

impl Tint {
    pub fn resolve(self, tones: &Tones) -> Color {
        match self {
            Tint::Success => tones.success,
            Tint::Warning => tones.warning,
            Tint::Danger => tones.danger,
            Tint::Muted => tones.muted,
            Tint::Fixed(color) => color,
        }
    }
}

// ----- containers -----

/// Grouped section on the window background.
pub fn card(theme: &Theme) -> container::Style {
    let tones = tones(theme);
    container::Style {
        background: Some(tones.card.into()),
        text_color: Some(tones.text),
        border: Border {
            radius: CARD_RADIUS.into(),
            width: 1.0,
            color: tones.card_border,
        },
        shadow: Shadow {
            color: tones.shadow,
            offset: Vector::new(0.0, 1.0),
            blur_radius: 3.0,
        },
        ..container::Style::default()
    }
}

/// Rounded fill tinted with `tint`; text in the same colour.
pub fn tinted(tint: Tint, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let color = tint.resolve(tones(theme));
        container::Style {
            background: Some(color.scale_alpha(TINT_ALPHA).into()),
            text_color: Some(color),
            border: Border::default().rounded(radius),
            ..container::Style::default()
        }
    }
}

/// Small solid circle (status dot).
pub fn dot(tint: Tint) -> impl Fn(&Theme) -> container::Style {
    move |theme| container::Style {
        background: Some(tint.resolve(tones(theme)).into()),
        border: Border::default().rounded(PILL_RADIUS),
        ..container::Style::default()
    }
}

/// Neutral chip, e.g. a project alias.
pub fn chip(theme: &Theme) -> container::Style {
    let tones = tones(theme);
    container::Style {
        background: Some(tones.hover.into()),
        text_color: Some(tones.muted),
        border: Border::default().rounded(CONTROL_RADIUS),
        ..container::Style::default()
    }
}

pub fn tooltip(theme: &Theme) -> container::Style {
    let tones = tones(theme);
    container::Style {
        background: Some(tones.card.into()),
        text_color: Some(tones.text),
        border: Border {
            radius: CONTROL_RADIUS.into(),
            width: 1.0,
            color: tones.separator,
        },
        shadow: Shadow {
            color: tones.shadow,
            offset: Vector::new(0.0, 2.0),
            blur_radius: 6.0,
        },
        ..container::Style::default()
    }
}

/// Status bar at the bottom of the window.
pub fn footer(theme: &Theme) -> container::Style {
    let tones = tones(theme);
    container::Style {
        background: Some(tones.card.into()),
        text_color: Some(tones.text),
        ..container::Style::default()
    }
}

// ----- text and lines -----

pub fn muted_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(tones(theme).muted),
    }
}

pub fn tinted_text(tint: Tint) -> impl Fn(&Theme) -> text::Style {
    move |theme| text::Style {
        color: Some(tint.resolve(tones(theme))),
    }
}

pub fn separator(theme: &Theme) -> rule::Style {
    rule::Style {
        color: tones(theme).separator,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

// ----- buttons -----

/// Main action of a card.
pub fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let tones = tones(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => tones.accent.scale_alpha(0.85),
        button::Status::Active | button::Status::Disabled => tones.accent,
    };
    faded(
        button::Style {
            background: Some(background.into()),
            text_color: Color::WHITE,
            border: Border::default().rounded(CONTROL_RADIUS),
            ..button::Style::default()
        },
        status,
    )
}

/// Bordered neutral button.
pub fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let tones = tones(theme);
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => tones.hover,
        button::Status::Active | button::Status::Disabled => Color::TRANSPARENT,
    };
    faded(
        button::Style {
            background: Some(background.into()),
            text_color: tones.text,
            border: Border {
                radius: CONTROL_RADIUS.into(),
                width: 1.0,
                color: tones.field_border,
            },
            ..button::Style::default()
        },
        status,
    )
}

/// Borderless accent-coloured button (links, quiet actions).
pub fn quiet_button(theme: &Theme, status: button::Status) -> button::Style {
    let tones = tones(theme);
    faded(
        button::Style {
            background: hover_fill(tones.hover, status),
            text_color: tones.accent,
            border: Border::default().rounded(CONTROL_RADIUS),
            ..button::Style::default()
        },
        status,
    )
}

/// Muted icon button that turns red on hover (remove).
pub fn remove_button(theme: &Theme, status: button::Status) -> button::Style {
    let tones = tones(theme);
    let (text_color, background) = match status {
        button::Status::Hovered | button::Status::Pressed => (
            tones.danger,
            Some(tones.danger.scale_alpha(TINT_ALPHA).into()),
        ),
        button::Status::Active | button::Status::Disabled => (tones.muted, None),
    };
    button::Style {
        background,
        text_color,
        border: Border::default().rounded(CONTROL_RADIUS),
        ..button::Style::default()
    }
}

/// Muted icon button with a neutral hover (close).
pub fn close_button(theme: &Theme, status: button::Status) -> button::Style {
    let tones = tones(theme);
    button::Style {
        background: hover_fill(tones.hover, status),
        text_color: tones.muted,
        border: Border::default().rounded(CONTROL_RADIUS),
        ..button::Style::default()
    }
}

fn hover_fill(color: Color, status: button::Status) -> Option<Background> {
    matches!(status, button::Status::Hovered | button::Status::Pressed)
        .then_some(Background::Color(color))
}

fn faded(style: button::Style, status: button::Status) -> button::Style {
    if status != button::Status::Disabled {
        return style;
    }
    button::Style {
        background: style
            .background
            .map(|background| background.scale_alpha(0.5)),
        text_color: style.text_color.scale_alpha(0.5),
        ..style
    }
}

/// Thin, quiet scrollbar without a visible rail.
pub fn scrollbar(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let tones = tones(theme);
    let mut style = scrollable::default(theme, status);
    let hovered = matches!(
        status,
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } | scrollable::Status::Dragged { .. }
    );
    style.vertical_rail.background = None;
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = tones
        .muted
        .scale_alpha(if hovered { 0.6 } else { 0.35 })
        .into();
    style.vertical_rail.scroller.border = Border::default().rounded(PILL_RADIUS);
    style
}

// ----- inputs -----

/// macOS-like switch: white knob, accent track when on.
pub fn toggle(theme: &Theme, status: toggler::Status) -> toggler::Style {
    let tones = tones(theme);
    let (is_toggled, disabled) = match status {
        toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } => {
            (is_toggled, false)
        }
        toggler::Status::Disabled { is_toggled } => (is_toggled, true),
    };
    let track = if is_toggled {
        tones.accent
    } else {
        tones.field_border
    };
    toggler::Style {
        background: track.scale_alpha(if disabled { 0.5 } else { 1.0 }).into(),
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: Color::WHITE.into(),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: None,
        border_radius: None,
        padding_ratio: 0.1,
    }
}

pub fn input(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let tones = tones(theme);
    let border_color = match status {
        text_input::Status::Focused { .. } => tones.accent,
        text_input::Status::Hovered => tones.muted,
        text_input::Status::Active | text_input::Status::Disabled => tones.field_border,
    };
    text_input::Style {
        background: tones.field.into(),
        border: Border {
            radius: CONTROL_RADIUS.into(),
            width: 1.0,
            color: border_color,
        },
        icon: tones.muted,
        placeholder: tones.muted.scale_alpha(0.8),
        value: tones.text,
        selection: tones.accent.scale_alpha(0.3),
    }
}

/// Compact picker that looks like plain text until hovered.
pub fn picker(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let tones = tones(theme);
    let (background, border_color) = match status {
        pick_list::Status::Active => (Color::TRANSPARENT, tones.separator),
        pick_list::Status::Hovered | pick_list::Status::Opened { .. } => {
            (tones.hover, tones.field_border)
        }
    };
    pick_list::Style {
        text_color: tones.text,
        placeholder_color: tones.muted,
        handle_color: tones.muted,
        background: background.into(),
        border: Border {
            radius: CONTROL_RADIUS.into(),
            width: 1.0,
            color: border_color,
        },
    }
}

pub fn picker_menu(theme: &Theme) -> menu::Style {
    let tones = tones(theme);
    menu::Style {
        background: tones.card.into(),
        border: Border {
            radius: CONTROL_RADIUS.into(),
            width: 1.0,
            color: tones.separator,
        },
        text_color: tones.text,
        selected_text_color: Color::WHITE,
        selected_background: tones.accent.into(),
        shadow: Shadow {
            color: tones.shadow,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
    }
}
