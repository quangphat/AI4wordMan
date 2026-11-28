//! Colours, shapes and fonts of the Settings window (macOS-like, light + dark).

use iced::font::{Family, Weight};
use iced::{Color, Font};

/// Colours for one system appearance.
pub struct Tones {
    /// Window background, behind the cards.
    pub window: Color,
    /// Background of a grouped card.
    pub card: Color,
    pub card_border: Color,
    pub text: Color,
    /// Secondary text: hints, paths, section titles.
    pub muted: Color,
    pub separator: Color,
    pub field: Color,
    pub field_border: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    /// Fill of a hovered quiet button.
    pub hover: Color,
    pub shadow: Color,
}

pub const LIGHT: Tones = Tones {
    window: Color::from_rgb8(0xF5, 0xF5, 0xF7),
    card: Color::WHITE,
    card_border: Color::from_rgba8(0, 0, 0, 0.06),
    text: Color::from_rgb8(0x1D, 0x1D, 0x1F),
    muted: Color::from_rgb8(0x6E, 0x6E, 0x73),
    separator: Color::from_rgb8(0xE8, 0xE8, 0xED),
    field: Color::WHITE,
    field_border: Color::from_rgb8(0xD2, 0xD2, 0xD7),
    accent: Color::from_rgb8(0x00, 0x7A, 0xFF),
    success: Color::from_rgb8(0x24, 0x8A, 0x3D),
    warning: Color::from_rgb8(0xC9, 0x34, 0x00),
    danger: Color::from_rgb8(0xD7, 0x00, 0x15),
    hover: Color::from_rgba8(0, 0, 0, 0.05),
    shadow: Color::from_rgba8(0, 0, 0, 0.05),
};

pub const DARK: Tones = Tones {
    window: Color::from_rgb8(0x1E, 0x1E, 0x1E),
    card: Color::from_rgb8(0x2A, 0x2A, 0x2C),
    card_border: Color::from_rgba8(255, 255, 255, 0.06),
    text: Color::from_rgb8(0xF5, 0xF5, 0xF7),
    muted: Color::from_rgb8(0x98, 0x98, 0x9D),
    separator: Color::from_rgb8(0x3A, 0x3A, 0x3C),
    field: Color::from_rgb8(0x1F, 0x1F, 0x21),
    field_border: Color::from_rgb8(0x48, 0x48, 0x4A),
    accent: Color::from_rgb8(0x0A, 0x84, 0xFF),
    success: Color::from_rgb8(0x30, 0xD1, 0x58),
    warning: Color::from_rgb8(0xFF, 0x9F, 0x0A),
    danger: Color::from_rgb8(0xFF, 0x45, 0x3A),
    hover: Color::from_rgba8(255, 255, 255, 0.07),
    shadow: Color::from_rgba8(0, 0, 0, 0.25),
};

pub const THEME_NAME_LIGHT: &str = "AI4WardMan Light";
pub const THEME_NAME_DARK: &str = "AI4WardMan Dark";

/// Project avatars get one of these, picked from the project name.
pub const AVATAR_COLORS: [Color; 6] = [
    Color::from_rgb8(0x0A, 0x84, 0xFF),
    Color::from_rgb8(0xAF, 0x52, 0xDE),
    Color::from_rgb8(0xFF, 0x2D, 0x55),
    Color::from_rgb8(0xFF, 0x95, 0x00),
    Color::from_rgb8(0x34, 0xC7, 0x59),
    Color::from_rgb8(0x30, 0xB0, 0xC7),
];
/// Opacity of a tinted fill (avatars, pills, banners) over its colour.
pub const TINT_ALPHA: f32 = 0.14;

pub const CARD_RADIUS: f32 = 10.0;
pub const CONTROL_RADIUS: f32 = 6.0;
pub const AVATAR_RADIUS: f32 = 8.0;
pub const PILL_RADIUS: f32 = 999.0;

/// The default family has no semibold face, so the weight falls back to
/// another font. Naming the macOS system font (San Francisco) keeps
/// headings in the same typeface as body text.
pub const FONT_SEMIBOLD: Font = Font {
    family: Family::Name(".SF NS"),
    weight: Weight::Semibold,
    ..Font::DEFAULT
};
