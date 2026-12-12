use super::{
    theme::Palette,
    widgets::{safe_text, section_block, tail_input},
};
use crate::{
    modules::{
        catalog::{APPS, Selection},
        pkg,
    },
    os::Host,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph},
};
use std::{path::Path, process::Command};

pub(super) enum Action {
    Stay,
    Back,
    Manual,
    Preview(pkg::UpdatePlan),
}

#[derive(Default)]
enum Mode {
    #[default]
    Search,
    Import,
    Export,
}

pub(super) struct Catalog {
    selection: Selection,
    categories: Vec<&'static str>,
    category: usize,
    libre: bool,
    basket: bool,
    mode: Mode,
    query: String,
    path: String,
    notice: String,
    cursor: ListState,
    area: Rect,
    buttons: Vec<(Rect, KeyCode)>,
}

impl Default for Catalog {
    fn default() -> Self {
        let mut categories = vec!["Tout"];
        for app in APPS.iter() {
            if !categories.contains(&app.category) {
                categories.push(app.category)
            }
        }
        Self {
            selection: Selection::new(),
            categories,
            category: 0,
            libre: false,
            basket: false,
            mode: Mode::Search,
            query: String::new(),
            path: String::new(),
            notice: String::new(),
            cursor: ListState::default().with_selected(Some(0)),
            area: Rect::default(),
            buttons: vec![],
        }
    }
}

impl Catalog {
    fn rows(&self) -> Vec<&str> {
        let mut rows: Vec<_> = APPS
            .iter()
            .filter(|a| {
                (!self.basket || self.selection.apps.contains(a.id))
                    && (!self.libre || a.libre)
                    && (self.category == 0 || self.categories[self.category] == a.category)
                    && a.matches(&self.query)
            })
            .map(|a| a.id)
            .collect();
        if self.basket && !self.libre && self.category == 0 {
            rows.extend(
                self.selection
                    .apps
                    .iter()
                    .filter(|id| !APPS.iter().any(|a| a.id == **id) && id.contains(&self.query))
                    .map(String::as_str),
            );
        }
        rows
    }
    fn reset(&mut self) {
        self.cursor = ListState::default().with_selected(Some(0));
    }
    fn field(&mut self) -> &mut String {
        if matches!(self.mode, Mode::Search) {
            &mut self.query
        } else {
            &mut self.path
        }
    }
    pub(super) fn paste(&mut self, text: &str) {
        self.reset();
        let field = self.field();
        field.extend(
            text.chars()
                .filter(|c| !c.is_control())
                .take(4096usize.saturating_sub(field.len())),
        );
    }
    pub(super) fn editing(&self) -> bool {
        !matches!(self.mode, Mode::Search)
    }
    pub(super) fn click(&mut self, x: u16, y: u16) -> Option<KeyCode> {
        if self.editing() {
            return None;
        }
        if self.area.contains((x, y).into()) && matches!(self.mode, Mode::Search) {
            let i = self.cursor.offset() + usize::from(y - self.area.y);
            if i < self.rows().len() {
                self.cursor.select(Some(i));
                return Some(KeyCode::Char(' '));
            }
        }
        self.buttons
            .iter()
            .find(|(rect, _)| rect.contains((x, y).into()))
            .map(|(_, key)| *key)
    }

    fn transfer(&mut self) -> anyhow::Result<()> {
        let path = Path::new(self.path.trim().trim_matches('"'));
        if matches!(self.mode, Mode::Import) {
            let list = Selection::load(path)?;
            self.selection.apps.extend(list.apps);
            self.basket = true;
            self.clear_filters();
            self.notice = "Liste importée · vérifiez les lignes marquées !".into();
        } else {
            self.selection.save(path)?;
            self.notice = format!("✓ Liste exportée · {}", path.display());
        }
        self.mode = Mode::Search;
        Ok(())
    }
    fn clear_filters(&mut self) {
        self.libre = false;
        self.category = 0;
        self.query.clear();
        self.reset();
    }

