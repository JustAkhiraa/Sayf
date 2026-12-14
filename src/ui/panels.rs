use super::{
    state::{App, Decision, View},
    theme::Palette,
    widgets::{render_footer, rounded_block, safe_text},
};
use crate::config::{Config, Interface};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Constraint, Layout as Grid, Rect},
    style::{Modifier, Style},
    text::Line,
    widgets::{Clear, Paragraph, Wrap},
};

#[derive(Default, PartialEq, Clone, Copy)]
enum Kind {
    #[default]
    Help,
    Preferences,
    Demo,
    Glossary,
    Compare,
    Text,
    Ticket,
    Log,
    Receipt,
    Layout,
}
#[derive(Default)]
pub(super) struct Panel {
    pub(super) controls: Vec<(Rect, KeyCode)>,
    kind: Kind,
    offset: u16,
    query: String,
    selected: usize,
    checked: [bool; 3],
    title: String,
    text: String,
    draft: Interface,
}
impl Panel {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            ..Default::default()
        }
    }
    fn text(kind: Kind, title: &str, text: String) -> Self {
        Self {
            title: title.into(),
            text,
            ..Self::new(kind)
        }
    }
}
impl App {
    pub(super) fn panel_key(&mut self, key: KeyEvent, config: &Config) -> Option<Decision> {
        use KeyCode::*;
        use Kind::*;
        if let Some(panel) = self.panel.as_mut() {
            let mut close = false;
            match (panel.kind, key.code) {
                (_, Esc) => close = true,
                (Preferences, Enter) | (Layout, Enter) => {
                    self.prefs = panel.draft.clone();
                    if self.prefs.dashboard {
                        self.history =
                            crate::modules::history::lines(3, config.lang).unwrap_or_default();
                    }
                    self.prefs_dirty = true;
                    self.notice = Some(
                        config
                            .lang
                            .text("✓ Préférences enregistrées", "✓ Settings saved"),
                    );
                    close = true;
                }
                (Preferences, Char('r' | 'R'))
                    if self.usable && matches!(self.view, View::Menu | View::Settings) =>
                {
                    self.reset = Some(Default::default());
                }
                (Preferences, Char(c)) => {
                    let p = &mut panel.draft;
                    match c {
                        '1' => p.simple = !p.simple,
                        '2' => p.density = (p.density + 1) % 3,
                        '3' => p.calm = !p.calm,
                        '4' => p.guide = !p.guide,
                        '5' => p.ansi = !p.ansi,
                        '6' => p.ascii = !p.ascii,
                        '7' => p.celebrate = !p.celebrate,
                        '8' => p.dashboard = !p.dashboard,
                        '9' => p.reading = !p.reading,
                        _ => {}
                    }
                }
                (Layout, Char(c)) => super::tools::layout_key(&mut panel.draft, c),
                (Demo, Up) => panel.selected = panel.selected.saturating_sub(1),
                (Demo, Down) => panel.selected = (panel.selected + 1).min(2),
                (Demo, Char(' ')) if panel.selected < 3 => {
                    panel.checked[panel.selected] = !panel.checked[panel.selected]
                }
                (Demo, Enter) => panel.selected = 3,
                (Ticket | Receipt, Char('y' | 'Y')) => {
                    return Some(Decision::Copy(panel.text.clone()));
                }
                (Compare, Tab | Left | Right | Char('a' | 'b')) => {
                    panel.selected = 1 - panel.selected
                }
                (Log, Tab) => {
                    panel.selected = 1 - panel.selected;
                    panel.offset = 0;
                    panel.query.clear();
                }
                (Log, Backspace) => {
                    panel.query.pop();
                    panel.offset = 0;
                }
                (Log, Char(c)) if !c.is_control() && panel.query.len() < 128 => {
                    panel.query.push(c);
                    panel.offset = 0;
                }
                (_, Up) => panel.offset = panel.offset.saturating_sub(1),
                (_, Down) => panel.offset = panel.offset.saturating_add(1),
                (_, PageUp) => panel.offset = panel.offset.saturating_sub(8),
                (_, PageDown) => panel.offset = panel.offset.saturating_add(8),
                _ => {}
            }
            if close {
                self.panel = None;
            }
            return Some(Decision::Continue);
        }
        if !self.usable {
            return None;
        }
        if key
            .modifiers
            .contains(crossterm::event::KeyModifiers::CONTROL)
        {
            return None;
        }
        if let View::System(s) = &mut self.view
            && super::tools::handle(s, key.code)
        {
            return Some(Decision::Continue);
        }
        let mut panel = match key.code {
            F(10) => Panel::new(Preferences),
            F(11) => Panel::new(Glossary),
            F(9) => {
                self.focus = !self.focus;
                return Some(Decision::Continue);
            }
            F(12) => Panel::new(Help),
            Char('?') if !self.is_reading() => Panel::new(Help),
            _ => match (&mut self.view, key.code) {
                (View::Menu | View::Settings, Char(',')) => Panel::new(Preferences),
                (View::Explorer(e), Char('e')) if e.draft.is_none() && config.modules.files => {
                    return e.active_file().map(|path| Decision::Edit(path, None));
                }
                (
                    View::Output {
                        reader: true,
                        search,
                        matched_line,
                        ..
                    },
                    Char('e'),
                ) if search.draft.is_none() && config.modules.files => {
                    return self
                        .document
                        .clone()
                        .map(|path| Decision::Edit(path, *matched_line));
                }
                (View::Menu, Char('u')) if config.modules.files => {
                    return Some(Decision::Space(".".into()));
                }
                (View::Explorer(e), Char('u')) if e.draft.is_none() && config.modules.files => {
                    return Some(Decision::Space(e.root.clone()));
                }
                (View::Menu, Char('d')) => Panel::new(Demo),
                (View::Menu, Char('p')) => {
                    let i = self.selection.selected();
                    self.prefs.pinned = if self.prefs.pinned == i { None } else { i };
                    self.prefs_dirty = true;
                    return Some(Decision::Continue);
                }
                (View::Menu, Char('x')) if self.prefs.reboot.is_some() => {
                    self.prefs.reboot = None;
                    self.prefs_dirty = true;
                    return Some(Decision::Continue);
                }
                (View::Menu, Char('r')) => {
                    Panel::text(Receipt, "Reçu · Y copier", self.report.receipt())
                }
                (View::Menu, Char('l')) => Panel::new(Log),
                (View::Menu, Char('g')) => Panel::new(Glossary),
                (View::Themes(_), Char('c')) => Panel::new(Compare),
                (View::Explorer(e), F(8)) => Panel::text(
                    Text,
                    "Chemin complet",
                    e.selection
                        .selected()
                        .and_then(|i| e.entries.get(i))
                        .map(|p| p.display().to_string())
                        .unwrap_or_default(),
                ),
                (View::SearchResults(r), F(8)) => Panel::text(
                    Text,
                    "Chemin complet",
                    r.selection
                        .selected()
                        .and_then(|i| r.hits.get(i))
                        .map(|p| p.path.display().to_string())
                        .unwrap_or_default(),
                ),
                (View::System(s), Char('y')) => {
                    Panel::text(Ticket, "Aperçu privé · Y copier", super::tools::ticket(s))
                }
                (View::System(_), Char('l')) => Panel::new(Layout),

                _ => return None,
            },
        };
        panel.draft = self.prefs.clone();
        if panel.kind == Help {
            panel.title = config
                .lang
                .text("Aide · cet écran", "Help · current screen")
                .into();
            let extra = match &self.view {
                View::Menu => {
                    "[,] Virgule  Apparence et lecture\n[8] Paramètres   puis [R] Réglages par défaut\n1–9  Accès direct   P  Épingler / détacher\nD  Démo   A  Assistant   U  Espace disque\nL  Journal   R  Reçu   G  Lexique\nX  Fermer le rappel de redémarrage"
                }
                View::System(_) => {
                    "I  Intervalle   F  Vue   L  Disposition et seuil\n1 CPU   2 Mémoire   3 Disques   4 Réseau\nD  Tri disque   P  Processus CPU / RAM / arrêt\nC  Cœurs   Y  Ticket privé   Échap  Dézoomer\nEn pause, ← → pour parcourir les mesures"
                }
                View::Catalog => {
                    "Tab  Catégorie   F2  Libre   F3  Ma liste\nF4  Manuel   F5  Importer   F6  Exporter\nF7  Site   F8  Fiche   F9  Concentration\nCtrl+U  Effacer   Ctrl+Z  Annuler l’import\nCtrl+D  Disponibles   Ctrl+G  Toutes catégories\nAlt+1 / 2 / 3  Retirer un filtre"
                }
                View::Settings => {
                    "[,] Virgule  Apparence et lecture\n[R] Rétablir les réglages par défaut"
                }
                View::Themes(_) => "C  Comparer   S  Trier   Tab  Famille",
                View::Explorer(_) => {
                    "/  Filtre   S  Trier   F8  Nom complet\nU  Espace disque   E  Modifier\nB  Favori   Maj+B  Dossier courant"
                }
                View::SearchResults(_) => "F8  Nom complet",
                View::Output { reader: true, .. } => {
                    "/  Chercher   n / N  Suivant / précédent\nE  Modifier   F10 puis 4  Guide de lecture"
                }
                View::Confirm { .. } => "1–4  Options du plan   Flèches  Défiler",
                _ => "",
            };
            panel.text = format!(
                "{}\n{}\n\nF9  Concentration   F10  Apparence\nF11  Lexique   F12  Aide",
                self.shortcuts, extra
            );
        }
        self.panel = Some(panel);
        Some(Decision::Continue)
    }
    pub(super) fn appearance(&self) -> &Interface {
        self.panel
            .as_ref()
            .filter(|p| p.kind == Kind::Preferences)
            .map_or(&self.prefs, |p| &p.draft)
    }
}
const TERMS: &str = "Dépôt\nServeur ou dossier qui propose des logiciels.\n\nDépendance\nComposant nécessaire à un autre logiciel.\n\nRuntime\nEnvironnement partagé pour exécuter des applications.\n\nSwap\nEspace disque utilisé en complément de la mémoire.\n\nRetenu\nPaquet dont la mise à jour est reportée.\n\nIndex\nListe locale des versions proposées par un dépôt.\n\nCask\nPaquet Homebrew pour une application Mac.\n\nFlatpak\nFormat d’applications Linux avec des droits spécifiques.";

