use crate::config::Theme;
use std::fmt;

pub fn color_enabled(tty: bool) -> bool {
    tty && !std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
}

pub fn truecolor() -> bool {
    std::env::var("COLORTERM").is_ok_and(|value| matches!(value.as_str(), "truecolor" | "24bit"))
}

// Use the xterm colour cube on terminals without 24-bit colour.
pub fn indexed([r, g, b]: [u8; 3]) -> u8 {
    fn level(v: u8) -> u8 {
        if v < 48 {
            0
        } else if v < 115 {
            1
        } else {
            (v - 35) / 40
        }
    }
    if r.abs_diff(g) <= 12 && g.abs_diff(b) <= 12 && (8..=238).contains(&g) {
        232 + (g - 3) / 10
    } else {
        16 + 36 * level(r) + 6 * level(g) + level(b)
    }
}

pub fn rgb(value: u32) -> [u8; 3] {
    let [_, r, g, b] = value.to_be_bytes();
    [r, g, b]
}

pub enum Ink {
    Badge,
    Accent,
    Success,
    Error,
}

pub fn paint(text: impl fmt::Display, ink: Ink, theme: Option<Theme>) -> impl fmt::Display {
    Painted { text, ink, theme }
}

struct Painted<T> {
    text: T,
    ink: Ink,
    theme: Option<Theme>,
}

impl<T: fmt::Display> fmt::Display for Painted<T> {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(theme) = self.theme.filter(|theme| theme.allows_color()) else {
            return self.text.fmt(out);
        };
        let [r, g, b] = rgb(match self.ink {
            Ink::Badge => {
                let [background, _, accent, _] = theme.colors();
                let [r, g, b] = rgb(background);
                let [x, y, z] = rgb(accent);
                if truecolor() {
                    write!(out, "\x1b[1;38;2;{r};{g};{b};48;2;{x};{y};{z}m")?;
                } else {
                    write!(
                        out,
                        "\x1b[1;38;5;{};48;5;{}m",
                        indexed([r, g, b]),
                        indexed([x, y, z])
                    )?;
                }
                return write!(out, "{}\x1b[0m", self.text);
            }
            Ink::Accent => theme.colors()[3],
            Ink::Success if theme == Theme::Contrast => 0x66ffff,
            Ink::Success if theme.is_light() => 0x12613e,
            Ink::Success => 0x70e2ae,
            Ink::Error if theme.is_light() => 0x991b1b,
            Ink::Error => 0xff928c,
        });
        if truecolor() {
            write!(out, "\x1b[1;38;2;{r};{g};{b}m")?;
        } else {
            write!(out, "\x1b[1;38;5;{}m", indexed([r, g, b]))?;
        }
        write!(out, "{}\x1b[0m", self.text)
    }
}
