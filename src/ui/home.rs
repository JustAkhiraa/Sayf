use super::{
    state::{App, menu_help, menu_items},
    theme::Palette,
    widgets::{rounded_block, safe_text},
};
use crate::{
    config::{Config, Lang},
    modules::pkg,
    os::Host,
};
use crossterm::event::KeyCode;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Padding, Paragraph, Wrap},
};

impl App {
    pub(super) fn simplified_home(&self) -> bool {
        self.prefs.simple || self.prefs.reading
    }

    fn order(&self) -> Vec<usize> {
        let mut order = if self.simplified_home() {
            vec![0, 1, 3, 7]
        } else {
            (0..9).collect()
        };
        if let Some(i) = self.prefs.pinned {
            order.retain(|v| *v != i);
            order.insert(0, i);
        }
        order
    }
    pub(super) fn move_menu(&mut self, delta: isize) {
        let order = self.order();
        let pos = order
            .iter()
            .position(|i| Some(*i) == self.selection.selected())
            .unwrap_or_default();
        self.selection.select(Some(
            order[pos.saturating_add_signed(delta).min(order.len() - 1)],
        ));
    }
}

/// Keep navigation available even when a notice replaces the second header line.
pub(super) fn header(
    title: &mut Line<'static>,
    area: Rect,
    app: &mut App,
    lang: Lang,
    host: &Host,
    accent: Style,
) {
    let width = usize::from(area.width);
    let short = lang.text("Apparence", "Appearance");
    let long = lang.text("Apparence et lecture", "Appearance and reading");
    let help = lang.text("Aide", "Help");
    let context = if app.prefs.reboot.is_some() {
        format!(
            "  ! Redémarrage · {} · X fermer",
            safe_text(&app.prefs.manager)
        )
    } else if app.focus {
        " · F9 Concentration".into()
    } else {
        format!("  ·  {}", safe_text(&host.label))
    };
    let available = width.saturating_sub(title.width() + Line::from(short).width() + 7);
    if Line::from(context.as_str()).width() <= available {
        title.push_span(context);
    } else if app.prefs.reboot.is_some() {
        title.push_span("  ! Redémarrage [X]");
    }

    let room = width.saturating_sub(title.width() + 3);
    let help_width = 7 + Line::from(help).width();
    let show_help = 4 + Line::from(short).width() + help_width <= room;
    let help_width = if show_help { help_width } else { 0 };
    let name = if 4 + Line::from(long).width() + help_width <= room {
        long
    } else {
        short
    };
    let total = 4 + Line::from(name).width() + help_width;
    title.push_span(" ".repeat(width.saturating_sub(title.width() + total + 1)));
    for (key, label) in [(',', name), ('?', help)] {
        if key == '?' {
            if !show_help {
                break;
            }
            title.push_span("   ");
        }
        let x = title.width() as u16;
        title.push_span(Span::styled(
            format!("[{key}]"),
            accent.add_modifier(Modifier::BOLD),
        ));
        title.push_span(format!(" {label}"));
        let bounds = Rect::new(area.x + x, area.y, title.width() as u16 - x, 1);
        app.menu_shortcuts.push((bounds, KeyCode::Char(key)));
    }
}
pub(super) fn draw(
    frame: &mut Frame,
    body: Rect,
    app: &mut App,
    config: &Config,
    palette: &Palette,
    host: &Host,
) {
    let lang = config.lang;
    let groups = [
        lang.text("Paquets", "Packages"),
        lang.text("Fichiers", "Files"),
        lang.text("Système et réglages", "System and settings"),
    ];
    let mut labels = menu_items(lang);
    if app.simplified_home() {
        labels[0] = lang.text("Entretenir", "Maintain");
        labels[3] = lang.text("Explorer", "Explore");
    }
    let order = app.order();
    let selected = app
        .selection
        .selected()
        .filter(|i| order.contains(i))
        .unwrap_or(order[0]);
    app.selection.select(Some(selected));
    let wide = body.width >= 76 && !app.focus;
    let disabled = lang.text(" · désactivé", " · disabled");
    let [menu, details] = if wide {
        let width = order
            .iter()
            .copied()
            .filter(|&i| App::disabled_module(i, config).is_some())
            .map(|i| 6 + Line::from(labels[i]).width() + Line::from(disabled).width())
            .max()
            .unwrap_or(0)
            .clamp(33, usize::from(body.width - 36));
        Layout::horizontal([Constraint::Length(width as u16), Constraint::Min(1)])
            .spacing(2)
            .areas(body)
    } else {
        Layout::vertical([
            Constraint::Length(if app.focus {
                2
            } else if app.simplified_home() {
                8
            } else {
                12
            }),
            Constraint::Min(0),
        ])
        .areas(body)
    };
    let accent = Style::default()
        .fg(palette.accent)
        .add_modifier(Modifier::BOLD);
    let secondary = Style::default()
        .fg(palette.secondary)
        .add_modifier(Modifier::BOLD);
    let heads = !app.simplified_home() && !app.focus && app.prefs.density != 1;
    let stride = if (app.prefs.reading || app.prefs.density == 2)
        && menu.height >= order.len() as u16 * 2 + if heads { 3 } else { 0 }
    {
        2
    } else {
        1
    };
    let mut y = menu.y;
    let mut last = None;
    for i in order {
        if app.focus && i != selected {
            continue;
        }
        let pinned = app.prefs.pinned == Some(i);
        if heads && !pinned && last != Some(i / 3) {
            frame.render_widget(
                Line::styled(format!("  {}", groups[i / 3]), secondary),
                Rect::new(menu.x, y, menu.width, 1),
            );
            last = Some(i / 3);
            y += 1;
        }
        let row = Rect::new(menu.x, y, menu.width, 1);
        app.menu_rows[i] = row;
        let active = i == selected;
        let marker = if active { "╱" } else { " " };
        let suffix = if App::disabled_module(i, config).is_some() {
            disabled
        } else if pinned {
            "  ★"
        } else {
            ""
        };
        let line = Line::from(vec![
            Span::styled(format!(" {marker} {}  ", i + 1), accent),
            Span::raw(format!("{}{suffix}", labels[i])),
        ]);
        frame.render_widget(
            Paragraph::new(line).style(if active {
                accent.add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
            }),
            row,
        );
        y += stride;
    }
    if details.height == 0 {
        return;
    }
    let enabled = App::disabled_module(selected, config).is_none();
    let help = if enabled {
        menu_help(lang)[selected]
    } else {
        lang.text(
            "Entrée pour ouvrir les paramètres de ce module.",
            "Press Enter to open settings for this module.",
        )
    };
    let mut lines = vec![
        Line::styled(format!("{}  ·  {}", selected + 1, labels[selected]), accent),
        Line::default(),
        Line::raw(help),
    ];
    if !app.focus && selected == 0 && enabled && details.height >= 10 {
        lines.push(Line::default());
        match pkg::update_plan(host, &config.packages) {
            Ok(plan) => {
                lines.push(Line::styled(
                    format!(
                        "{} {}  ·  {}",
                        plan.total_actions(),
                        if plan.total_actions() == 1 {
                            lang.text("étape", "step")
                        } else {
                            lang.text("étapes", "steps")
                        },
                        plan.rights_in(lang)
                    ),
                    secondary,
                ));
                lines.push(Line::raw(lang.text(
                    "Entrée pour vérifier les commandes.",
                    "Press Enter to review commands.",
                )));
            }
            Err(e) => lines.push(Line::raw(e.to_string())),
        }
    }
    if app.prefs.reading && !app.focus {
        if enabled {
            lines.extend([
                Line::default(),
                Line::styled(lang.text("Étape suivante", "Next step"), secondary),
                Line::raw(lang.text(
                    "Entrée pour continuer · Échap pour revenir",
                    "Enter to continue · Esc to return",
                )),
            ]);
        }
    } else if app.prefs.dashboard && !app.focus {
        lines.extend([
            Line::default(),
            Line::styled(
                format!(
                    "{}  ·  {} {}",
                    host.label,
                    crate::modules::catalog::APPS.len(),
                    lang.text("fiches", "apps")
                ),
                secondary,
            ),
            Line::raw(host.available_tools().collect::<Vec<_>>().join(" · ")),
            Line::default(),
            Line::styled(
                format!(
                    "{} · sf h",
                    lang.text("Dernières opérations", "Recent operations")
                ),
                secondary,
            ),
        ]);
        if app.history.is_empty() {
            lines.push(Line::raw(
                lang.text("Aucune opération enregistrée", "No operations recorded"),
            ));
        }
        for row in &app.history {
            lines.push(Line::raw(row.clone()));
        }
    } else if details.height >= 14 && !app.focus {
        lines.extend([
            Line::default(),
            Line::styled(lang.text("Raccourcis", "Shortcuts"), secondary),
            Line::raw(lang.text("P  Épingler     D  Démo", "P  Pin    D  Demo")),
            Line::raw(lang.text("L  Journal      R  Reçu", "L  Log    R  Receipt")),
        ]);
    }
    let card = rounded_block(palette)
        .padding(Padding::horizontal(1))
        .title(format!(
            " ╱ {} ",
            lang.text("Action sélectionnée", "Selected action")
        ));
    if details.height > 5 {
        frame.render_widget(
            Paragraph::new(lines).block(card).wrap(Wrap { trim: true }),
            details,
        );
    } else {
        frame.render_widget(Paragraph::new(help).wrap(Wrap { trim: true }), details);
    }
}
