use super::{
    home,
    state::{App, InputKind, View, confirmation, menu_items, palette_matches},
    theme::Palette,
    widgets::{render_footer, rounded_block, safe_text, section_block, shell_block, tail_input},
};
use crate::{
    config::{Config, Lang, Module},
    modules::pkg::PlanOption,
    os::Host,
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span, Text},
    widgets::{List, ListItem, Paragraph, Wrap},
};

pub(super) fn draw(frame: &mut Frame, app: &mut App, host: &Host, config: &Config) {
    let theme = match &app.view {
        View::Themes(picker) => picker.preview(),
        _ => config.theme,
    };
    app.crumbs.clear();
    let mut palette = Palette::from_theme(theme);
    if app.appearance().ansi && !matches!(app.view, View::Themes(_)) {
        use ratatui::style::Color;
        palette.background = Color::Reset;
        palette.text = Color::Reset;
        if !super::theme::no_color() && theme.allows_color() {
            palette.accent = Color::Cyan;
            palette.secondary = Color::Yellow;
        }
    }
    let lang = config.lang;
    let accent = Style::default().fg(palette.accent);
    let shell = shell_block(&palette);
    let area = shell.inner(frame.area());
    frame.render_widget(shell, frame.area());
    app.menu_rows.fill(Rect::default());
    app.menu_shortcuts.clear();
    app.full_menu_area = Rect::default();
    app.back_area = Rect::default();
    app.action_area = Rect::default();
    app.reader_find_area = Rect::default();
    app.settings_area = Rect::default();
    app.languages_area = Rect::default();
    app.themes_area = Rect::default();
    app.favorites_area = Rect::default();
    app.explorer_area = Rect::default();
    app.results_area = Rect::default();
    app.system_controls = Rect::default();
    app.plan_options = [Rect::default(); 4];
    app.search_controls = [Rect::default(); 5];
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
    if let Some(page) = app.guide_page {
        (app.back_area, app.action_area) = super::guide::draw(frame, area, page, lang, &palette);
        return;
    }

    let [header, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(2),
    ])
    .areas(area);
    let location = match &app.view {
        View::Catalog => "Installer · Catalogue",
        View::Menu => lang.text("Accueil", "Home"),
        View::Settings | View::Languages(_) | View::Themes(_) => menu_items(lang)[7],
        View::Favorites(_) => lang.text("Favoris", "Favorites"),
        View::Explorer(_) => menu_items(lang)[3],
        View::SearchResults(results) if results.recent => lang.text("Historique", "Recent files"),
        View::SearchResults(_) => menu_items(lang)[5],
        View::Palette { .. } => lang.text("Chercher une commande", "Find a command"),
        View::Input { kind, .. } | View::Loading { kind, .. } => kind.title(lang),
        View::Output { .. } => lang.text("Aperçu", "Preview"),
        View::Confirm { .. } if app.from_catalog => lang.text("Vérification", "Review"),
        View::Confirm { .. } => lang.text("Paquets", "Packages"),
        View::System(_) => menu_items(lang)[6],
    };
    let mut title = Line::default();
    if !matches!(app.view, View::Menu) && !app.standalone {
        let home = lang.text("Accueil", "Home");
        app.crumbs
            .push((Rect::new(header.x, header.y, home.len() as u16, 1), 10));
        title.push_span(Span::styled(
            format!("{home} › "),
            Style::default().fg(palette.secondary),
        ));
    }
    if let Some(parent) = app.parent_label(lang) {
        let x = header.x + title.width() as u16;
        app.crumbs.push((
            Rect::new(x, header.y, Line::raw(parent).width() as u16, 1),
            1,
        ));
        title.push_span(Span::styled(
            format!("{parent} › "),
            Style::default().fg(palette.secondary),
        ));
    }
    title.push_span(Span::styled(location, accent.add_modifier(Modifier::BOLD)));
    if matches!(app.view, View::Menu) {
        home::header(&mut title, header, app, lang, host, accent);
    } else {
        if app.focus {
            title.push_span(Span::raw(" · F9 Concentration"));
        } else if title.width() + host.label.len() + 11 < header.width as usize {
            title.push_span(Span::raw(format!("  ·  {}", safe_text(&host.label))));
        }
        if title.width() + 10 <= header.width as usize {
            title.push_span(Span::styled(
                format!(
                    "{:>width$}",
                    if app.is_reading() {
                        lang.text("F12 Aide", "F12 Help")
                    } else {
                        lang.text("? Aide", "? Help")
                    },
                    width = header.width as usize - title.width() - 1
                ),
                accent,
            ));
        }
    }
    let mut header_lines = vec![title];
    let description = app.notice.unwrap_or_else(|| {
        if matches!(app.view, View::Menu) {
            lang.text(
                "↑ ↓ Choisir · [F1] Guide · [F2] Favoris",
                "↑ ↓ Choose · [F1] Guide · [F2] Favorites",
            )
        } else if config.guided {
            super::guide::hint(&app.view, lang)
        } else if matches!(app.view, View::Explorer(_)) {
            lang.text(
                "[B] Favori · [Maj+B] Dossier courant",
                "[B] Favorite · [Shift+B] This folder",
            )
        } else {
            ""
        }
    });
    if !description.is_empty() && !matches!(app.view, View::System(_)) {
        header_lines.push(Line::from(description));
    }
    if matches!(app.view, View::Menu)
        && let (Some(first), Some(second)) = (description.find("[F1]"), description.find("[F2]"))
        && first < second
    {
        let guide = Line::from(&description[..first]).width() as u16;
        let favorites = Line::from(&description[..second]).width() as u16;
        if favorites < header.width {
            let guide_width =
                Line::from(description[first..second].trim_end_matches([' ', '·'])).width() as u16;
            let favorites_width = Line::from(&description[second..]).width() as u16;
            for (x, width, n) in [(guide, guide_width, 1), (favorites, favorites_width, 2)] {
                app.menu_shortcuts.push((
                    Rect::new(header.x + x, header.y + 1, width.min(header.width - x), 1),
                    crossterm::event::KeyCode::F(n),
                ));
            }
        }
    }
    frame.render_widget(Paragraph::new(header_lines), header);

    let (back, action) = match &mut app.view {
        View::Catalog => {
            app.catalog.draw(frame, body, host, &palette, app.focus);
            if app.catalog.editing() {
                ("[Échap] Annuler", "[Entrée] Valider")
            } else {
                (
                    "[Échap] Retour\n[↑↓] Choisir",
                    "[Entrée] Voir le plan\n[Espace] Cocher",
                )
            }
        }
        View::Menu => {
            home::draw(frame, body, app, config, &palette, host);
            (
                if app.simplified_home() {
                    lang.text("[Q] Quitter\n[0] Menu complet", "[Q] Quit\n[0] Full menu")
                } else {
                    lang.text("[Q] Quitter\n[H] Historique", "[Q] Quit\n[H] Recent files")
                },
                lang.text(
                    "[Entrée] Ouvrir\n[Ctrl+P] Recherche rapide",
                    "[Enter] Open\n[Ctrl+P] Quick search",
                ),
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
            let block = section_block(format!("{}· {} ", title, results.hits.len()), &palette);
            let area = block.inner(body);
            frame.render_widget(block, body);
            if results.hits.is_empty() {
                frame.render_widget(
                    Paragraph::new(if results.recent {
                        lang.text(
                            "Les fichiers ouverts apparaissent ici.",
                            "Files you open appear here.",
                        )
                    } else {
                        lang.text(
                            "Aucun résultat. Essayez un autre mot ou un autre dossier.",
                            "No results. Try another word or folder.",
                        )
                    })
                    .wrap(Wrap { trim: true }),
                    area,
                );
            } else {
                app.results_area = area;
                let rows = results.hits.iter().map(|hit| {
                    let one_line = |text: &str| safe_text(text).replace(['\n', '\t'], " ");
                    let mut row = vec![Span::raw(one_line(&hit.path.to_string_lossy()))];
                    if let Some(number) = hit.line {
                        row.push(Span::styled(format!(":{number}:"), accent));
                        row.push(Span::raw(one_line(&hit.text)));
                    }
                    ListItem::new(Line::from(row))
                });
                frame.render_stateful_widget(
                    List::new(rows)
                        .highlight_symbol("➜ ")
                        .highlight_style(accent),
                    area,
                    &mut results.selection,
                );
            }
            (
                if results.recent {
                    lang.text("[Échap] Retour", "[Esc] Back")
                } else {
                    lang.text("[Échap] Modifier", "[Esc] Edit search")
                },
                if results.hits.is_empty() {
                    ""
                } else {
                    lang.text(
                        "[Entrée] Lire\n[Y] Copie · [B] Favori",
                        "[Enter] Read\n[Y] Copy · [B] Favorite",
                    )
                },
            )
        }
        View::Explorer(explorer) => {
            let pinned = |path: &std::path::Path| {
                path.to_str()
                    .is_some_and(|path| config.favorites.iter().any(|favorite| favorite == path))
            };
            let root = safe_text(&explorer.root.display().to_string());
            let title = if pinned(&explorer.root) {
                format!("★ {root}")
            } else {
                root
            };
            let block = section_block(title, &palette);
            let area = block.inner(body);
            frame.render_widget(block, body);
            app.explorer_area = area;
            let status = Rect::new(header.x, header.y + 1, header.width, 1);
            let guide = if let Some(draft) = &explorer.draft {
                let label = lang.text("Filtrer par nom", "Filter by name");
                let tail = tail_input(
                    draft,
                    usize::from(status.width).saturating_sub(Line::from(label).width() + 4),
                );
                format!("{label} · {tail}▏")
            } else if explorer.filter.is_empty() {
                format!(
                    "{} · {} {}",
                    lang.text("[/] Filtrer", "[/] Filter"),
                    lang.text("[S] Tri", "[S] Sort"),
                    explorer.sort.label(lang)
                )
            } else {
                let label = format!(
                    "{} · {} · {}",
                    lang.text("[/] Filtre", "[/] Filter"),
                    explorer.entries.len(),
                    explorer.sort.label(lang)
                );
                let tail = tail_input(
                    &explorer.filter,
                    usize::from(status.width)
                        .saturating_sub(Line::from(label.as_str()).width() + 3),
                );
                format!("{label} · {tail}")
            };
            if app.notice.is_none() {
                frame.render_widget(Paragraph::new(guide).style(accent), status);
            }
            let entries = explorer.entries.iter().map(|path| {
                let icon = if path.is_dir() { "▸" } else { "·" };
                let star = if pinned(path) { "★" } else { "" };
                ListItem::new(format!(
                    "{icon}{star} {}",
                    super::widgets::shorten(
                        &path
                            .file_name()
                            .unwrap_or(path.as_os_str())
                            .to_string_lossy()
                            .escape_debug()
                            .to_string(),
                        area.width.saturating_sub(6) as usize
                    )
                ))
            });
            frame.render_stateful_widget(
                List::new(entries)
                    .highlight_symbol("➜ ")
                    .highlight_style(accent),
                area,
                &mut explorer.selection,
            );
            if explorer.entries.is_empty() {
                frame.render_widget(
                    Paragraph::new(
                        if explorer
                            .draft
                            .as_deref()
                            .unwrap_or(&explorer.filter)
                            .is_empty()
                        {
                            lang.text(
                                "Aucun fichier visible dans ce dossier.",
                                "No visible files in this folder.",
                            )
                        } else {
                            lang.text(
                                "Aucun nom ne correspond au filtre.",
                                "No names match the filter.",
                            )
                        },
                    )
                    .wrap(Wrap { trim: true }),
                    area,
                );
            }
            if explorer.draft.is_some() {
                (
                    lang.text("[Échap] Annuler", "[Esc] Cancel"),
                    lang.text("[Entrée] Garder le filtre", "[Enter] Keep filter"),
                )
            } else {
                (
                    lang.text("[Échap] Retour\n[⌫] Remonter", "[Esc] Back\n[⌫] Parent"),
                    lang.text(
                        "[Entrée] Ouvrir\n[B] Favori · [Maj+B] Dossier",
                        "[Enter] Open\n[B] Favorite · [Shift+B] Folder",
                    ),
                )
            }
        }
        View::Settings => {
            let language = lang.label();
            let mut lines = format!(
                "[L] {} · {language}\n[T] {} · {}\n[V] {} · {}",
                lang.text("Langue", "Language"),
                lang.text("Thème", "Theme"),
                config.theme.label(lang),
                lang.text("Mode FR", "French commands"),
                config.vf_mode.name(),
            );
            for (index, module) in Module::ALL.into_iter().enumerate() {
                let label = match module {
                    Module::Packages => lang.text("Paquets", "Packages"),
                    Module::Files => lang.text("Fichiers", "Files"),
                    Module::Search => lang.text("Recherche", "Search"),
                    Module::System => lang.text("Moniteur système", "System monitor"),
                };
                let state = if module.enabled(&config.modules) {
                    "✓"
                } else {
                    "—"
                };
                lines.push_str(&format!("\n[{}] {label} · {state}", index + 1));
            }
            lines.push_str(&format!(
                "\n[G] {} · {}",
                lang.text("Mode guidé", "Guided mode"),
                if config.guided {
                    lang.text("actif", "on")
                } else {
                    lang.text("inactif", "off")
                }
            ));
            lines.push_str(&format!(
                "\n[,] {}\n[R] {}",
                lang.text("Apparence et lecture", "Appearance and reading"),
                super::reset::label(lang)
            ));
            let block = rounded_block(&palette).title(lang.text(" ╱ Paramètres ", " ╱ Settings "));
            let mut rows = block.inner(body);
            rows.height = rows.height.min(super::state::SETTINGS_KEYS.len() as u16);
            app.settings_area = rows;
            let items = lines
                .lines()
                .enumerate()
                .map(|(index, line)| {
                    if index == app.settings_cursor {
                        Line::styled(
                            format!("› {line}"),
                            accent.add_modifier(Modifier::BOLD | Modifier::REVERSED),
                        )
                    } else {
                        Line::raw(format!("  {line}"))
                    }
                })
                .collect::<Vec<_>>();
            frame.render_widget(Paragraph::new(items).block(block), body);
            (
                lang.text("[Échap] Retour\n[↑↓] Choisir", "[Esc] Back\n[↑↓] Choose"),
                lang.text("[Entrée] Modifier", "[Enter] Change"),
            )
        }
        View::Themes(picker) => {
            app.themes_area = picker.draw(frame, body, config.theme, lang, &palette);
            (
                lang.text("[Échap] Annuler\n[↑↓] Aperçu", "[Esc] Cancel\n[↑↓] Preview"),
                lang.text(
                    "[Entrée] Appliquer\n[←→] Filtrer",
                    "[Enter] Apply\n[←→] Filter",
                ),
            )
        }
        View::Favorites(selection) => {
            let block = section_block(
                lang.text(" Favoris enregistrés ", " Saved favorites "),
                &palette,
            );
            let area = block.inner(body);
            frame.render_widget(block, body);
            app.favorites_area = area;
            if let Some(last) = config.favorites.len().checked_sub(1) {
                if selection.selected().is_none_or(|index| index > last) {
                    selection.select(Some(last));
                }
                let entries = config.favorites.iter().map(|path| {
                    let width = usize::from(area.width.saturating_sub(3));
                    let label = safe_text(path).replace(['\n', '\t'], " ");
                    ListItem::new(if Line::from(label.as_str()).width() <= width {
                        label
                    } else {
                        format!("…{}", tail_input(&label, width.saturating_sub(1)))
                    })
                });
                frame.render_stateful_widget(
                    List::new(entries)
                        .highlight_symbol("› ")
                        .highlight_style(accent.add_modifier(Modifier::BOLD)),
                    area,
                    selection,
                );
            } else {
                selection.select(None);
                frame.render_widget(
                    Paragraph::new(lang.text(
                        "Aucun favori. Utilisez B dans la liste des fichiers.",
                        "No favorites. Press B in the file list to add one.",
                    ))
                    .wrap(Wrap { trim: true }),
                    area,
                );
            }
            (
                lang.text("[Échap] Retour", "[Esc] Back"),
                if config.favorites.is_empty() {
                    ""
                } else if config.modules.files {
                    lang.text(
                        "[Entrée] Ouvrir\n[B] Retirer le favori",
                        "[Enter] Open\n[B] Remove favorite",
                    )
                } else {
                    lang.text("[B] Retirer le favori", "[B] Remove favorite")
                },
            )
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
                Paragraph::new(kind.field(lang)).style(accent.add_modifier(Modifier::BOLD)),
                label,
            );
            let input_block = rounded_block(&palette);
            let inside = input_block.inner(input);
            let tail = tail_input(value, inside.width.saturating_sub(1) as usize);
            let caret = if matches!(kind, InputKind::Search)
                && (app.search_options.edit_root || app.search_options.edit_extension)
            {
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
                let [directory, extension, mode, flags, rest] = Layout::vertical([
                    Constraint::Length(1),
                    Constraint::Length(1),
                    Constraint::Length(1),
                    Constraint::Length(1),
                    Constraint::Min(1),
                ])
                .areas(help);
                help = rest;
                let [hidden, ignore_case] =
                    Layout::horizontal([Constraint::Fill(1); 2]).areas(flags);
                app.search_controls = [directory, hidden, ignore_case, mode, extension];
                let options = &app.search_options;
                let mode_label = if options.regex {
                    lang.text("Expression régulière", "Regular expression")
                } else {
                    lang.text("Texte simple", "Plain text")
                };
                lines[0] = Line::from(if options.regex {
                    lang.text(
                        r"Exemple : \.txt$ trouve les noms en .txt.",
                        r"Example: \.txt$ finds names ending in .txt.",
                    )
                } else {
                    lang.text(
                        "Saisissez un mot ou une phrase, par exemple rapport.",
                        "Enter a word or phrase, for example report.",
                    )
                });
                frame.render_widget(
                    Paragraph::new(format!(
                        "[Ctrl+E] {} · {mode_label}",
                        lang.text("Mode", "Mode")
                    ))
                    .style(accent),
                    mode,
                );
                let root = if options.root.is_empty() && !options.edit_root {
                    lang.text("dossier courant", "current directory")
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
                let ext = if options.extension.is_empty() && !options.edit_extension {
                    lang.text("toutes", "any")
                } else {
                    &options.extension
                };
                let focus = if options.edit_extension { "▏" } else { "" };
                frame.render_widget(
                    Paragraph::new(format!(
                        "[Ctrl+T] {} · {}{focus}",
                        lang.text("Extension", "Extension"),
                        tail_input(ext, extension.width.saturating_sub(24) as usize)
                    ))
                    .style(accent),
                    extension,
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
                    Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).areas(help);
                help = rest;
                let [first, third] = Layout::vertical([Constraint::Length(1); 2]).areas(buttons);
                let [numbers, color] = Layout::horizontal([Constraint::Fill(1); 2]).areas(first);
                let controls = [numbers, color, third];
                app.read_controls = controls;
                let options = [
                    (
                        app.reader.numbered,
                        lang.text("Ctrl+N Numéros", "Ctrl+N Numbers"),
                    ),
                    (
                        app.reader.color,
                        lang.text("Ctrl+K Couleur", "Ctrl+K Color"),
                    ),
                    (
                        app.reader.git,
                        lang.text("Ctrl+G Changements Git", "Ctrl+G Git changes"),
                    ),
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
                    format!("✗ {}", safe_text(error)),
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
            wrap,
            reader,
            last_top,
            matched_line,
            locate_match,
            narrow,
            numbered,
            search,
        } => {
            let block = if title == "Erreur du gestionnaire" {
                let red = if super::theme::no_color() || !theme.allows_color() {
                    palette.accent
                } else {
                    ratatui::style::Color::Red
                };
                rounded_block(&palette)
                    .title(format!(" {title} "))
                    .border_style(Style::default().fg(red))
            } else {
                let title =
                    tail_input(&safe_text(title), usize::from(body.width.saturating_sub(2)));
                section_block(format!(" {title} "), &palette)
            };
            let mut rendered = app.code.as_ref().map_or_else(
                || {
                    lines
                        .iter()
                        .map(|line| {
                            let style = match (title.as_str(), line.as_bytes().first()) {
                                ("Diff Git", Some(b'+'))
                                    if !super::theme::no_color() && theme.allows_color() =>
                                {
                                    Style::default().fg(ratatui::style::Color::Green)
                                }
                                ("Diff Git", Some(b'-'))
                                    if !super::theme::no_color() && theme.allows_color() =>
                                {
                                    Style::default().fg(ratatui::style::Color::Red)
                                }
                                ("Diff Git", Some(b'@')) => Style::default().fg(palette.secondary),
                                _ => Style::default(),
                            };
                            if *numbered {
                                super::widgets::reader_line(line, *matched_line, &palette)
                            } else {
                                Line::styled(line.as_str(), style)
                            }
                        })
                        .collect::<Vec<_>>()
                },
                Clone::clone,
            );
            let mut inner = block.inner(body);
            if *narrow && inner.width > 72 {
                inner.x += (inner.width - 72) / 2;
                inner.width = 72;
            }
            frame.render_widget(block, body);
            let columns = rendered.iter().map(Line::width).max().unwrap_or_default();
            if std::mem::take(locate_match)
                && let Some(number) = matched_line
                && let Some(index) = lines
                    .iter()
                    .position(|line| super::widgets::reader_number(line) == Some(*number))
            {
                let before = Paragraph::new(rendered[..index].to_vec()).wrap(Wrap { trim: false });
                *scroll = before
                    .line_count(inner.width)
                    .saturating_sub(3)
                    .min(u16::MAX as usize) as u16;
            }
            if let Some(hit) = search.hits.get(search.index) {
                let source = &lines[hit.row];
                if std::mem::take(&mut search.reveal) {
                    hit.reveal(source, &rendered, inner, *wrap, scroll, horizontal);
                }
                let line = &mut rendered[hit.row];
                let rendered_bytes = line
                    .spans
                    .iter()
                    .map(|span| span.content.len())
                    .sum::<usize>();
                let gutter_delta = rendered_bytes.saturating_sub(source.len());
                super::reader_search::highlight(
                    line,
                    (hit.bytes.start + gutter_delta)..(hit.bytes.end + gutter_delta),
                );
            }
            let mut reader_view = Paragraph::new(Text::from(rendered));
            if *wrap {
                reader_view = reader_view.wrap(Wrap { trim: false });
            }
            let rows = reader_view.line_count(inner.width);
            *last_top = rows
                .saturating_sub(usize::from(inner.height))
                .min(u16::MAX as usize) as u16;
            *scroll = (*scroll).min(*last_top);
            *horizontal = (*horizontal).min(
                columns
                    .saturating_sub(usize::from(inner.width))
                    .min(u16::MAX as usize) as u16,
            );
            let status = if let Some(draft) = &search.draft {
                let label = lang.text("Chercher dans le fichier", "Find in file");
                let width = usize::from(header.width).saturating_sub(Line::from(label).width() + 4);
                format!("{label} · {}▏", tail_input(draft, width))
            } else if !search.query.is_empty() {
                let label = if search.hits.is_empty() {
                    lang.text("Aucun résultat", "No matches").to_owned()
                } else {
                    format!(
                        "{}/{} {}",
                        search.index + 1,
                        search.hits.len(),
                        lang.text("occurrences", "matches")
                    )
                };
                let width = usize::from(header.width)
                    .saturating_sub(Line::from(label.as_str()).width() + 3);
                format!("{label} · {}", tail_input(&search.query, width))
            } else if let Some(line) = matched_line {
                format!("{} {line}", lang.text("Ligne trouvée", "Matched line"))
            } else if rows == 0 {
                lang.text("Aucun texte", "No text").to_owned()
            } else {
                format!(
                    "{} {}–{} / {rows}",
                    lang.text("Lignes", "Rows"),
                    usize::from(*scroll) + 1,
                    (usize::from(*scroll) + usize::from(inner.height)).min(rows),
                )
            };
            frame.render_widget(
                Paragraph::new(status).style(Style::default().fg(palette.secondary)),
                Rect::new(header.x, header.y + 1, header.width, 1),
            );
            frame.render_widget(reader_view.scroll((*scroll, *horizontal)), inner);
            if *reader && (app.prefs.guide || app.prefs.reading) && inner.height > 0 {
                let y = inner.y
                    + (inner.height / 3).min(rows.saturating_sub(1 + *scroll as usize) as u16);
                frame.buffer_mut().set_style(
                    Rect::new(inner.x, y, inner.width, 1),
                    Style::default().add_modifier(Modifier::UNDERLINED),
                );
            }
            (
                if search.draft.is_some() {
                    lang.text("[Échap] Annuler", "[Esc] Cancel")
                } else if *reader {
                    lang.text(
                        "[Échap] Retour\n[Y] Copie · [L] Largeur",
                        "[Esc] Back\n[Y] Copy · [L] Width",
                    )
                } else {
                    lang.text("[Échap] Retour\n[Y] Copier", "[Esc] Back\n[Y] Copy")
                },
                if search.draft.is_some() {
                    lang.text("[Entrée] Chercher", "[Enter] Find")
                } else if *reader && !search.hits.is_empty() {
                    lang.text(
                        "[W] Retour à la ligne\n[n/N] Suiv. / Préc.",
                        "[W] Toggle wrap\n[n/N] Next / Prev.",
                    )
                } else if *reader {
                    lang.text(
                        "[W] Retour à la ligne\n[/] Chercher",
                        "[W] Toggle wrap\n[/] Find",
                    )
                } else if *wrap {
                    lang.text(
                        "[W] Ligne entière\n[↑↓] Défiler",
                        "[W] Long lines\n[↑↓] Scroll",
                    )
                } else {
                    lang.text(
                        "[W] Retour à la ligne\n[↑↓←→] Défiler",
                        "[W] Wrap\n[↑↓←→] Scroll",
                    )
                },
            )
        }
        View::Loading { .. } => {
            frame.render_widget(
                Paragraph::new(lang.text("Lecture en cours…", "Reading…")).style(accent),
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
                                if option == PlanOption::Secondary && plan.mac_tasks().is_some() {
                                    "Mac App Store"
                                } else {
                                    option.label(lang)
                                }
                            ))
                            .style(accent),
                            rect,
                        );
                        app.plan_options[index] = rect;
                    }
                }
            }
            let text = safe_text(&confirmation(plan, lang));
            let steps = text
                .lines()
                .map(|line| {
                    if line.starts_with("➜")
                        || line.starts_with("Vérifier")
                        || line.starts_with("Review")
                    {
                        Line::styled(line, accent.add_modifier(Modifier::BOLD))
                    } else if line.starts_with("  ") {
                        Line::styled(line, Style::default().fg(palette.secondary))
                    } else {
                        Line::raw(line)
                    }
                })
                .collect::<Vec<_>>();
            let block = rounded_block(&palette).title(format!(
                " ╱ {} {} ",
                plan.total_actions(),
                if plan.total_actions() == 1 {
                    "étape"
                } else {
                    "étapes"
                }
            ));
            let inner = block.inner(preview);
            frame.render_widget(block, preview);
            let max = text.lines().count().saturating_sub(inner.height.into());
            *scroll = (*scroll).min(max.min(65535) as u16);
            frame.render_widget(Paragraph::new(steps).scroll((*scroll, *horizontal)), inner);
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
            super::monitor::draw(frame, controls, body, system, lang, &palette);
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

    app.shortcuts = format!("{back}\n{action}").replace('\n', "   ");
    let action = if app.focus {
        action.lines().next().unwrap_or_default()
    } else {
        action
    };
    let full_menu = matches!(app.view, View::Menu) && app.simplified_home();
    let back = if full_menu {
        back
    } else {
        back.lines().next().unwrap_or_default()
    };
    let (back_area, action_area) = render_footer(frame, footer, back, action, &palette);
    app.back_area = back_area;
    app.action_area = action_area;
    if full_menu && let Some(label) = back.lines().nth(1) {
        app.full_menu_area = Rect::new(
            back_area.x,
            back_area.y + 1,
            (Line::from(label).width() as u16).min(action_area.x - back_area.x),
            1,
        );
    }
    if let Some(label) = action.lines().nth(1).filter(|line| line.starts_with("[/]")) {
        app.reader_find_area = Rect::new(
            action_area.x,
            action_area.y + 1,
            (Line::from(label).width() as u16).min(footer.right() - action_area.x),
            1,
        );
    }

    let ascii = app.appearance().ascii;
    if let Some(dialog) = &mut app.reset {
        dialog.draw(frame, area, &palette, lang);
    } else {
        super::panels::draw(frame, area, app, &palette, config);
    }
    if ascii {
        let protect = matches!(
            app.view,
            View::Output { .. }
                | View::Input { .. }
                | View::Confirm { .. }
                | View::SearchResults(_)
                | View::Explorer(_)
        ) && app.panel.is_none();
        let width = frame.area().width as usize;
        for (i, c) in frame.buffer_mut().content.iter_mut().enumerate() {
            if protect && body.contains(((i % width) as u16, (i / width) as u16).into()) {
                continue;
            }
            let symbol = match c.symbol() {
                "─" | "━" | "┄" => "-",
                "╱" => "/",
                "│" => "|",
                "╭" | "╮" | "╯" | "╰" => "+",
                "✓" => "x",
                "➜" | "›" | "→" | "▸" => ">",
                "←" => "<",
                "↑" => "^",
                "↓" => "v",
                "★" | "●" | "◉" => "*",
                "·" | "…" => ".",
                "▏" => "|",
                "▁" | "▂" | "▃" | "▄" | "▅" | "▆" | "▇" | "█" => "#",
                _ => continue,
            };
            c.set_symbol(symbol);
        }
    }
}
