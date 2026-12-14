//! Pick a scope first, then confirm. Opening the dialog never writes preferences.
use super::{
    state::{App, Decision},
    theme::Palette,
    widgets::{render_footer, rounded_block},
};
use crate::config::{Lang, ResetScope};
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::Line,
    widgets::{Clear, Padding, Paragraph, Wrap},
};

pub(super) fn label(lang: Lang) -> &'static str {
    lang.text(
        "Rétablir les réglages par défaut",
        "Restore default settings",
    )
}

#[derive(Default)]
pub(super) struct Dialog {
    selected: Option<ResetScope>,
    controls: Vec<(Rect, KeyCode)>,
}

impl App {
    pub(super) fn reset_key(&mut self, key: KeyEvent) -> Decision {
        let Some(dialog) = &mut self.reset else {
            return Decision::Continue;
        };
        if key.code == KeyCode::Esc {
            self.reset = None;
        } else if self.usable && key.kind == KeyEventKind::Press {
            match key.code {
                KeyCode::Char('1') | KeyCode::Up => dialog.selected = Some(ResetScope::Display),
                KeyCode::Char('2') | KeyCode::Down => dialog.selected = Some(ResetScope::Cockpit),
                KeyCode::Tab | KeyCode::BackTab => {
                    dialog.selected = Some(if dialog.selected == Some(ResetScope::Display) {
                        ResetScope::Cockpit
                    } else {
                        ResetScope::Display
                    });
                }
                KeyCode::Enter if let Some(scope) = dialog.selected => {
                    self.reset = None;
                    self.panel = None;
                    return Decision::Reset(scope);
                }
                _ => {}
            }
        }
        Decision::Continue
    }
}

impl Dialog {
    pub(super) fn click(&self, position: ratatui::layout::Position) -> Option<KeyCode> {
        self.controls
            .iter()
            .find(|(area, _)| area.contains(position))
            .map(|(_, key)| *key)
    }