    pub(super) fn key(&mut self, key: KeyEvent, host: &Host) -> Action {
        use KeyCode::*;
        self.notice.clear();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let editing = !matches!(self.mode, Mode::Search);
        if editing {
            match key.code {
                Esc => self.mode = Mode::Search,
                Enter => {
                    if let Err(err) = self.transfer() {
                        self.notice = err.to_string()
                    }
                }
                Backspace => {
                    self.path.pop();
                }
                Char('u') if ctrl => self.path.clear(),
                Char(c) if !ctrl => self.paste(&c.to_string()),
                _ => {}
            }
            return Action::Stay;
        }
        let current = self.cursor.selected().unwrap_or_default();
        let rows = self.rows();
        let last = rows.len().saturating_sub(1);
        let selected = rows.get(current).map(|id| id.to_string());
        match key.code {
            Esc => return Action::Back,
            Up => self.cursor.select(Some(current.saturating_sub(1))),
            Down => self.cursor.select(Some((current + 1).min(last))),
            PageUp => self
                .cursor
                .select(Some(current.saturating_sub(self.area.height.into()))),
            PageDown => self
                .cursor
                .select(Some((current + usize::from(self.area.height)).min(last))),
            Home => self.cursor.select(Some(0)),
            End => self.cursor.select(Some(last)),
            Tab | BackTab | Left | Right => {
                let len = self.categories.len();
                let delta = if matches!(key.code, Left | BackTab) {
                    len - 1
                } else {
                    1
                };
                self.category = (self.category + delta) % len;
                self.reset();
            }
            F(2) => {
                self.libre = !self.libre;
                self.reset();
            }
            F(3) => {
                self.basket = !self.basket;
                self.clear_filters();
            }
            F(8) => {
                self.selection.apps.extend(Selection::windows11().apps);
                self.basket = true;
                self.clear_filters();
                self.notice = "Windows 11 · 39 applications ajoutées au profil".into();
            }
            F(4) => return Action::Manual,
            F(5) | F(6) => {
                self.mode = if key.code == F(5) {
                    Mode::Import
                } else {
                    Mode::Export
                };
                self.path = "sayf-apps.toml".into();
            }
            F(7) => {
                if let Some(app) = APPS
                    .iter()
                    .find(|a| Some(a.id) == selected.as_deref() && !a.site.is_empty())
                {
                    let mut browser = if cfg!(windows) {
                        let mut c = Command::new("rundll32.exe");
                        c.arg("url.dll,FileProtocolHandler");
                        c
                    } else if cfg!(target_os = "macos") {
                        Command::new("open")
                    } else {
                        Command::new("xdg-open")
                    };
                    self.notice = match browser
                        .arg(app.site)
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status()
                    {
                        Ok(s) if s.success() => format!("Ouvert · {}", app.site),
                        _ => format!("Ouvrez {}", app.site),
                    };
                }
            }
            Char(' ') => {
                if let Some(id) = selected {
                    if self.selection.apps.remove(&id) {
                        if self.basket {
                            self.cursor
                                .select(Some(current.min(last.saturating_sub(1))))
                        }
                    } else if let Some(app) = APPS.iter().find(|a| a.id == id) {
                        match app.source(host) {
                            Ok(_) => {
                                self.selection.apps.insert(id);
                            }
                            Err(reason) => self.notice = format!("{} · {reason}", app.name),
                        }
                    }
                }
            }
            Enter => match pkg::catalog_plan(host, &self.selection) {
                Ok(plan) => return Action::Preview(plan),
                Err(err) => self.notice = err.to_string(),
            },
            Backspace => {
                self.query.pop();
                self.reset();
            }
            Char('u') if ctrl => self.clear_filters(),
            Char(c) if !ctrl => self.paste(&c.to_string()),
            _ => {}
        }
        Action::Stay
    }

