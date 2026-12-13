use super::{
    theme::Palette,
    widgets::{safe_text, section_block, tail_input},
};
use crate::{
    modules::{
        catalog::{APPS, Selection, lookup},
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
use std::{collections::BTreeSet, path::Path, process::Command, sync::mpsc::Receiver};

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
    Compare,
}

pub(super) struct Catalog {
    selection: Selection,
    suspended: Option<(Selection, Vec<String>, Option<Vec<String>>)>,
    recommended: bool,
    recent: Vec<String>,
    undo: Option<Vec<String>>,
    available: bool,
    card: bool,
    pending: Vec<String>,
    inventory: Option<Receiver<BTreeSet<String>>>,
    installed: BTreeSet<String>,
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
            suspended: None,
            recommended: false,
            recent: vec![],
            undo: None,
            available: false,
            card: false,
            pending: vec![],
            inventory: None,
            installed: BTreeSet::new(),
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
    pub(super) fn basket(&self) -> bool {
        self.basket
    }
    fn rows(&self, host: &Host) -> Vec<&str> {
        let mut related = BTreeSet::new();
        if self.recommended {
            for app in self.selection.apps.iter().filter_map(|id| lookup(id)) {
                related.extend(app.tags.split_whitespace().map(|tag| (app.category, tag)));
            }
        }
        let mut rows: Vec<_> = APPS
            .iter()
            .filter(|a| {
                (!self.basket || self.selection.apps.contains(a.id))
                    && (self.suspended.is_none() || self.installed.contains(a.id))
                    && (!self.recommended
                        || (a.source(host).is_ok()
                            && !self.installed.contains(a.id)
                            && self.recommends(a, &related)))
                    && (!self.available || a.source(host).is_ok())
                    && (!self.libre || a.libre)
                    && (self.category == 0 || self.categories[self.category] == a.category)
                    && a.matches(&self.query)
            })
            .map(|a| a.id)
            .collect();
        if self.basket && !self.available && !self.libre && self.category == 0 {
            rows.extend(
                self.selection
                    .apps
                    .iter()
                    .filter(|id| lookup(id).is_none() && id.contains(&self.query))
                    .map(String::as_str),
            );
        }
        rows
    }
    fn recommends(
        &self,
        a: &crate::modules::catalog::App,
        related: &BTreeSet<(&str, &str)>,
    ) -> bool {
        if self.selection.apps.contains(a.id) {
            return false;
        }
        let peers = a
            .tags
            .split_whitespace()
            .any(|word| related.contains(&(a.category, word)));
        peers
            || (self.selection.apps.is_empty()
                && matches!(
                    a.id,
                    "vlc"
                        | "firefox"
                        | "libreoffice"
                        | "7zip"
                        | "keka"
                        | "keepassxc"
                        | "localsend"
                        | "git"
                        | "vscode"
                        | "gimp"
                        | "blender"
                ))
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
    pub(super) fn click(&mut self, x: u16, y: u16, host: &Host) -> Option<KeyCode> {
        if self.editing() {
            return None;
        }
        if self.area.contains((x, y).into()) && matches!(self.mode, Mode::Search) {
            let i = self.cursor.offset() + usize::from(y - self.area.y);
            if i < self.rows(host).len() {
                self.cursor.select(Some(i));
                return Some(KeyCode::Char(' '));
            }
        }
        self.buttons
            .iter()
            .find(|(rect, _)| rect.contains((x, y).into()))
            .map(|(_, key)| *key)
    }

    pub(super) fn poll(&mut self) -> bool {
        if let Some(rx) = &self.inventory {
            match rx.try_recv() {
                Ok(installed) => self.installed = installed,
                Err(std::sync::mpsc::TryRecvError::Empty) => return false,
                _ => {}
            }
            self.inventory = None;
            if self.suspended.is_some() {
                self.notice = format!(
                    "{} détectées · Espace sélectionner · Entrée vérifier · Échap retour",
                    self.installed.len()
                );
            }
            self.reset();
            return true;
        }
        false
    }
    fn comparison(&self, host: &Host) -> Vec<String> {
        self.pending
            .iter()
            .map(|id| {
                let Some(a) = APPS.iter().find(|a| a.id == id) else {
                    return format!("? {id} · inconnu · manuel");
                };
                let status = if self.installed.contains(id) {
                    "déjà installé".to_string()
                } else if a.source(host).is_ok() {
                    "compatible · présence non confirmée".into()
                } else {
                    let opts = super::card::alternatives(a, host);
                    if opts.is_empty() {
                        format!("manuel · {}", a.source(host).err().unwrap_or_default())
                    } else {
                        format!("autre choix · {}", opts.replace('\n', " ou "))
                    }
                };
                format!("{} · {status}", a.name)
            })
            .collect()
    }
    fn apply_import(&mut self, host: &Host) {
        let count = self.pending.len();
        let unavailable = self
            .pending
            .iter()
            .filter(|id| !APPS.iter().any(|a| a.id == **id && a.source(host).is_ok()))
            .count();
        let mut added = Vec::new();
        for id in self.pending.drain(..) {
            if self.selection.apps.insert(id.clone()) {
                self.recent.push(id.clone());
                added.push(id);
            }
        }
        let n = added.len();
        self.undo = Some(added);
        self.mode = Mode::Search;
        self.basket = true;
        self.clear_filters();
        self.notice = format!(
            "{n} ajouts · {} doublons · {unavailable} indisponibles · Ctrl+Z",
            count - n
        );
    }
    fn transfer(&mut self, host: &Host) -> anyhow::Result<()> {
        let path = Path::new(self.path.trim().trim_matches('"'));
        if matches!(self.mode, Mode::Import) {
            let list = Selection::load(path)?;
            self.pending = list.apps.into_iter().collect();
            self.mode = Mode::Compare;
            self.installed.clear();
            self.inventory = Some(crate::modules::inventory::inspect(host));
            self.path.clear();
            self.reset();
            return Ok(());
        } else {
            self.selection.save(path)?;
            self.notice = format!("✓ Liste exportée · {}", path.display());
        }
        self.mode = Mode::Search;
        Ok(())
    }
    fn clear_filters(&mut self) {
        self.libre = false;
        self.recommended = false;
        self.available = false;
        self.category = 0;
        self.query.clear();
        self.reset();
    }

    pub(super) fn key(&mut self, key: KeyEvent, host: &Host) -> Action {
        use KeyCode::*;
        self.notice.clear();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let editing = !matches!(self.mode, Mode::Search);
        if !editing
            && key.modifiers.contains(KeyModifiers::ALT)
            && let Char(c @ '1'..='3') = key.code
        {
            match c {
                '1' => self.category = 0,
                '2' => self.libre = false,
                _ => self.available = false,
            }
            self.reset();
            return Action::Stay;
        }
        if matches!(self.mode, Mode::Compare) {
            let i = self.cursor.selected().unwrap_or_default();
            match key.code {
                Up => self.cursor.select(Some(i.saturating_sub(1))),
                Down => self
                    .cursor
                    .select(Some((i + 1).min(self.pending.len().saturating_sub(1)))),
                Enter => self.apply_import(host),
                Esc => {
                    self.pending.clear();
                    self.mode = Mode::Search;
                    self.reset();
                }
                _ => {}
            }
            return Action::Stay;
        }
        if editing {
            match key.code {
                Esc => self.mode = Mode::Search,
                Enter => {
                    if let Err(err) = self.transfer(host) {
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
        if (ctrl && key.code == Char('x'))
            || key.code == F(15)
            || (key.code == Esc && self.suspended.is_some())
        {
            self.clear_filters();
            self.basket = false;
            if let Some((selection, recent, undo)) = self.suspended.take() {
                self.selection = selection;
                self.recent = recent;
                self.undo = undo;
                self.notice = "Installation · sélection retrouvée".into();
            } else {
                self.suspended = Some((
                    std::mem::replace(&mut self.selection, Selection::new()),
                    std::mem::take(&mut self.recent),
                    self.undo.take(),
                ));
                self.installed.clear();
                self.inventory = Some(crate::modules::inventory::inspect(host));
                self.notice = "Retrait · recherche des installations…".into();
            }
            return Action::Stay;
        }
        if self.suspended.is_some() && matches!(key.code, F(4..=6) | F(16)) {
            self.notice = "Échap pour retrouver le panier d’installation".into();
            return Action::Stay;
        }
        if self.suspended.is_none() && ((ctrl && key.code == Char('r')) || key.code == F(16)) {
            self.recommended = !self.recommended;
            self.basket = false;
            self.reset();
            if self.recommended && self.inventory.is_none() {
                self.inventory = Some(crate::modules::inventory::inspect(host));
            }
            return Action::Stay;
        }
        let current = self.cursor.selected().unwrap_or_default();
        let rows = self.rows(host);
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
            F(8) => self.card = !self.card,
            Char('g') | F(13) if ctrl || key.code == F(13) => {
                self.category = 0;
                self.reset();
            }
            Char('d') | F(14) if ctrl || key.code == F(14) => {
                self.available = !self.available;
                self.reset();
            }
            Char('z') if ctrl => {
                if let Some(ids) = self.undo.take() {
                    for id in ids {
                        self.selection.apps.remove(&id);
                        self.recent.retain(|v| *v != id);
                    }
                    self.notice = "Dernier import annulé".into();
                    self.reset();
                }
            }
            F(2) => {
                self.libre = !self.libre;
                self.reset();
            }
            F(3) => {
                self.basket = !self.basket;
                self.clear_filters();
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
                        self.recent.retain(|v| *v != id);
                        if let Some(undo) = &mut self.undo {
                            undo.retain(|v| *v != id);
                        }
                        if self.basket {
                            self.cursor
                                .select(Some(current.min(last.saturating_sub(1))))
                        }
                    } else if let Some(app) = APPS.iter().find(|a| a.id == id) {
                        match app.source(host) {
                            Ok(_) => {
                                self.recent.push(id.clone());
                                self.selection.apps.insert(id);
                            }
                            Err(reason) => self.notice = format!("{} · {reason}", app.name),
                        }
                    }
                }
            }
            Enter => match if self.suspended.is_some() {
                if self
                    .selection
                    .apps
                    .iter()
                    .all(|id| self.installed.contains(id))
                {
                    pkg::catalog_change(host, &self.selection, pkg::Change::Remove)
                } else {
                    Err(anyhow::anyhow!(
                        "Retrait interrompu · vérifiez les installations"
                    ))
                }
            } else {
                pkg::catalog_plan(host, &self.selection)
            } {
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

    pub(super) fn draw(
        &mut self,
        frame: &mut Frame,
        body: Rect,
        host: &Host,
        palette: &Palette,
        focus: bool,
    ) {
        if matches!(self.mode, Mode::Compare) {
            let title = if self.inventory.is_some() {
                "Comparaison · détection en cours…".into()
            } else {
                format!(
                    "{} en commun · {} dans la liste",
                    self.pending
                        .iter()
                        .filter(|id| self.installed.contains(*id))
                        .count(),
                    self.pending.len()
                )
            };
            let card = super::widgets::rounded_block(palette)
                .title(title)
                .title_bottom(" Entrée  Ajouter à ma liste · Échap  Annuler ");
            frame.render_stateful_widget(
                List::new(self.comparison(host))
                    .block(card)
                    .highlight_symbol("╱ ")
                    .highlight_style(Style::default().add_modifier(Modifier::REVERSED)),
                body,
                &mut self.cursor,
            );
            return;
        }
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
            Mode::Search if self.suspended.is_some() => ("RETRAIT · installées", &self.query),
            Mode::Search if self.recommended => ("Suggestions", &self.query),
            Mode::Search => ("Recherche", &self.query),
            Mode::Import => ("Importer", &self.path),
            Mode::Export => ("Exporter", &self.path),
            Mode::Compare => return,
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
            if self.category == 0 {
                "Tab Tout".into()
            } else {
                format!("{} ×", self.categories[self.category])
            },
            if self.category == 0 {
                KeyCode::Tab
            } else {
                KeyCode::F(13)
            },
        );
        let x = button(
            filters,
            x,
            if self.libre {
                "Libre ×".into()
            } else {
                "F2 Libre".into()
            },
            KeyCode::F(2),
        );
        let x = button(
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
        button(
            filters,
            x,
            if self.available {
                "Ici ×"
            } else {
                "Ctrl+D Ici"
            }
            .into(),
            KeyCode::F(14),
        );
        if matches!(self.mode, Mode::Search) {
            if self.suspended.is_some() {
                let x = button(commands, 0, "^X Retour".into(), KeyCode::F(15));
                button(commands, x, "F8 Fiche".into(), KeyCode::F(8));
            } else {
                let x = button(commands, 0, "F4 Manuel".into(), KeyCode::F(4));
                let x = button(commands, x, "F5 Importer".into(), KeyCode::F(5));
                let x = button(commands, x, "F6 Exporter".into(), KeyCode::F(6));
                let x = button(commands, x, "F8 Fiche".into(), KeyCode::F(8));
                let x = button(commands, x, "^X Retirer".into(), KeyCode::F(15));
                button(commands, x, "^R Idées".into(), KeyCode::F(16));
            }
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
        let split = main.width >= 86 && !focus;
        let [list, card] = if split {
            Layout::horizontal([Constraint::Fill(3), Constraint::Fill(2)])
                .spacing(1)
                .areas(main)
        } else {
            [main, main]
        };
        let block = section_block(
            format!(
                " {count} {} · {ready} {} · {} {} ",
                if count == 1 { "cochée" } else { "cochées" },
                if ready == 1 {
                    "compatible"
                } else {
                    "compatibles"
                },
                count - ready,
                if count - ready == 1 {
                    "exclue"
                } else {
                    "exclues"
                }
            ),
            palette,
        );
        self.area = block.inner(list);
        frame.render_widget(block, list);
        let rows = self.rows(host);
        let mut cursor = self.cursor.clone();
        let selected = rows.get(cursor.selected().unwrap_or_default()).copied();
        let selected_app = APPS.iter().find(|a| Some(a.id) == selected);
        let show_card = split != self.card && selected_app.is_some();
        let result = Line::styled(format!("{} résultats ", rows.len()), cyan);
        if query.width > value.chars().count() as u16 + 30 {
            frame.render_widget(result.right_aligned(), query);
        }
        let mut detail = String::new();
        let items = rows
            .iter()
            .map(|&id| {
                let checked = self.selection.apps.contains(id);
                let app = lookup(id);
                let result = app.map_or(Err("Inconnue"), |a| a.source(host));
                let name = app.map_or(id, |a| a.name);
                let status = if self.installed.contains(id) {
                    "Installée"
                } else {
                    result.map_or_else(|e| e, |_| app.map_or("", |a| a.category))
                };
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
                let title = super::widgets::shorten(name, width);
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
        if show_card && let Some(a) = selected_app {
            if !split {
                frame.render_widget(ratatui::widgets::Clear, card);
            }
            super::card::draw(frame, card, a, host, &self.query, palette);
        }
        let basket = self
            .recent
            .iter()
            .rev()
            .take(3)
            .map(|id| {
                APPS.iter()
                    .find(|a| a.id == id)
                    .map_or(id.as_str(), |a| a.name)
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let mut basket = super::widgets::shorten(&basket, info.width.saturating_sub(9) as usize);
        if count > 3 {
            basket += &format!(" +{}", count - 3)
        }
        let status = if !self.notice.is_empty() {
            Line::styled(safe_text(&self.notice), accent)
        } else if count > 0 {
            Line::styled(format!("✓ {basket}"), cyan)
        } else {
            Line::default()
        };
        let hint = if !self.query.is_empty()
            && let Some(a) = selected_app
        {
            super::card::reason(a, &self.query, palette)
        } else {
            Line::raw(detail)
        };
        frame.render_widget(Paragraph::new(vec![status, hint]), info);
        self.cursor = cursor;
        if !split && show_card {
            self.area = Rect::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::os::Platform;
    #[test]
    fn removal_never_inherits_the_install_list() {
        let mut view = Catalog::default();
        let host = Host::fixture(Platform::Windows, &["winget"]);
        view.selection.apps.insert("vlc".into());
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        view.key(key(KeyCode::F(15)), &host);
        view.inventory = None;
        view.installed.insert("firefox".into());
        assert!(view.selection.apps.is_empty());
        assert_eq!(view.rows(&host), vec!["firefox"]);
        view.key(key(KeyCode::Char(' ')), &host);
        let Action::Preview(plan) = view.key(key(KeyCode::Enter), &host) else {
            panic!("expected a removal preview")
        };
        let text = plan.preview();
        assert!(text.contains("uninstall --id Mozilla.Firefox"));
        assert!(!text.contains("VideoLAN"));
        view.key(key(KeyCode::Esc), &host);
        assert!(view.selection.apps.contains("vlc"));
        assert!(!view.selection.apps.contains("firefox"));
    }
}
