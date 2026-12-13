use super::{
    TerminalSession,
    theme::Palette,
    widgets::{rounded_block, shorten},
};
use crate::{
    config::Config,
    modules::{
        sys::{percent, size},
        usage::Usage,
    },
};
use anyhow::{Result, ensure};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{List, ListItem, ListState},
};
use std::{
    io::{self, IsTerminal},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

struct Cancel(Arc<AtomicBool>);
impl Drop for Cancel {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
pub(crate) fn browse(mut root: PathBuf, config: &Config) -> Result<()> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Terminal requis"
    );
    let _guard = TerminalSession::enter()?;
    let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let palette = Palette::from_theme(config.theme);
    let accent = Style::default().fg(palette.accent);
    let mut stack = vec![];
    let mut selected = 0;
    let mut allocated = false;
    'browse: loop {
        let path = root.clone();
        let cancel = Cancel(Arc::new(AtomicBool::new(false)));
        let token = cancel.0.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("sayf-disk".into())
            .spawn(move || {
                let _ = tx.send(if allocated {
                    Usage::measure(&path, &token, true)
                } else {
                    Usage::scan(&path, &token)
                });
            })?;
        let mut state = ListState::default().with_selected(Some(selected));
        let mut ready = None;
        loop {
            if ready.is_none() {
                match rx.try_recv() {
                    Ok(result) => ready = Some(result?),
                    Err(mpsc::TryRecvError::Disconnected) => anyhow::bail!("Analyse interrompue"),
                    _ => {}
                }
            }
            term.draw(|frame| {
                let r = frame.area();
                let title = shorten(
                    &root.display().to_string().escape_debug().to_string(),
                    r.width.saturating_sub(14).into(),
                );
                let border = rounded_block(&palette)
                    .title(format!(" ╱ Espace · {title} {} ",if allocated{"· Blocs alloués"}else{""}))
                    .title_bottom(if cfg!(unix){" Entrée  Ouvrir   ←  Parent   A  Blocs   S  Tri   R  Actualiser   Échap  Retour "}else{" Entrée  Ouvrir   ←  Parent   S  Tri   R  Actualiser   Échap  Retour "});
                let Some(usage) = &ready else {
                    frame.render_widget(
                        ratatui::widgets::Paragraph::new("Analyse en cours…").block(border),
                        r,
                    );
                    return;
                };
                let inner = border.inner(r);
                frame.render_widget(border, r);
                let [header, body] = ratatui::layout::Layout::vertical([
                    ratatui::layout::Constraint::Length(2),
                    ratatui::layout::Constraint::Min(0),
                ])
                .areas(inner);
                frame.render_widget(
                    Line::styled(
                        format!(
                            " {} · {} · {} entrées · {} erreurs",
                            if allocated{"Blocs alloués"}else{"Taille logique"},
                            size(usage.total),
                            usage.entries.len(),
                            usage.skipped
                        ),
                        accent,
                    ),
                    header,
                );
                let rows = usage.entries.iter().map(|(path, n)| {
                    let fraction = percent(*n, usage.total) as usize;
                    let prefix = if path.is_dir() { "›" } else { " " };
                    let name = shorten(
                        &path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .escape_debug()
                            .to_string(),
                        body.width.saturating_sub(36).into(),
                    );
                    ListItem::new(Line::from(vec![
                        Span::raw(format!("{:>10} {fraction:>3}% ", size(*n))),
                        Span::styled(
                            format!("{:<12}", "━".repeat((fraction * 12).div_ceil(100))),
                            accent,
                        ),
                        Span::raw(format!(" {prefix} {name}")),
                    ]))
                });
                frame.render_stateful_widget(
                    List::new(rows)
                        .highlight_symbol("╱ ")
                        .highlight_style(accent.add_modifier(Modifier::REVERSED)),
                    body,
                    &mut state,
                );
            })?;
            if !event::poll(if ready.is_none() {
                Duration::from_millis(150)
            } else {
                Duration::from_secs(60)
            })? {
                continue;
            }
            if let Event::Key(k) = event::read()?
                && k.kind != KeyEventKind::Release
            {
                let i = state.selected().unwrap_or_default();
                match k.code {
                    KeyCode::Esc | KeyCode::Char('q') => return Ok(()),
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                        return Ok(());
                    }
                    KeyCode::Left | KeyCode::Backspace => {
                        if let Some((parent, idx)) = stack.pop() {
                            root = parent;
                            selected = idx;
                            continue 'browse;
                        }
                    }
                    KeyCode::Char('a') if cfg!(unix) => {
                        allocated = !allocated;
                        selected = 0;
                        continue 'browse;
                    }
                    KeyCode::Char('r') => {
                        selected = i;
                        continue 'browse;
                    }
                    KeyCode::Char('s') => {
                        if let Some(view) = ready.as_mut() {
                            if view.entries.is_sorted_by_key(|(p, _)| p.clone()) {
                                view.entries.sort_by_key(|(_, n)| std::cmp::Reverse(*n))
                            } else {
                                view.entries.sort_by_key(|(p, _)| p.clone())
                            }
                            state.select(Some(0));
                        }
                    }
                    KeyCode::Home => state.select_first(),
                    KeyCode::End => state.select_last(),
                    KeyCode::Up => state.select_previous(),
                    KeyCode::Down => state.select_next(),
                    KeyCode::Enter | KeyCode::Right => {
                        if let Some((path, _)) = ready.as_ref().and_then(|u| u.entries.get(i))
                            && path.is_dir()
                        {
                            stack.push((root, i));
                            root = path.clone();
                            selected = 0;
                            continue 'browse;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}