    pub(super) fn draw(&mut self, frame: &mut Frame, body: Rect, host: &Host, palette: &Palette) {
        let [query, filters, main, info, commands] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(2),
            Constraint::Length(1),
        ])
        .areas(body);
        let accent = Style::default()
            .fg(palette.accent)
            .add_modifier(Modifier::BOLD);
        let cyan = Style::default().fg(palette.secondary);
        let (label, value) = match self.mode {
            Mode::Search => ("Recherche", &self.query),
            Mode::Import => ("Importer", &self.path),
            Mode::Export => ("Exporter", &self.path),
        };
        let field = tail_input(value, query.width.saturating_sub(15) as usize);
        let input = if value.is_empty() && matches!(self.mode, Mode::Search) {
            "▏ Tapez un nom, un mot-clé…".into()
        } else {
            format!("{field}▏")
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{label}  "), accent),
                Span::raw(input),
            ])),
            query,
        );
        self.buttons.clear();
        let mut button = |area: Rect, offset: u16, text: String, code: KeyCode| {
            let width =
                (Line::from(text.as_str()).width() as u16).min(area.width.saturating_sub(offset));
            let hit = Rect::new(area.x + offset, area.y, width, 1);
            frame.render_widget(Paragraph::new(text).style(cyan), hit);
            self.buttons.push((hit, code));
            offset + width + 2
        };
        let x = button(
            filters,
            0,
            format!("Tab {}", self.categories[self.category]),
            KeyCode::Tab,
        );
        let x = button(
            filters,
            x,
            format!("F2 {}Libre", if self.libre { "✓ " } else { "" }),
            KeyCode::F(2),
        );
        button(
            filters,
            x,
            if self.basket {
                "F3 Tout"
            } else {
                "F3 Ma liste"
            }
            .into(),
            KeyCode::F(3),
        );
        if matches!(self.mode, Mode::Search) {
            let x = button(commands, 0, "F4 Manuel".into(), KeyCode::F(4));
            let x = button(commands, x, "F5 Importer".into(), KeyCode::F(5));
            let x = button(commands, x, "F6 Exporter".into(), KeyCode::F(6));
            button(commands, x, "F8 Win11".into(), KeyCode::F(8));
        } else {
            frame.render_widget(
                Paragraph::new("Entrée Valider · Ctrl+U Effacer · Échap Annuler").style(accent),
                commands,
            );
        }
        let count = self.selection.apps.len();
        let ready = APPS
            .iter()
            .filter(|a| self.selection.apps.contains(a.id) && a.source(host).is_ok())
            .count();
        let block = section_block(
            format!(
                " {count} cochées · {ready} à installer · {} exclues ",
                count - ready
            ),
            palette,
        );
        self.area = block.inner(main);
        frame.render_widget(block, main);
        let rows = self.rows();
        let mut cursor = self.cursor.clone();
        let selected = rows.get(cursor.selected().unwrap_or_default()).copied();
        let mut detail = String::new();
        let items = rows
            .iter()
            .map(|&id| {
                let checked = self.selection.apps.contains(id);
                let app = APPS.iter().find(|a| a.id == id);
                let result = app.map_or(Err("Inconnue"), |a| a.source(host));
                let name = app.map_or(id, |a| a.name);
                let status = result.map_or_else(|e| e, |_| app.map_or("", |a| a.category));
                if selected == Some(id) {
                    detail = if let Some(a) = app
                        && !a.site.is_empty()
                    {
                        format!("F7 Site officiel · {}", a.site)
                    } else if let Err(reason) = result {
                        format!("{name} · {reason}")
                    } else {
                        format!(
                            "{name} · {status}{}",
                            if app.is_some_and(|a| a.libre) {
                                " · Open source"
                            } else {
                                ""
                            }
                        )
                    };
                }
                let mark = match (checked, result.is_ok()) {
                    (true, true) => "[✓]",
                    (true, false) => "[!]",
                    (false, true) => "[ ]",
                    _ => "[–]",
                };
                let width = usize::from(self.area.width.saturating_sub(7))
                    .min(36)
                    .saturating_sub(if self.area.width < 60 { 13 } else { 0 });
                let title = tail_input(name, width);
                let style = if result.is_err() {
                    Style::default().add_modifier(Modifier::DIM)
                } else if checked {
                    accent
                } else {
                    Style::default()
                };
                ListItem::new(Line::from(vec![
                    Span::styled(format!("{mark} {title:width$} "), style),
                    Span::styled(status, cyan),
                ]))
            })
            .collect::<Vec<_>>();
        if items.is_empty() {
            frame.render_widget(
                Paragraph::new(if self.basket {
                    "Liste vide · F3 pour choisir des applications"
                } else {
                    "Aucun résultat · Ctrl+U pour effacer les filtres"
                }),
                self.area,
            );
        } else {
            frame.render_stateful_widget(
                List::new(items).highlight_symbol("› ").highlight_style(
                    Style::default()
                        .add_modifier(Modifier::REVERSED | Modifier::BOLD)
                        .remove_modifier(Modifier::DIM),
                ),
                self.area,
                &mut cursor,
            );
        }
        self.cursor = cursor;
        frame.render_widget(
            Paragraph::new(vec![
                Line::styled(safe_text(&self.notice), accent),
                Line::raw(detail),
            ]),
            info,
        );
    }
}
