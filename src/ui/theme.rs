use crate::config::Theme;
use ratatui::style::Color;
use std::env;

pub struct Palette {
    pub background: Color,
    pub text: Color,
    pub accent: Color,
    pub secondary: Color,
}

pub fn no_color() -> bool {
    env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
}

pub fn truecolor() -> bool {
    env::var("COLORTERM").is_ok_and(|value| matches!(value.as_str(), "truecolor" | "24bit"))
}

impl Palette {
    pub fn from_theme(theme: Theme) -> Self {
        if no_color() || !theme.allows_color() {
            return Self {
                background: Color::Reset,
                text: Color::Reset,
                accent: Color::Reset,
                secondary: Color::Reset,
            };
        }
        let truecolor = truecolor();
        let (background, text, accent) = match (theme, truecolor) {
            (Theme::Obsidian, true) => (
                Color::Rgb(15, 17, 26),
                Color::Rgb(226, 232, 240),
                Color::Rgb(249, 191, 94),
            ),
            (Theme::Parchment, true) => (
                Color::Rgb(253, 245, 230),
                Color::Rgb(30, 41, 59),
                Color::Rgb(120, 35, 67),
            ),
            (Theme::Obsidian, false) => (Color::Black, Color::White, Color::Yellow),
            (Theme::Parchment, false) => (Color::White, Color::Black, Color::Magenta),
            (Theme::Contrast, _) => (Color::Black, Color::White, Color::LightYellow),
            (Theme::Mono, _) => (Color::Reset, Color::Reset, Color::Reset),
        };
        let secondary = match (theme, truecolor) {
            (Theme::Obsidian, true) => Color::Rgb(56, 189, 248),
            (Theme::Parchment, true) => Color::Rgb(29, 78, 216),
            (Theme::Obsidian, false) => Color::LightCyan,
            (Theme::Parchment, false) => Color::Blue,
            (Theme::Contrast, _) => Color::LightCyan,
            (Theme::Mono, _) => Color::Reset,
        };
        Self {
            secondary,
            background,
            text,
            accent,
        }
    }
}
