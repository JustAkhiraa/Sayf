use crate::config::Theme;
use std::fmt;

pub fn color_enabled(tty: bool) -> bool {
    tty && !std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
}

pub enum Ink {
    Accent,
    Success,
}

pub fn paint(text: impl fmt::Display, ink: Ink, theme: Option<Theme>) -> impl fmt::Display {
    let style = match (ink, theme) {
        (_, None | Some(Theme::Mono)) => "",
        (Ink::Accent, Some(Theme::Contrast)) => "\x1b[1;93m",
        (Ink::Success, Some(Theme::Contrast)) => "\x1b[1;96m",
        (Ink::Accent, Some(Theme::Obsidian)) => "\x1b[1;38;5;117m",
        (Ink::Accent, Some(Theme::Parchment)) => "\x1b[1;38;5;25m",
        (Ink::Success, Some(Theme::Obsidian)) => "\x1b[1;38;5;114m",
        (Ink::Success, Some(Theme::Parchment)) => "\x1b[1;38;5;28m",
    };
    let reset = if style.is_empty() { "" } else { "\x1b[0m" };
    Painted { text, style, reset }
}

struct Painted<T> {
    text: T,
    style: &'static str,
    reset: &'static str,
}

impl<T: fmt::Display> fmt::Display for Painted<T> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}{}{}", self.style, self.text, self.reset)
    }
}