    pub(super) fn draw(&mut self, frame: &mut Frame, area: Rect, palette: &Palette, lang: Lang) {
        self.controls.clear();
        let width = area.width.min(72);
        let height = 16;
        let bounds = Rect::new(
            area.x + (area.width - width) / 2,
            area.y + (area.height - height) / 2,
            width,
            height,
        );
        let card = rounded_block(palette)
            .padding(Padding::horizontal(1))
            .style(Style::default().fg(palette.text).bg(palette.background))
            .title(format!(" ╱ {} ", label(lang)));
        let inner = card.inner(bounds);
        frame.render_widget(Clear, bounds);
        frame.render_widget(card, bounds);
        let [intro, display, all, kept, _, actions] = Layout::vertical([
            Constraint::Length(2),
            Constraint::Length(4),
            Constraint::Length(4),
            Constraint::Length(2),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(inner);
        let wrap = |text| Paragraph::new(text).wrap(Wrap { trim: true });
        frame.render_widget(
            wrap(lang.text(
                "Choisis 1 ou 2, puis confirme avec Entrée.",
                "Choose 1 or 2, then press Enter to confirm.",
            )),
            intro,
        );
        for (area, key, scope) in [
            (display, '1', ResetScope::Display),
            (all, '2', ResetScope::Cockpit),
        ] {
            let name = scope.label(lang);
            let detail = scope.description(lang);
            let active = self.selected == Some(scope);
            let mut style = Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD);
            if active {
                style = style.add_modifier(Modifier::REVERSED);
            }
            let [heading, text] =
                Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(area);
            let mark = if active { "›" } else { " " };
            frame.render_widget(
                Line::styled(format!("{mark} [{key}] {name} "), style),
                heading,
            );
            frame.render_widget(wrap(detail), text);
            self.controls.push((area, KeyCode::Char(key)));
        }
        frame.render_widget(
            wrap(lang.text(
                "Favoris, listes et alias conservés.",
                "Favorites, lists and aliases are kept.",
            ))
            .style(Style::default().fg(palette.secondary)),
            kept,
        );
        let confirm = if self.selected.is_some() {
            lang.text("[Entrée] Confirmer", "[Enter] Confirm")
        } else {
            ""
        };
        let (cancel, apply) = render_footer(
            frame,
            actions,
            lang.text("[Échap] Annuler", "[Esc] Cancel"),
            confirm,
            palette,
        );
        self.controls.push((cancel, KeyCode::Esc));
        if self.selected.is_some() {
            self.controls.push((apply, KeyCode::Enter));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::Config,
        os::{Host, Platform},
        ui::{render, state::View},
    };
    use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
    use ratatui::{Terminal, backend::TestBackend};
    use std::time::Duration;

    #[test]
    fn visible_labels_work_by_mouse_and_reset_needs_a_choice_and_confirmation() -> anyhow::Result<()>
    {
        let host = Host::fixture(Platform::MacOS, &["brew"]);
        let config = Config::default();
        for (width, height) in [(52, 18), (120, 30)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height))?;
            let mut app = App::new(false, Duration::from_secs(1));
            app.prefs.reading = true;
            app.prefs.simple = true;
            app.prefs.dashboard = true;
            app.notice = Some("Message temporaire");
            let mut click = |app: &mut App, label: &str| -> anyhow::Result<Decision> {
                terminal.draw(|frame| render::draw(frame, app, &host, &config))?;
                let buffer = terminal.backend().buffer();
                for y in 0..height {
                    let row: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
                    if let Some((before, _)) = row.split_once(label) {
                        let event = MouseEvent {
                            kind: MouseEventKind::Down(MouseButton::Left),
                            column: Line::from(before).width() as u16,
                            row: y,
                            modifiers: KeyModifiers::NONE,
                        };
                        return Ok(app.mouse(event, &host, &config));
                    }
                }
                anyhow::bail!("Missing label {label} at {width} columns")
            };
            let press = |app: &mut App, code| {
                app.key(KeyEvent::new(code, KeyModifiers::NONE), &host, &config)
            };
            click(&mut app, "Apparence")?;
            click(&mut app, "Accueil simplifié")?;
            assert!(!app.appearance().simple && app.prefs.simple);
            click(&mut app, "[R] Rétablir")?;
            assert!(app.reset.is_some());
            assert!(matches!(
                press(&mut app, KeyCode::Enter),
                Decision::Continue
            ));
            click(&mut app, "[2] Tous les réglages")?;
            click(&mut app, "[Échap] Annuler")?;
            assert!(app.reset.is_none() && !app.appearance().simple);
            click(&mut app, "[Échap] Annuler")?;
            assert!(app.panel.is_none() && app.prefs.simple && !app.prefs_dirty);
            click(&mut app, "8  Paramètres")?;
            assert!(matches!(app.view, View::Settings));
            click(&mut app, "[R] Rétablir")?;
            click(&mut app, "[1] Affichage seul")?;
            assert!(matches!(
                click(&mut app, "[Entrée] Confirmer")?,
                Decision::Reset(ResetScope::Display)
            ));
        }
        Ok(())
    }

    #[test]
    fn tiny_terminal_cannot_confirm_a_hidden_reset() -> anyhow::Result<()> {
        let host = Host::fixture(Platform::MacOS, &["brew"]);
        let config = Config::default();
        let mut app = App::new(false, Duration::from_secs(1));
        let press =
            |app: &mut App, code| app.key(KeyEvent::new(code, KeyModifiers::NONE), &host, &config);
        for c in ['8', 'r', '2'] {
            press(&mut app, KeyCode::Char(c));
        }
        assert!(app.reset.is_some());
        Terminal::new(TestBackend::new(40, 14))?
            .draw(|f| render::draw(f, &mut app, &host, &config))?;
        assert!(matches!(
            press(&mut app, KeyCode::Enter),
            Decision::Continue
        ));
        assert!(app.reset.is_some());
        press(&mut app, KeyCode::Esc);
        assert!(app.reset.is_none());
        Ok(())
    }
}