pub(super) fn draw(
    frame: &mut Frame,
    area: Rect,
    app: &mut App,
    palette: &Palette,
    config: &Config,
) {
    use Kind::*;
    let Some(p) = &mut app.panel else { return };
    p.controls.clear();
    let width = area.width.min(if p.kind == Compare { 104 } else { 82 });
    let height = area.height.min(26);
    let bounds = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, bounds);
    let (heading, content) = match p.kind {
        Glossary => ("Lexique", TERMS.into()),
        Layout => (
            "Moniteur · disposition",
            super::tools::layout_text(&p.draft),
        ),
        Preferences => {
            let d = &p.draft;
            let lang = config.lang;
            let tick = |v| if v { "[x]" } else { "[ ]" };
            let spacing = [
                lang.text("Normal", "Normal"),
                lang.text("Compact", "Compact"),
                lang.text("Aéré", "Spacious"),
            ][d.density];
            let mut rows = vec![
                format!(
                    "1  {}  {}",
                    tick(d.simple),
                    lang.text("Accueil simplifié", "Simplified home")
                ),
                format!("2  {} · {spacing}", lang.text("Espacement", "Spacing")),
            ];
            for (index, (checked, label)) in [
                (d.calm, lang.text("Réduire les mouvements", "Reduce motion")),
                (
                    d.guide,
                    lang.text(
                        "Souligner la ligne de lecture",
                        "Highlight the current line",
                    ),
                ),
                (d.ansi, lang.text("Couleurs du terminal", "Terminal colors")),
                (d.ascii, lang.text("Symboles simples", "Simple symbols")),
                (
                    d.celebrate,
                    lang.text("Constellation après réussite", "Stars on success"),
                ),
                (d.dashboard, lang.text("Tableau de bord", "Dashboard")),
                (
                    d.reading,
                    lang.text(
                        "Lecture guidée · calme et aérée",
                        "Guided reading · calm and spacious",
                    ),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                rows.push(format!("{}  {}  {label}", index + 3, tick(checked)));
            }
            rows.push(String::new());
            rows.push(
                if d.ascii {
                    "   [ OK ]   ######----   62 %"
                } else {
                    "   ╭──────╮   ━━━━┄┄┄   62 %    ✓  ◉  ╱"
                }
                .to_owned(),
            );
            (
                lang.text("Apparence · aperçu", "Appearance · preview"),
                rows.join("\n"),
            )
        }
        Demo => {
            let mut lines="Choisis avec ↑ ↓ puis coche avec Espace.\nEntrée pour vérifier la sélection fictive.\n\n".to_string();
            for (i, label) in ["Nuage · dessin", "Écho · audio", "Plume · notes"]
                .iter()
                .enumerate()
            {
                lines += &format!(
                    "{}  [{}]  {label}\n",
                    if p.selected == i { "╱" } else { " " },
                    if p.checked[i] { "x" } else { " " }
                );
            }
            if p.selected == 3 {
                lines += &format!(
                    "\n{} choix · aucun programme lancé.\n↑ pour reprendre.",
                    p.checked.iter().filter(|x| **x).count()
                );
            }
            ("Démo · aucune installation", lines)
        }
        Log => {
            let data = if p.selected == 0 {
                &app.report.lines
            } else {
                &app.report.held
            };
            let needle = p.query.to_lowercase();
            let lines = data
                .iter()
                .filter(|s| s.to_lowercase().contains(&needle))
                .cloned()
                .collect::<Vec<_>>();
            let title = if p.selected == 0 {
                "Journal · Tab retenus"
            } else {
                "Retenus · Tab journal"
            };
            (
                title,
                format!(
                    "Recherche  {}▏  ·  {}\n\n{}",
                    p.query,
                    lines.len(),
                    lines.join("\n")
                ),
            )
        }
        Compare => ("Comparaison · Tab alterner", String::new()),
        _ => (p.title.as_str(), p.text.clone()),
    };
    let card = rounded_block(palette)
        .title(format!(" ╱ {heading} "))
        .style(Style::default().fg(palette.text).bg(palette.background));
    let inner = card.inner(bounds);
    frame.render_widget(card, bounds);
    let can_reset = p.kind == Preferences && matches!(app.view, View::Menu | View::Settings);
    let [body, reset, bottom] = Grid::vertical([
        Constraint::Min(1),
        Constraint::Length(u16::from(can_reset)),
        Constraint::Length(1),
    ])
    .areas(inner);
    if can_reset {
        let label = Line::styled(
            format!("[R] {}", super::reset::label(config.lang)),
            Style::default()
                .fg(palette.secondary)
                .add_modifier(Modifier::BOLD),
        );
        let reset_area = Rect {
            width: reset.width.min(label.width() as u16),
            ..reset
        };
        p.controls.push((reset_area, KeyCode::Char('r')));
        frame.render_widget(label, reset_area);
    }
    if p.kind == Preferences {
        let (cancel, save) = render_footer(
            frame,
            bottom,
            config.lang.text("[Échap] Annuler", "[Esc] Cancel"),
            config.lang.text("[Entrée] Enregistrer", "[Enter] Save"),
            palette,
        );
        p.controls
            .extend([(cancel, KeyCode::Esc), (save, KeyCode::Enter)]);
    } else {
        let hint = if p.kind == Layout {
            config.lang.text(
                "Entrée  Enregistrer    Échap  Annuler",
                "Enter  Save    Esc  Cancel",
            )
        } else {
            config.lang.text(
                "Échap  Fermer     ↑ ↓  Défiler",
                "Esc  Close    ↑ ↓  Scroll",
            )
        };
        frame.render_widget(
            Line::styled(
                hint,
                Style::default()
                    .fg(palette.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            bottom,
        );
    }
    if p.kind == Compare
        && let View::Themes(picker) = &app.view
    {
        let themes = [config.theme, picker.preview()];
        let areas = if body.width >= 74 {
            Grid::horizontal([Constraint::Fill(1); 2])
                .split(body)
                .to_vec()
        } else {
            vec![body]
        };
        for (i, r) in areas.iter().enumerate() {
            let index = if areas.len() == 1 { p.selected } else { i };
            let theme = themes[index];
            let colors = Palette::from_theme(theme);
            let scene = vec![
                Line::raw(format!(
                    " {}  ·  {}",
                    ["A", "B"][index],
                    theme.label(config.lang)
                )),
                Line::default(),
                Line::styled(
                    " ╱ 1  Installer",
                    Style::default()
                        .fg(colors.accent)
                        .add_modifier(Modifier::REVERSED),
                ),
                Line::styled(
                    "   2  En cours   ━━━┄┄",
                    Style::default().fg(colors.secondary),
                ),
                Line::raw("   !  Erreur de connexion"),
                Line::styled(
                    "   –  Indisponible",
                    Style::default().add_modifier(Modifier::DIM),
                ),
            ];
            frame.render_widget(
                Paragraph::new(scene).style(Style::default().fg(colors.text).bg(colors.background)),
                *r,
            );
        }
    } else {
        let text = Paragraph::new(safe_text(&content)).wrap(Wrap { trim: false });
        p.offset = p.offset.min(
            text.line_count(body.width)
                .saturating_sub(body.height.into())
                .min(65535) as u16,
        );
        if p.kind == Preferences {
            // Derive hit targets from wrapped lines, including on narrow terminals.
            let mut y = 0;
            for (key, row) in ('1'..='9').zip(content.lines()) {
                let height = Paragraph::new(row)
                    .wrap(Wrap { trim: false })
                    .line_count(body.width) as u16;
                let top = y.max(p.offset);
                let end = (y + height).min(p.offset + body.height);
                if top < end {
                    p.controls.push((
                        Rect::new(body.x, body.y + top - p.offset, body.width, end - top),
                        KeyCode::Char(key),
                    ));
                }
                y += height;
            }
        }
        frame.render_widget(text.scroll((p.offset, 0)), body);
    }
}
