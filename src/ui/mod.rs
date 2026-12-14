mod card;
mod catalog;
pub(crate) mod edit;
mod explorer;
mod guide;
mod home;
pub(crate) mod linear;
mod monitor;
mod panels;
mod reader_search;
mod render;
mod reset;
pub(crate) mod space;
mod state;
pub(crate) mod theme;
mod tools;
pub(crate) mod updates;
mod widgets;

use crate::{config::Config, os::Host};
use anyhow::{Context, Result, ensure};
use crossterm::{
    cursor::Show,
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event,
    },
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use state::{App, Decision, View};
use std::{
    collections::VecDeque,
    io::{self, Write},
    time::Duration,
};

struct TerminalSession;

impl TerminalSession {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;
        let session = Self;
        execute!(
            io::stdout(),
            EnterAlternateScreen,
            EnableMouseCapture,
            EnableBracketedPaste
        )?;
        Ok(session)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            DisableBracketedPaste,
            DisableMouseCapture,
            LeaveAlternateScreen,
            Show
        );
        let _ = disable_raw_mode();
    }
}

pub fn run(host: &Host, config: &Config) -> Result<()> {
    run_app(host, config, App::new(false, Duration::from_secs(1)))
}

pub fn catalog(host: &Host, config: &Config) -> Result<()> {
    let mut app = App::new(false, Duration::from_secs(1));
    app.open(1, host, config);
    run_app(host, config, app)
}

pub fn monitor(config: &Config, interval: Duration) -> Result<()> {
    run_app(&Host::detect()?, config, App::new(true, interval))
}

pub fn assistant(host: &Host, config: &Config) -> Result<()> {
    let mut app = App::new(false, Duration::from_secs(1));
    app.open_assistant();
    run_app(host, config, app)
}

