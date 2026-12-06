use super::{
    state::{App, ITEMS, InputKind, View, confirmation, menu_help, menu_items, palette_matches},
    theme::Palette,
    widgets::{render_footer, rounded_block, safe_text, section_block, shell_block, tail_input},
};
use crate::{
    config::{Config, Lang, Module, Theme},
    modules::{pkg::PlanOption, sys},
    os::Host,
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Text},
    widgets::{LineGauge, List, ListItem, Paragraph, Sparkline, Wrap},
};

pub(super) fn draw(frame: &mut Frame, app: &mut App, host: &Host, config: &Config) {
    let palette = Palette::from_theme(config.theme);
    let lang = config.lang;
    let accent = Style::default().fg(palette.accent);
    let shell = shell_block(&palette);
    let area = shell.inner(frame.area());
    frame.render_widget(shell, frame.area());
    app.menu_area = Rect::default();
    app.back_area = Rect::default();
    app.action_area = Rect::default();
    app.settings_area = Rect::default();
    app.languages_area = Rect::default();
    app.explorer_area = Rect::default();
    app.results_area = Rect::default();
    app.system_controls = Rect::default();
    app.plan_options = [Rect::default(); 4];
    app.search_controls = [Rect::default(); 3];
    app.read_controls = [Rect::default(); 3];
    app.usable = area.width >= 50 && area.height >= 16;
    if !app.usable {
        frame.render_widget(
            Paragraph::new(
                "Terminal trop petit.\nMinimum : 52 × 18.\nÉchap : retour\nCtrl+C : quitter",
            )
            .wrap(Wrap { trim: false }),
            area,
        );
        return;
    }

    let [header, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(2),
    ])
    .areas(area);
    frame.render_widget(
        Paragraph::new(format!(
            "{} · {}",
            host.label,
            match config.theme {
                Theme::Obsidian => "Obsidian",
                Theme::Parchment => "Papier",
            }
        ))
        .style(accent),
        header,
    );

    let (back, action) = match &mut app.view {
        View::Menu => {
            let [menu, details] = if body.width >= 76 {
                Layout::horizontal([Constraint::Length(31), Constraint::Min(1)]).areas(body)
            } else {
                Layout::vertical([
                    Constraint::Length(ITEMS.len().min(body.height as usize) as u16),
                    Constraint::Min(0),
                ])
                .areas(body)
            };
            app.menu_area = menu;
            let labels = menu_items(lang);
            let items = labels.iter().enumerate().map(|(i, label)| {
                let suffix = if App::enabled(i, config) {
                    ""
                } else {
                    lang.text(" · désactivé", " · disabled")
                };
                ListItem::new(format!("{}  {label}{suffix}", i + 1))
            });
            frame.render_stateful_widget(
                List::new(items)
                    .highlight_symbol("➜ ")
                    .highlight_style(accent.add_modifier(Modifier::BOLD)),
                menu,
                &mut app.selection,
            );
            let selected = app.selection.selected().unwrap_or_default();
            let text = Text::from(vec![
                Line::styled(labels[selected], accent.add_modifier(Modifier::BOLD)),
                Line::from(""),
                Line::from(menu_help(lang)[selected]),
                Line::from(""),
                Line::from(lang.text("Entrée ou clic pour ouvrir", "Press Enter or click to open")),
            ]);
            frame.render_widget(Paragraph::new(text).wrap(Wrap { trim: true }), details);
            (
                lang.text(
                    "[Q] Quitter\n[Ctrl+P] Palette · [H] Historique",
                    "[Q] Quit\n[Ctrl+P] Palette",
                ),
                lang.text("[Entrée] Ouvrir", "[Enter] Open"),
            )
        }
        View::SearchResults(results) => {
            let title = if results.recent {
                lang.text(" Historique ", " Recent files ")
            } else if results.limited {
                lang.text(" Résultats · aperçu limité ", " Results · preview limited ")
            } else {
                lang.text(" Résultats ", " Results ")
            };
            let block = section_block(title, &palette);
            let area = block.inner(body);
            frame.render_widget(block, body);
            if results.hits.is_empty() {
                frame.render_widget(
                    Paragraph::new(lang.text("Aucun résultat", "No results")),
                    area,
                );
            } else {
                app.results_area = area;
                let rows = results
                    .hits
                    .iter()
                    .map(|hit| ListItem::new(safe_text(&hit.display()).replace(['\n', '\t'], " ")));
                frame.render_stateful_widget(
                    List::new(rows)
                        .highlight_symbol("➜ ")
                        .highlight_style(accent),
                    area,
                    &mut results.selection,
                );
            }
            (
                lang.text("[Échap] Retour", "[Esc] Back"),
                lang.text("[Entrée] Lire\n[Y] Copier", "[Enter] Read\n[Y] Copy"),
            )
        }
        View::Explorer(explorer) => {
            let block = section_block(safe_text(&explorer.root.display().to_string()), &palette);
            let area = block.inner(body);
            frame.render_widget(block, body);
            app.explorer_area = area;
            let entries = explorer.entries.iter().map(|path| {
                let icon = if path.is_dir() { "▸" } else { "·" };
                ListItem::new(format!(
                    "{icon} {}",
                    path.file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy()
                        .escape_debug()
                ))
            });
            frame.render_stateful_widget(
                List::new(entries)
                    .highlight_symbol("➜ ")
                    .highlight_style(accent),
                area,
                &mut explorer.selection,
            );
            (
                lang.text("[Échap] Retour\n[⌫] Remonter", "[Esc] Back\n[⌫] Parent"),
                lang.text(
                    "[Entrée] Ouvrir\n[A] Masqués [D] Diff [T] Arbre [L] Détails",
                    "[Enter] Open\n[A] Hidden [D] Diff [T] Tree [L] Details",
                ),
            )
        }
        View::Settings => {
            let language = lang.label();
            let mut lines = format!(
                "[L] {} · {language}\n[T] {} · {}\n[V] {} · {}",
                lang.text("Langue", "Language"),
                lang.text("Thème", "Theme"),
                config.theme.name(),
                lang.text("Mode FR", "French commands"),
                config.vf_mode.name(),
            );
            for (index, module) in Module::ALL.into_iter().enumerate() {
                let state = if module.enabled(&config.modules) {
                    "✓"
                } else {
                    "—"
                };
                lines.push_str(&format!("\n[{}] {} · {state}", index + 1, module.key()));
            }
            let block = section_block(lang.text(" Paramètres ", " Settings "), &palette);
            let mut rows = block.inner(body);
            rows.height = rows.height.min(7);
            app.settings_area = rows;
            frame.render_widget(Paragraph::new(lines).block(block), body);
            (lang.text("[Échap] Retour", "[Esc] Back"), "")
        }
        View::Languages(selection) => {
            let block = section_block(lang.text("Langue", "Language"), &palette);
            let area = block.inner(body);
            frame.render_widget(block, body);
            app.languages_area = area;
            let entries = Lang::ALL
                .map(|entry| ListItem::new(format!("{}  {}", entry.name(), entry.label())));
            frame.render_stateful_widget(
                List::new(entries)
                    .highlight_symbol("➜ ")
                    .highlight_style(accent),
                area,
                selection,
            );
            (
                lang.text("[Échap] Retour", "[Esc] Back"),
                lang.text("[Entrée] Choisir", "[Enter] Select"),
            )
        }
        View::Palette { query, cursor } => {
            let [field, matches] =
                Layout::vertical([Constraint::Length(3), Constraint::Min(1)]).areas(body);
            frame.render_widget(
                Paragraph::new(tail_input(
                    query,
                    usize::from(field.width.saturating_sub(2)),
                ))
                .block(
                    rounded_block(&palette)
                        .title(lang.text(" Chercher une commande ", " Find a command ")),
                ),
                field,
            );
            let items = palette_matches(query, lang)
                .enumerate()
                .map(|(index, (_, title))| {
                    if index == *cursor {
                        ListItem::new(format!("➜ {title}"))
                            .style(accent.add_modifier(Modifier::BOLD))
                    } else {
                        ListItem::new(format!("  {title}"))
                    }
                })
                .collect::<Vec<_>>();
            if items.is_empty() {
                frame.render_widget(
                    Paragraph::new(lang.text("Aucune commande", "No command found")),
                    matches,
                );
            } else {
                frame.render_widget(List::new(items), matches);
            }
            ("[Échap] Retour", "[Entrée] Ouvrir")
        }
        View::Input { kind, value, error } => {
            let [label, input, help] = Layout::vertical([
                Constraint::Length(2),
                Constraint::Length(3),
                Constraint::Min(1),
            ])
            .areas(body);
            frame.render_widget(
                Paragraph::new(kind.title(lang)).style(accent.add_modifier(Modifier::BOLD)),
                label,
            );
            let input_block = rounded_block(&palette);
            let inside = input_block.inner(input);
            let tail = tail_input(value, inside.width.saturating_sub(1) as usize);
            let caret = if matches!(kind, InputKind::Search) && app.search_options.edit_root {
                ""
            } else {
                "▏"
            };
            frame.render_widget(
                Paragraph::new(format!("{tail}{caret}")).block(input_block),
                input,
            );
            let mut lines = vec![Line::from(kind.help(lang)), Line::from("")];
            let mut help = help;
            if matches!(kind, InputKind::Search) {
                let [directory, flags, rest] = Layout::vertical([
                    Constraint::Length(1),
                    Constraint::Length(1),
                    Constraint::Min(1),
                ])
                .areas(help);
                help = rest;
                let [hidden, ignore_case] =
                    Layout::horizontal([Constraint::Fill(1); 2]).areas(flags);
                app.search_controls = [directory, hidden, ignore_case];
                let options = &app.search_options;
                let root = if options.root.is_empty() {
                    "."
                } else {
                    &options.root
                };
                let focus = if options.edit_root { "▏" } else { "" };
                frame.render_widget(
                    Paragraph::new(format!(
                        "[Tab] {} · {}{focus}",
                        lang.text("Dossier", "Directory"),
                        tail_input(root, directory.width.saturating_sub(16) as usize)
                    ))
                    .style(accent),
                    directory,
                );
                for (rect, enabled, label) in [
                    (
                        hidden,
                        options.hidden,
                        lang.text("Ctrl+G Masqués", "Ctrl+G Hidden"),
                    ),
                    (
                        ignore_case,
                        options.ignore_case,
                        lang.text("Ctrl+R Ignorer la casse", "Ctrl+R Ignore case"),
                    ),
                ] {
                    let mark = if enabled { 'x' } else { ' ' };
                    frame.render_widget(
                        Paragraph::new(format!("[{mark}] {label}")).style(accent),
                        rect,
                    );
                }
            }
            if matches!(kind, InputKind::Read) {
                let [buttons, rest] =
                    Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).areas(help);
                help = rest;
                let controls: [Rect; 3] =
                    Layout::horizontal([Constraint::Fill(1); 3]).areas(buttons);
                app.read_controls = controls;
                let options = [
                    (app.reader.numbered, lang.text("^N Numéros", "^N Numbers")),
                    (app.reader.color, lang.text("^K Couleur", "^K Color")),
                    (app.reader.git, "^G Git"),
                ];
                for (rect, (enabled, title)) in controls.into_iter().zip(options) {
                    let mark = if enabled { 'x' } else { ' ' };
                    frame.render_widget(
                        Paragraph::new(format!("[{mark}] {title}")).style(accent),
                        rect,
                    );
                }
            }
            if let Some(error) = error {
                lines.push(Line::styled(
                    safe_text(error),
                    accent.add_modifier(Modifier::BOLD),
                ));
            }
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), help);
            (
                lang.text("[Échap] Retour", "[Esc] Back"),
                lang.text("[Entrée] Continuer", "[Enter] Continue"),
            )
        }
        View::Output {
            title,
            lines,
            scroll,
            horizontal,
        } => {
            let block = if title == "Erreur du gestionnaire" {
                let red = if super::theme::no_color() {
                    palette.accent
                } else {
                    ratatui::style::Color::Red
                };
                rounded_block(&palette)
                    .title(format!(" {title} "))
                    .border_style(Style::default().fg(red))
            } else {
                section_block(format!(" {title} "), &palette)
            };
            let rendered = app.code.as_ref().map_or_else(
                || {
                    lines
                        .iter()
                        .map(|line| {
                            let style = match (title.as_str(), line.as_bytes().first()) {
                                ("Diff Git", Some(b'+')) if !super::theme::no_color() => {
                                    Style::default().fg(ratatui::style::Color::Green)
                                }
                                ("Diff Git", Some(b'-')) if !super::theme::no_color() => {
                                    Style::default().fg(ratatui::style::Color::Red)
                                }
                                ("Diff Git", Some(b'@')) => Style::default().fg(palette.secondary),
                                _ => Style::default(),
                            };
                            Line::styled(line.as_str(), style)
                        })
                        .collect::<Vec<_>>()
                },
                Clone::clone,
            );
            frame.render_widget(
                Paragraph::new(Text::from(rendered))
                    .block(block)
                    .scroll((*scroll, *horizontal)),
                body,
            );
            (
                lang.text("[Échap] Retour", "[Esc] Back"),
                lang.text("[↑↓←→] Défiler\n[Y] Copier", "[↑↓←→] Scroll\n[Y] Copy"),
            )
        }
        View::Loading { kind, .. } => {
            let frames = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
            let progress =
                frames[((app.started.elapsed().as_millis() / 100) % frames.len() as u128) as usize];
            frame.render_widget(
                Paragraph::new(format!(
                    "{}\n\n{progress} {}",
                    kind.title(lang),
                    lang.text(
                        "Lecture en cours…\nÉchap pour annuler.",
                        "Reading…\nPress Esc to cancel."
                    ),
                ))
                .wrap(Wrap { trim: false }),
                body,
            );
            (lang.text("[Échap] Annuler", "[Esc] Cancel"), "")
        }
        View::Confirm {
            plan,
            scroll,
            horizontal,
        } => {
            let [controls, preview] =
                Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).areas(body);
            let rooms: [Rect; 2] = Layout::vertical([Constraint::Length(1); 2]).areas(controls);
            for (row, room) in rooms.into_iter().enumerate() {
                let cells: [Rect; 2] = Layout::horizontal([Constraint::Fill(1); 2]).areas(room);
                for (column, rect) in cells.into_iter().enumerate() {
                    let index = row * 2 + column;
                    let option = PlanOption::ALL[index];
                    if plan.supports(option) {
                        let mark = if plan.enabled(option) { 'x' } else { ' ' };
                        frame.render_widget(
                            Paragraph::new(format!(
                                "{} [{mark}] {}",
                                index + 1,
                                option.label(lang)
                            ))
                            .style(accent),
                            rect,
                        );
                        app.plan_options[index] = rect;
                    }
                }
            }
            frame.render_widget(
                Paragraph::new(safe_text(&confirmation(plan, lang))).scroll((*scroll, *horizontal)),
                preview,
            );
            (
                lang.text("[Échap] Annuler", "[Esc] Cancel"),
                if plan.enabled(PlanOption::Simulation) {
                    lang.text("[O] Simuler", "[O] Preview")
                } else {
                    lang.text("[O] Exécuter", "[O] Execute")
                },
            )
        }
        View::System(system) => {
            let controls = Rect {
                y: header.y + 1,
                height: 1,
                ..header
            };
            app.system_controls = controls;
            let [interval, filter] =
                Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(controls);
            frame.render_widget(
                Paragraph::new(format!("[I] {} ms", system.interval.as_millis())).style(accent),
                interval,
            );
            frame.render_widget(
                Paragraph::new(format!("[F] {}", system.section.label(lang))).style(accent),
                filter,
            );
            let mut measures = body;
            if matches!(system.section, sys::Section::All | sys::Section::Core)
                && body.width >= 64
                && body.height >= 10
                && let Some(snapshot) = &system.snapshot
            {
                let [graphs, rest] =
                    Layout::vertical([Constraint::Length(3), Constraint::Min(1)]).areas(body);
                measures = rest;
                let [gauges, histories] =
                    Layout::horizontal([Constraint::Percentage(59), Constraint::Percentage(41)])
                        .areas(graphs);
                let meter_areas: [Rect; 3] =
                    Layout::vertical([Constraint::Length(1); 3]).areas(gauges);
                let memory = sys::percent(snapshot.memory_used, snapshot.memory_total);
                let disks = snapshot
                    .disks
                    .iter()
                    .map(|disk| sys::percent(disk.used, disk.total))
                    .max();
                let metrics = [
                    ("CPU", Some(snapshot.cpu.clamp(0.0, 100.0) as u64)),
                    ("RAM", Some(memory)),
                    ("Disque max", disks),
                ];
                let graph_style = Style::default().fg(palette.secondary);
                for ((name, value), area) in metrics.into_iter().zip(meter_areas) {
                    let label = value.map_or_else(
                        || format!("{name} · —"),
                        |value| format!("{name} · {value}%"),
                    );
                    frame.render_widget(
                        LineGauge::default()
                            .label(label)
                            .ratio(value.unwrap_or_default() as f64 / 100.0)
                            .filled_style(graph_style),
                        area,
                    );
                }
                let [legend, cpu, memory] =
                    Layout::vertical([Constraint::Length(1); 3]).areas(histories);
                frame.render_widget(
                    Paragraph::new("Historique CPU / RAM").style(graph_style),
                    legend,
                );
                for (area, history) in
                    [(cpu, &system.cpu_history), (memory, &system.memory_history)]
                {
                    let samples = history
                        .iter()
                        .skip(history.len().saturating_sub(usize::from(area.width)))
                        .copied()
                        .collect::<Vec<_>>();
                    frame.render_widget(
                        Sparkline::default()
                            .data(&samples)
                            .max(100)
                            .style(graph_style),
                        area,
                    );
                }
            }
            let text = system.snapshot.as_ref().map_or_else(
                || {
                    lang.text("Mesure du CPU en cours…", "Sampling the CPU…")
                        .into()
                },
                |snapshot| snapshot.lines(system.section, lang).join("\n"),
            );
            let status = if system.paused {
                lang.text(" Système · en pause ", " System · paused ")
            } else {
                lang.text(" Système · en direct ", " System · live ")
            };
            frame.render_widget(
                Paragraph::new(text)
                    .block(section_block(status, &palette))
                    .scroll((system.scroll, system.horizontal)),
                measures,
            );
            (
                if app.standalone {
                    "[Échap] Quitter\n[↑↓] Défiler"
                } else {
                    "[Échap] Retour\n[↑↓] Défiler"
                },
                if system.paused {
                    "[Espace] Reprendre\n[←→] Défiler"
                } else {
                    "[Espace] Pause\n[←→] Défiler"
                },
            )
        }
    };

    let (back_area, action_area) = render_footer(frame, footer, back, action, &palette);
    app.back_area = back_area;
    app.action_area = action_area;
}
