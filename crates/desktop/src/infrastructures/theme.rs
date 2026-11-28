//! Light and dark themes that follow the macOS appearance.

use std::sync::LazyLock;

use iced::Theme;
use iced::theme::{Mode, Palette};

use crate::constants::theme::{DARK, LIGHT, THEME_NAME_DARK, THEME_NAME_LIGHT, Tones};

static LIGHT_THEME: LazyLock<Theme> = LazyLock::new(|| build(THEME_NAME_LIGHT, &LIGHT));
static DARK_THEME: LazyLock<Theme> = LazyLock::new(|| build(THEME_NAME_DARK, &DARK));

/// Theme for the system appearance; no preference means light.
pub fn theme_for(mode: Mode) -> Theme {
    match mode {
        Mode::Dark => DARK_THEME.clone(),
        Mode::Light | Mode::None => LIGHT_THEME.clone(),
    }
}

/// Colours matching the theme being drawn.
pub fn tones(theme: &Theme) -> &'static Tones {
    if theme.extended_palette().is_dark {
        &DARK
    } else {
        &LIGHT
    }
}

fn build(name: &'static str, tones: &Tones) -> Theme {
    Theme::custom(
        name,
        Palette {
            background: tones.window,
            text: tones.text,
            primary: tones.accent,
            success: tones.success,
            warning: tones.warning,
            danger: tones.danger,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn themes_match_the_system_appearance() {
        assert!(theme_for(Mode::Dark).extended_palette().is_dark);
        assert!(!theme_for(Mode::Light).extended_palette().is_dark);
        assert!(!theme_for(Mode::None).extended_palette().is_dark);
        assert_eq!(tones(&theme_for(Mode::Dark)).window, DARK.window);
    }
}