fn run_app(host: &Host, config: &Config, mut app: App) -> Result<()> {
    app.prefs = config.interface.clone();
    app.prefs.validate();
    if app.prefs.dashboard {
        app.history = crate::modules::history::lines(3, config.lang).unwrap_or_default();
    }
    let mut updated_config = None;
    loop {
        let config = updated_config.as_ref().unwrap_or(config);
        let decision = {
            let _session = TerminalSession::enter()?;
            let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
            let mut redraw = true;
            loop {
                app.poll(config.lang);
                redraw |= app.catalog.poll();
                if let View::System(system) = &mut app.view {
                    system.inspect.configure(&app.prefs, app.focus);
                    system.refresh();
                }
                if redraw {
                    terminal.draw(|frame| render::draw(frame, &mut app, host, config))?;
                }
                if !event::poll(Duration::from_millis(100))? {
                    redraw = matches!(app.view, View::System(_) | View::Loading { .. });
                    continue;
                }
                redraw = true;
                let decision = match event::read()? {
                    Event::Key(key) => app.key(key, host, config),
                    Event::Paste(text) => {
                        app.paste(&text);
                        Decision::Continue
                    }
                    Event::Mouse(mouse) => app.mouse(mouse, host, config),
                    _ => Decision::Continue,
                };
                if app.prefs_dirty {
                    app.prefs_dirty = false;
                    if crate::config::save_interface(&app.prefs).is_err() {
                        app.notice = Some("Préférences non enregistrées");
                    }
                }
                if !matches!(decision, Decision::Continue) {
                    break decision;
                }
            }
        };
        match decision {
            Decision::Quit => return Ok(()),
            Decision::Reset(scope) => {
                match crate::config::reset_defaults(scope).and_then(|()| crate::config::load(false))
                {
                    Ok(fresh) => {
                        app.prefs = fresh.interface.clone();
                        app.prefs.validate();
                        app.focus = false;
                        app.settings_cursor = 0;
                        app.selection.select(Some(0));
                        app.view = View::Menu;
                        app.notice = Some(
                            fresh
                                .lang
                                .text("✓ Réglages par défaut rétablis", "✓ Defaults restored"),
                        );
                        updated_config = Some(fresh);
                    }
                    Err(error) => app.output("Configuration", &format!("{error:#}")),
                }
            }
            Decision::Edit(path, line) => match edit::run(path.clone(), line, config) {
                Ok(true) if matches!(app.view, View::Output { .. }) => {
                    app.refresh_document(path, line, config.lang)
                }
                Ok(true) => app.notice = Some("✓ Enregistré"),
                Ok(false) => {}
                Err(e) => app.output("Édition", &e.to_string()),
            },
            Decision::Space(path) => {
                if let Err(error) = space::browse(path, config) {
                    app.output("Espace disque", &error.to_string())
                }
            }
            action @ (Decision::SetLang(_)
            | Decision::SetTheme(_)
            | Decision::SetVf(_)
            | Decision::SetModule(_, _)
            | Decision::SetGuided(_)
            | Decision::SetFavorite(_, _)) => {
                let result = match action {
                    Decision::SetLang(lang) => crate::config::set_lang(lang),
                    Decision::SetTheme(theme) => crate::config::set_theme(theme),
                    Decision::SetVf(mode) => crate::config::set_vf(mode),
                    Decision::SetModule(module, enabled) => {
                        crate::config::set_module(module, enabled)
                    }
                    Decision::SetGuided(enabled) => crate::config::set_guided(enabled),
                    Decision::SetFavorite(path, enabled) => {
                        crate::config::set_favorite(&path, enabled).map(|()| {
                            app.notice = Some(if enabled {
                                config.lang.text("✓ Favori ajouté", "✓ Favorite added")
                            } else {
                                config.lang.text("✓ Favori retiré", "✓ Favorite removed")
                            });
                        })
                    }
                    _ => unreachable!(),
                };
                match result.and_then(|()| crate::config::load(false)) {
                    Ok(config) => updated_config = Some(config),
                    Err(error) => app.output("Configuration", &format!("{error:#}")),
                }
            }
            Decision::Copy(text) => {
                if text.len() <= 64 * 1024 {
                    use base64::{Engine as _, engine::general_purpose::STANDARD};
                    let mut out = io::stdout().lock();
                    write!(out, "\x1b]52;c;{}\x07", STANDARD.encode(text))?;
                    out.flush()?;
                } else {
                    app.output(
                        config.lang.text("Copie", "Copy"),
                        config.lang.text(
                            "La sélection dépasse la limite de 64 Kio du presse-papiers terminal.",
                            "The selection exceeds the terminal clipboard limit of 64 KiB.",
                        ),
                    );
                }
            }
            Decision::Execute(plan) => {
                app.from_catalog = false;
                use crate::modules::pkg::{
                    PlanOption,
                    report::{Report, advice},
                };
                let history = crate::modules::history::Session::begin(plan.operation());
                let start = std::time::Instant::now();
                let mut session = Report {
                    total: plan.step_count(),
                    manager: if plan.compact_upgrade() {
                        "WinGet"
                    } else {
                        "Paquets"
                    }
                    .into(),
                    calm: app.prefs.calm || app.prefs.reading,
                    ..Default::default()
                };
                let refresh = plan.check_sayf(false);
                session.sayf = match &refresh {
                    Ok(false) => None,
                    Ok(true) => Some("Sayf · version stable vérifiée"),
                    Err(e) => {
                        eprintln!("  ! {e:#} · réessayez avec sf self-update");
                        session.warning = true;
                        session.record(&format!("{e:#}"));
                        Some("Sayf · vérification à relancer")
                    }
                };
                if let Some(message) = session.sayf {
                    session.record(message);
                }
                let mut completed = 0;
                let result = if let Err(e) = plan.manager_ready() {
                    Err(e)
                } else if plan.compact_linux() {
                    plan.linux_report(config.theme, &mut completed, &mut session)
                } else if !plan.enabled(PlanOption::Verbose) && plan.mac_tasks().is_some() {
                    updates::run_report(&plan, config, true, &mut session)
                } else {
                    let mut diagnostics = VecDeque::new();
                    plan.run_in_cockpit(
                        &mut diagnostics,
                        &mut completed,
                        config.theme,
                        &mut session,
                    )
                };
                session.done =
                    session.done.max(completed) + usize::from(matches!(refresh, Ok(true)));
                session.total += usize::from(plan.refresh_sayf);
                let result = result.and(refresh.map(|_| ()));
                if let Some(record) = history {
                    record.finish(result.is_ok());
                    if app.prefs.dashboard {
                        app.history =
                            crate::modules::history::lines(3, config.lang).unwrap_or_default();
                    }
                }
                session.seconds = start.elapsed().as_secs();
                match result {
                    Ok(()) => {
                        let clean = !session.warning
                            && !session.reboot
                            && session.withheld == 0
                            && session.removed == 0
                            && session.done == session.total
                            && (session.planned.is_none() || session.planned == session.confirmed);
                        let stars = if app.prefs.celebrate
                            && !app.prefs.calm
                            && !app.prefs.reading
                            && clean
                        {
                            "  · ✧ ˚ ✦"
                        } else {
                            ""
                        };
                        println!(
                            "  ✓ Opération terminée · {}/{} · {} s{stars}",
                            session.done, session.total, session.seconds
                        );
                    }
                    Err(e) => {
                        let message = format!("{e:#}");
                        let cause = session
                            .lines
                            .iter()
                            .rev()
                            .take(6)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(" ");
                        session.record(&message);
                        eprintln!(
                            "  ✗ {message}\n  {} étapes réussies sur {}.\n  → {}",
                            session.done,
                            session.total,
                            advice(&format!("{message} {cause}"))
                        );
                    }
                }
                if session.reboot {
                    app.prefs.reboot = Some(sysinfo::System::boot_time());
                    app.prefs.manager = session.manager.clone();
                    if let Err(e) = crate::config::save_interface(&app.prefs) {
                        eprintln!("Rappel non enregistré · {e}");
                    }
                }
                app.report = session;
                println!("  Au retour   L  Journal   R  Reçu");
                print!(
                    "\n  {}  {} ",
                    crate::terminal::paint(
                        config.lang.text("[Entrée]", "[Enter]"),
                        crate::terminal::Ink::Accent,
                        crate::terminal::color_enabled(true).then_some(config.theme)
                    ),
                    config.lang.text("Retour au Cockpit", "Back to Cockpit")
                );
                io::stdout().flush()?;
                let mut line = String::new();
                ensure!(
                    io::stdin()
                        .read_line(&mut line)
                        .context("Retour au Cockpit")?
                        > 0,
                    "Entrée standard fermée"
                );
            }
            Decision::Continue => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::{pkg, sys};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEventKind};
    use ratatui::backend::TestBackend;
    use state::{InputKind, LiveSystem};
    use std::{
        path::Path,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
    };

    #[test]
    fn cockpit_renders_in_both_themes_and_small_terminals() -> Result<()> {
        for theme in [
            crate::config::Theme::Obsidian,
            crate::config::Theme::Parchment,
            crate::config::Theme::Contrast,
            crate::config::Theme::Mono,
        ] {
            let config = Config {
                theme,
                ..Config::default()
            };
            let host = Host::detect()?;
            for (width, height) in [(100, 26), (60, 18), (20, 6)] {
                let mut app = App::new(false, Duration::from_secs(1));
                let mut terminal = Terminal::new(TestBackend::new(width, height))?;
                terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
                let buffer = terminal.backend().buffer();
                let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
                assert!(text.contains("Sayf"));
                if width >= 60 {
                    assert!(text.contains("Moniteur système"));
                }
            }
        }
        Ok(())
    }

    #[test]
    fn input_validation_and_escape_preserve_navigation() -> Result<()> {
        let host = Host::detect()?;
        let config = Config::default();
        let mut app = App::new(false, Duration::from_secs(1));
        app.open(4, &host, &config);
        app.key(
            KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            &host,
            &config,
        );
        assert!(matches!(app.view, View::Input { error: Some(_), .. }));
        app.key(
            KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE),
            &host,
            &config,
        );
        assert!(matches!(&app.view, View::Input { value, .. } if value == "q"));
        app.key(
            KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE),
            &host,
            &config,
        );
        assert!(matches!(app.view, View::Menu));
        Ok(())
    }

    #[test]
    fn grouped_menu_clicks_and_settings_keyboard_follow_visible_rows() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &["brew"]);
        let config = Config::default();
        let mut app = App::new(false, Duration::from_secs(1));
        let mut terminal = Terminal::new(TestBackend::new(52, 18))?;
        terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
        let settings = app.menu_rows[7];
        let group = app.menu_rows[6].y - 1;
        let click = |row| crossterm::event::MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: settings.x + 2,
            row,
            modifiers: KeyModifiers::NONE,
        };
        app.mouse(click(group), &host, &config);
        assert!(matches!(app.view, View::Menu));
        app.mouse(click(settings.y), &host, &config);
        assert!(matches!(app.view, View::Settings));
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.key(key(KeyCode::Tab), &host, &config);
        app.key(key(KeyCode::Enter), &host, &config);
        assert!(matches!(app.view, View::Themes(_)));
        app.key(key(KeyCode::Right), &host, &config);
        app.key(key(KeyCode::Right), &host, &config);
        app.key(key(KeyCode::Home), &host, &config);
        assert!(matches!(
            app.key(key(KeyCode::Enter), &host, &config),
            Decision::SetTheme(crate::config::Theme::Glacier)
        ));
        Ok(())
    }

    #[test]
    fn simplified_home_keeps_settings_and_a_clickable_way_back() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &["brew"]);
        let mut config = Config::default();
        config.modules.pkg = false;
        config.modules.sys = false;
        let click = |area: ratatui::layout::Rect| crossterm::event::MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: area.x + 2,
            row: area.y,
            modifiers: KeyModifiers::NONE,
        };
        for (width, height) in [(52, 18), (120, 30)] {
            for (simple, reading) in [(true, false), (false, true), (true, true)] {
                let mut app = App::new(false, Duration::from_secs(1));
                app.prefs.simple = simple;
                app.prefs.reading = reading;
                app.prefs.pinned = Some(6);
                app.prefs.guide = true;
                let mut terminal = Terminal::new(TestBackend::new(width, height))?;
                terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
                let text: String = terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol())
                    .collect();
                assert!(text.contains("8  Paramètres") && text.contains("[0] Menu complet"));
                app.mouse(click(app.menu_rows[7]), &host, &config);
                assert!(matches!(app.view, View::Settings));
                assert!(!app.back());
                terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
                app.mouse(click(app.full_menu_area), &host, &config);
                assert!(app.prefs_dirty && !app.simplified_home());
                assert!(app.prefs.guide && app.prefs.pinned == Some(6));
                terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
                assert!(app.menu_rows.iter().all(|row| row.width > 0));
                assert_eq!(app.full_menu_area.width, 0);
            }
        }
        Ok(())
    }

    #[test]
    fn guide_returns_to_the_current_field_without_editing_it() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &["brew"]);
        let config = Config::default();
        let mut app = App::new(false, Duration::from_secs(1));
        app.open(5, &host, &config);
        app.paste("rapport");
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.key(key(KeyCode::F(1)), &host, &config);
        app.paste("à ignorer");
        app.key(key(KeyCode::Enter), &host, &config);
        assert_eq!(app.guide_page, Some(1));
        app.key(key(KeyCode::Esc), &host, &config);
        assert_eq!(app.guide_page, None);
        assert!(matches!(&app.view, View::Input { value, .. } if value == "rapport"));
        Ok(())
    }

    #[test]
    fn wrapped_content_reaches_its_end_and_copies_the_original_lines() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &["brew"]);
        let config = Config::default();
        let mut app = App::new(false, Duration::from_secs(1));
        let mut terminal = Terminal::new(TestBackend::new(52, 18))?;
        let content = format!("{}dernier mot", "Un texte à lire. ".repeat(120));
        app.output("Lecture", &content);
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.key(key(KeyCode::Char('w')), &host, &config);
        terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
        app.key(key(KeyCode::End), &host, &config);
        terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(text.contains("dernier mot"));
        assert!(matches!(app.view, View::Output { wrap: true, scroll, .. } if scroll > 0));
        assert!(
            matches!(app.key(key(KeyCode::Char('y')), &host, &config), Decision::Copy(copied) if copied == content)
        );
        Ok(())
    }

    #[test]
    fn find_in_reader_reveals_matches_and_keeps_copied_text_intact() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &["brew"]);
        let config = Config::default();
        let mut app = App::new(false, Duration::from_secs(1));
        let mut terminal = Terminal::new(TestBackend::new(52, 18))?;
        let content = format!(
            "    1 │ AIGUILLE\n    2 │ {}aiguille{}",
            "x".repeat(300),
            "z".repeat(900)
        );
        app.output("Lecture", &content);
        if let View::Output {
            reader,
            wrap,
            numbered,
            ..
        } = &mut app.view
        {
            (*reader, *wrap, *numbered) = (true, true, true);
        }
        terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
        let area = app.reader_find_area;
        app.mouse(
            crossterm::event::MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: area.x,
                row: area.y,
                modifiers: KeyModifiers::NONE,
            },
            &host,
            &config,
        );
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.paste("aiguille");
        app.key(key(KeyCode::Enter), &host, &config);
        for action in ['n', 'w'] {
            app.key(key(KeyCode::Char(action)), &host, &config);
            terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
            let cells = &terminal.backend().buffer().content;
            assert!(cells.iter().any(|cell| cell.symbol() == "a"
                && cell.modifier.contains(ratatui::style::Modifier::UNDERLINED)));
            assert!(matches!(&app.view, View::Output { search, .. }
                if search.hits.len() == 2 && search.index == 1));
        }
        app.key(key(KeyCode::Char('/')), &host, &config);
        app.key(key(KeyCode::Esc), &host, &config);
        assert!(
            matches!(app.key(key(KeyCode::Char('y')), &host, &config), Decision::Copy(copied) if copied == content)
        );
        Ok(())
    }

    #[test]
    fn screen_states_and_long_content_render_without_panics() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &["brew"]);
        for (theme_name, theme) in [
            ("obsidian", crate::config::Theme::Obsidian),
            ("papier", crate::config::Theme::Parchment),
        ] {
            let config = Config {
                theme,
                ..Config::default()
            };
            for (width, height) in [(100, 26), (60, 20), (52, 18), (30, 16)] {
                for state in [
                    "menu",
                    "input",
                    "output",
                    "confirm",
                    "system",
                    "system-scrolled",
                    "loading",
                ] {
                    let mut app = App::new(false, Duration::from_secs(1));
                    match state {
                        "input" => {
                            app.view = View::Input {
                                kind: InputKind::Read,
                                value: "dossier avec espaces/日本語/exemple.rs".into(),
                                error: Some(
                                    "Impossible d’ouvrir ce fichier. Vérifiez le chemin.".into(),
                                ),
                            }
                        }
                        "output" => app.output(
                            "Fichiers",
                            "▸            —   M  src\n·      1.3 Kio  ??  fichier avec espaces.rs\n·        420 o      Cargo.toml",
                        ),
                        "confirm" => {
                            app.view = View::Confirm {
                                plan: pkg::change_plan(
                                    &host,
                                    pkg::Change::Install,
                                    &["ripgrep".into(), "fd".into()],
                                )?,
                                scroll: 0,
                                horizontal: 0,
                            }
                        }
                        "system" | "system-scrolled" => {
                            let mut system = LiveSystem::new(Duration::from_secs(1));
                            system.snapshot = Some(sys::Snapshot {
                                cpu: 23.4,
                                cores: 8,
                                memory_used: 6 * 1024u64.pow(3),
                                memory_total: 16 * 1024u64.pow(3),
                                swap_used: 0,
                                swap_total: 1024u64.pow(3),
                                uptime: 93784,
                                disks: vec![sys::Disk {
                                    mount:
                                        "/run/media/alex/Photos et sauvegardes/Archives familiales"
                                            .into(),
                                    used: 120 * 1024u64.pow(3),
                                    total: 500 * 1024u64.pow(3),
                                }],
                                networks: vec![sys::Network {
                                    name: "interface-de-sauvegarde-distante-a-nom-long".into(),
                                    received: 32768,
                                    transmitted: 4096,
                                }],
                            });
                            system.cpu_history.extend([18,30,61,72,48,29,55,34,40,52,61,40,19,23]);
                            system.memory_history.extend([22,23,26,28,30,36,39,41,40,38,38,37,37,37]);
                            if state == "system-scrolled" {
                                system.horizontal = 40;
                            }
                            app.view = View::System(Box::new(system));
                        }
                        "loading" => {
                            let (_sender, receiver) = mpsc::channel();
                            app.view = View::Loading {
                                kind: InputKind::Search,
                                value: "needle".into(),
                                receiver,
                                cancel: Arc::new(AtomicBool::new(false)),
                            };
                        }
                        _ => {}
                    }
                    let mut terminal = Terminal::new(TestBackend::new(width, height))?;
                    terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
                    let expected = match (theme_name, width, state) {
                        ("obsidian", 52, "menu") => {
                            Some(include_str!("../../tests/snapshots/obsidian-52-menu.txt"))
                        }
                        ("obsidian", 100, "menu") => {
                            Some(include_str!("../../tests/snapshots/obsidian-100-menu.txt"))
                        }
                        ("papier", 52, "menu") => {
                            Some(include_str!("../../tests/snapshots/papier-52-menu.txt"))
                        }
                        ("papier", 100, "menu") => {
                            Some(include_str!("../../tests/snapshots/papier-100-menu.txt"))
                        }
                        ("obsidian", 52, "confirm") => Some(include_str!(
                            "../../tests/snapshots/obsidian-52-confirm.txt"
                        )),
                        ("obsidian", 100, "system") => Some(include_str!(
                            "../../tests/snapshots/obsidian-100-system.txt"
                        )),
                        ("papier", 52, "confirm") => {
                            Some(include_str!("../../tests/snapshots/papier-52-confirm.txt"))
                        }
                        ("papier", 100, "system") => {
                            Some(include_str!("../../tests/snapshots/papier-100-system.txt"))
                        }
                        _ => None,
                    };
                    if let Some(expected) = expected {
                        let buffer = terminal.backend().buffer();
                        let mut actual = String::new();
                        for y in 0..height {
                            let row: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
                            actual.push_str(row.trim_end());
                            actual.push('\n');
                        }
                        assert_eq!(
                            actual,
                            expected.replace("\r\n", "\n"),
                            "{theme_name}, {width} columns"
                        );
                    }
                    if let Some(directory) = std::env::var_os("SAYF_CAPTURE_DIR") {
                        std::fs::create_dir_all(&directory)?;
                        let path = Path::new(&directory)
                            .join(format!("{theme_name}-{width}-{state}.cells"));
                        let mut out = std::fs::File::create(path)?;
                        writeln!(out, "{width}\t{height}\t{theme_name}")?;
                        let buffer = terminal.backend().buffer();
                        for y in 0..height {
                            for x in 0..width {
                                let cell = &buffer[(x, y)];
                                let hex: String = cell
                                    .symbol()
                                    .as_bytes()
                                    .iter()
                                    .map(|b| format!("{b:02x}"))
                                    .collect();
                                writeln!(out, "{x}\t{y}\t{:?}\t{:?}\t{hex}", cell.fg, cell.bg)?;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn confirmation_requires_explicit_action_and_is_disabled_when_too_small() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &["brew"]);
        let config = Config::default();
        let mut app = App::new(false, Duration::from_secs(1));
        app.open(0, &host, &config);
        assert!(matches!(
            app.key(
                KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
                &host,
                &config
            ),
            Decision::Continue
        ));
        assert!(matches!(app.view, View::Confirm { .. }));
        let mut terminal = Terminal::new(TestBackend::new(20, 6))?;
        terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
        assert!(matches!(
            app.key(
                KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE),
                &host,
                &config
            ),
            Decision::Continue
        ));
        let mut terminal = Terminal::new(TestBackend::new(80, 24))?;
        terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
        assert!(matches!(
            app.key(
                KeyEvent::new(KeyCode::Char('o'), KeyModifiers::NONE),
                &host,
                &config
            ),
            Decision::Execute(_)
        ));
        Ok(())
    }

    #[test]
    fn cancelling_loading_signals_the_worker() {
        let mut app = App::new(false, Duration::from_secs(1));
        let (_sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        app.view = View::Loading {
            kind: InputKind::Search,
            value: "needle".into(),
            receiver,
            cancel: Arc::clone(&cancel),
        };
        assert!(!app.back());
        assert!(cancel.load(Ordering::Relaxed));
        assert!(matches!(app.view, View::Menu));
    }

    #[test]
    fn long_system_measurements_are_reachable_at_minimum_size() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &[]);
        let config = Config::default();
        let mut app = App::new(true, Duration::from_secs(1));
        if let View::System(system) = &mut app.view {
            system.snapshot = Some(sys::Snapshot {
                cpu: 23.4,
                cores: 8,
                memory_used: 0,
                memory_total: 0,
                swap_used: 0,
                swap_total: 0,
                uptime: 0,
                disks: vec![sys::Disk {
                    mount: "/run/media/alex/Photos et sauvegardes/Archives familiales".into(),
                    used: 120 * 1024u64.pow(3),
                    total: 500 * 1024u64.pow(3),
                }],
                networks: vec![sys::Network {
                    name: "interface-de-sauvegarde-distante-a-nom-long".into(),
                    received: 32768,
                    transmitted: 4096,
                }],
            });
        }
        let mut terminal = Terminal::new(TestBackend::new(52, 18))?;
        let mut observed = String::new();
        for _ in 0..30 {
            terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
            observed.extend(
                terminal
                    .backend()
                    .buffer()
                    .content
                    .iter()
                    .map(|cell| cell.symbol()),
            );
            app.key(
                KeyEvent::new(KeyCode::Right, KeyModifiers::NONE),
                &host,
                &config,
            );
        }
        assert!(observed.contains("500.0 Gio"));
        assert!(observed.contains("32.0 Kio/s"));
        assert!(observed.contains("4.0 Kio/s"));
        assert!(observed.contains("[←→] Défiler"));
        Ok(())
    }

    #[test]
    fn clicking_system_footer_hints_does_not_navigate_or_pause() -> Result<()> {
        let host = Host::fixture(crate::os::Platform::MacOS, &[]);
        let config = Config::default();
        for standalone in [false, true] {
            let mut app = App::new(true, Duration::from_secs(1));
            app.standalone = standalone;
            let mut terminal = Terminal::new(TestBackend::new(52, 18))?;
            terminal.draw(|frame| render::draw(frame, &mut app, &host, &config))?;
            for column in [app.back_area.x, app.action_area.x] {
                let event = event::MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column,
                    row: app.back_area.y + 1,
                    modifiers: KeyModifiers::NONE,
                };
                assert!(matches!(
                    app.mouse(event, &host, &config),
                    Decision::Continue
                ));
                assert!(matches!(&app.view, View::System(system) if !system.paused));
            }
            let event = event::MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: app.action_area.x,
                row: app.action_area.y,
                modifiers: KeyModifiers::NONE,
            };
            app.mouse(event, &host, &config);
            assert!(matches!(&app.view, View::System(system) if system.paused));
        }
        Ok(())
    }
}
