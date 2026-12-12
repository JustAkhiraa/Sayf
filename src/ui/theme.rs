use super::widgets::section_block;
use crate::{
    config::{Family, Lang, Theme},
    terminal::{indexed, rgb, truecolor},
};
use crossterm::event::KeyCode;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph},
};

pub struct Palette {
    pub background: Color,
    pub text: Color,
    pub accent: Color,
    pub secondary: Color,
}

pub fn no_color() -> bool {
    !crate::terminal::color_enabled(true)
}

impl Palette {
    pub fn from_theme(theme: Theme) -> Self {
        let color = !no_color() && theme.allows_color();
        let full = truecolor();
        let [background, text, accent, secondary] = theme.colors().map(|value| {
            let [r, g, b] = rgb(value);
            if !color {
                Color::Reset
            } else if full {
                Color::Rgb(r, g, b)
            } else {
                Color::Indexed(indexed([r, g, b]))
            }
        });
        Self {
            background,
            text,
            accent,
            secondary,
        }
    }
}

const FILTERS: [Option<Family>; 4] = [
    None,
    Some(Family::Dark),
    Some(Family::Light),
    Some(Family::Accessible),
];

pub(super) struct Picker {
    entries: Vec<Theme>,
    cursor: ListState,
    filter: usize,
    alphabetical: bool,
}

impl Picker {
    pub fn new(active: Theme, lang: Lang) -> Self {
        let mut picker = Self {
            entries: vec![],
            cursor: ListState::default(),
            filter: 0,
            alphabetical: false,
        };
        picker.rebuild(active, lang);
        picker
    }

    fn rebuild(&mut self, current: Theme, lang: Lang) {
        self.entries = Theme::ALL
            .into_iter()
            .filter(|t| FILTERS[self.filter].is_none_or(|f| f == t.family()))
            .collect();
        self.entries.sort_by_key(|t| {
            (
                (!self.alphabetical).then_some(t.family()),
                t.label(lang).to_lowercase(),
            )
        });
        let index = self
            .entries
            .iter()
            .position(|t| *t == current)
            .unwrap_or_default();
        self.cursor = ListState::default().with_selected(Some(index));
    }

    pub fn preview(&self) -> Theme {
        self.cursor
            .selected()
            .and_then(|i| self.entries.get(i))
            .copied()
            .unwrap_or_default()
    }

    pub fn click(&mut self, row: u16) -> bool {
        let index = self.cursor.offset() + usize::from(row);
        if index >= self.entries.len() {
            return false;
        }
        self.cursor.select(Some(index));
        true
    }

    pub fn navigate(&mut self, key: KeyCode, lang: Lang) {
        let index = self.cursor.selected().unwrap_or_default();
        let last = self.entries.len().saturating_sub(1);
        let next = match key {
            KeyCode::Up => index.saturating_sub(1),
            KeyCode::Down => (index + 1).min(last),
            KeyCode::PageUp => index.saturating_sub(8),
            KeyCode::PageDown => (index + 8).min(last),
            KeyCode::Home => 0,
            KeyCode::End => last,
            KeyCode::Char('s' | 'S') => {
                self.alphabetical = !self.alphabetical;
                return self.rebuild(self.preview(), lang);
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab => {
                let delta = if matches!(key, KeyCode::Left | KeyCode::BackTab) {
                    FILTERS.len() - 1
                } else {
                    1
                };
                self.filter = (self.filter + delta) % FILTERS.len();
                return self.rebuild(self.preview(), lang);
            }
            _ => return,
        };
        self.cursor.select(Some(next));
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame,
        body: Rect,
        active: Theme,
        lang: Lang,
        palette: &Palette,
    ) -> Rect {
        let block = section_block(
            lang.text(" Thèmes · aperçu ", " Themes · preview "),
            palette,
        );
        let area = block.inner(body);
        frame.render_widget(block, body);
        let [tools, list] = ratatui::layout::Layout::vertical([
            ratatui::layout::Constraint::Length(2),
            ratatui::layout::Constraint::Min(1),
        ])
        .areas(area);
        let group = FILTERS[self.filter].map_or(lang.text("Tous", "All"), |f| f.label(lang));
        let sort = if self.alphabetical {
            "A–Z"
        } else {
            lang.text("Famille", "Family")
        };
        let bold = Style::default().add_modifier(Modifier::BOLD);
        let focus = bold.fg(palette.accent);
        let heading = Line::from(vec![
            Span::styled(" ← → ", focus),
            Span::raw(format!("{group} ({})    ", self.entries.len())),
            Span::styled("[S] ", focus),
            Span::raw(format!("{} · {sort}", lang.text("Tri", "Sort"))),
        ]);
        frame.render_widget(Paragraph::new(heading), tools);
        let entries = self.entries.iter().map(|entry| {
            let swatch = Palette::from_theme(*entry);
            let mut line = vec![Span::raw(format!(
                "{:<18} {:<10} ",
                entry.label(lang),
                entry.family().label(lang)
            ))];
            if palette.accent != Color::Reset {
                for color in [
                    swatch.background,
                    swatch.text,
                    swatch.accent,
                    swatch.secondary,
                ] {
                    line.push(Span::styled("██", Style::default().fg(color)));
                }
            }
            if *entry == active {
                line.push(Span::styled(lang.text("  ✓ Actif", "  ✓ Active"), bold))
            }
            ListItem::new(Line::from(line))
        });
        frame.render_stateful_widget(
            List::new(entries)
                .highlight_symbol("› ")
                .highlight_style(focus.add_modifier(Modifier::REVERSED)),
            list,
            &mut self.cursor,
        );
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_sort_and_restore() {
        let mut picker = Picker::new(Theme::Obsidian, Lang::Fr);
        let mut total = 0;
        for family in [Family::Dark, Family::Light, Family::Accessible] {
            picker.navigate(KeyCode::Tab, Lang::Fr);
            assert!(picker.entries.iter().all(|t| t.family() == family));
            total += picker.entries.len();
        }
        assert_eq!(total, Theme::ALL.len());
        picker.navigate(KeyCode::Right, Lang::Fr);
        picker.navigate(KeyCode::End, Lang::Fr);
        let theme = picker.preview();
        picker.navigate(KeyCode::Char('s'), Lang::Fr);
        assert_eq!(picker.preview(), theme);
        assert!(
            picker
                .entries
                .is_sorted_by_key(|t| t.label(Lang::Fr).to_lowercase())
        );
        for theme in Theme::ALL {
            let cfg: crate::config::Config =
                toml::from_str(&format!("theme='{}'", theme.name())).unwrap();
            assert_eq!(cfg.theme, theme);
        }
    }
}
