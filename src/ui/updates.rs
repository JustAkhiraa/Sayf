use crate::{
    config::{Config, Lang, Theme},
    modules::pkg::{
        UpdatePlan,
        mac::{Event, Report, Task},
    },
    terminal::{Ink, color_enabled, paint},
};
use anyhow::{Context, Result};
use crossterm::{
    cursor::{MoveToColumn, MoveUp},
    queue,
    terminal::{self, Clear, ClearType},
};
use ratatui::text::Line;
use std::{
    io::{self, Write},
    time::Instant,
};

#[derive(Default)]
enum State {
    #[default]
    Waiting,
    Active(String),
    Done(Report),
    Failed(String),
}

struct Dashboard {
    rows: Vec<(Task, State)>,
    start: Instant,
    lang: Lang,
    theme: Option<Theme>,
    last_size: Option<(u16, u16)>,
    idle: u64,
}

fn clip(text: &str, width: usize) -> String {
    if Line::from(text).width() <= width {
        return text.into();
    }
    let mut result = String::new();
    let mut count = 0;
    for c in text.chars() {
        count += Line::from(c.to_string()).width();
        if count >= width {
            break;
        }
        result.push(c);
    }
    if width > 0 {
        result.push('…');
    }
    result
}

fn label(task: Task, lang: Lang) -> &'static str {
    match task {
        Task::Index => lang.text("Index Homebrew", "Homebrew index"),
        Task::Packages => lang.text("Paquets", "Packages"),
        Task::Cache => lang.text("Cache", "Cache"),
        Task::Store => "Mac App Store",
    }
}

fn outcome(task: Task, r: &Report, lang: Lang) -> String {
    if !r.warning.is_empty() {
        return r.warning.clone();
    }
    if !r.freed.is_empty() {
        return format!("{} {}", r.freed, lang.text("libérés", "freed"));
    }
    if r.changes > 1 {
        return format!("{} {}", r.changes, lang.text("mises à jour", "updates"));
    }
    if r.changes == 1 {
        return r.item.clone();
    }
    if r.current {
        return lang.text("Déjà à jour", "Already up to date").into();
    }
    match task {
        Task::Index => lang.text("Actualisé", "Refreshed"),
        Task::Cache => lang.text("Nettoyage terminé", "Cleanup complete"),
        _ => lang.text("Aucun changement signalé", "No changes reported"),
    }
    .into()
}

impl Dashboard {
    fn apply(&mut self, event: Event) {
        match event {
            Event::Log(_) => {}
            Event::Idle(secs) => self.idle = secs,
            Event::Start(i) => self.rows[i].1 = State::Active(String::new()),
            Event::Item(i, name) => self.rows[i].1 = State::Active(name),
            Event::End(i, report, None) => self.rows[i].1 = State::Done(report),
            Event::End(i, report, Some(error)) => {
                self.rows[i].1 = State::Failed(if report.diagnostic.is_empty() {
                    error
                } else {
                    report.diagnostic
                })
            }
        }
    }

    fn draw(&mut self, out: &mut impl Write, finished: bool) -> io::Result<()> {
        let size = terminal::size().unwrap_or((80, 24));
        let width = usize::from(size.0.saturating_sub(1)).min(78);
        let height = self.rows.len() as u16 + 3;
        let small = width < 36 || size.1 <= height;
        let lines = if small { 1 } else { height };
        if self.last_size == Some(size) {
            queue!(out, MoveUp(lines), MoveToColumn(0))?;
        }
        self.last_size = Some(size);
        let lang = self.lang;
        let total = self.rows.len();
        let done = self
            .rows
            .iter()
            .filter(|(_, r)| matches!(r, State::Done(_)))
            .count();
        let failed = self.rows.iter().any(|(_, r)| matches!(r, State::Failed(_)));
        let (heading, ink) = if failed {
            (lang.text("Échec", "Failed"), Ink::Error)
        } else if finished && done == total {
            (lang.text("Terminé", "Complete"), Ink::Success)
        } else {
            (lang.text("Mises à jour", "Updates"), Ink::Accent)
        };
        let mut line = |text: String| -> io::Result<()> {
            queue!(out, Clear(ClearType::CurrentLine))?;
            writeln!(out, "{text}")
        };
        if !small {
            let time = format!("{} s", self.start.elapsed().as_secs());
            let title = format!("  Sayf   /   macOS   ·   {heading}");
            let space = width.saturating_sub(Line::from(title.as_str()).width() + time.len() + 2);
            let title = clip(&title, width.saturating_sub(time.len() + 2));
            line(format!(
                "{}{}{time}",
                paint(title, ink, self.theme),
                " ".repeat(space)
            ))?;
            let bar = width.saturating_sub(11);
            let fill = bar * done / total;
            line(format!(
                "  {}{}  {done}/{total}",
                paint(
                    if fill == 0 {
                        String::new()
                    } else {
                        format!("{}╱", "━".repeat(fill - 1))
                    },
                    Ink::Accent,
                    self.theme
                ),
                "┄".repeat(bar - fill)
            ))?;
            line(if self.idle >= 5 && !finished {
                clip(
                    &format!("  Dernière activité il y a {} s", self.idle),
                    width,
                )
            } else {
                String::new()
            })?;
        }
        for (task, state) in &self.rows {
            let (icon, ink, mut detail) = match state {
                State::Waiting if finished => ("–", None, lang.text("Ignoré", "Skipped").into()),
                State::Waiting => ("·", None, lang.text("En attente", "Waiting").into()),
                State::Active(item) => (
                    "›",
                    Some(Ink::Accent),
                    if item.is_empty() {
                        lang.text("En cours…", "Running…").into()
                    } else {
                        item.clone()
                    },
                ),
                State::Done(report) if !report.warning.is_empty() => {
                    ("!", Some(Ink::Accent), outcome(*task, report, lang))
                }
                State::Done(report) => ("✓", Some(Ink::Success), outcome(*task, report, lang)),
                State::Failed(reason) => ("✗", Some(Ink::Error), reason.clone()),
            };
            if small && !finished {
                continue;
            }
            if small {
                line(clip(
                    &format!("{icon} {}  {detail}", label(*task, lang)),
                    width,
                ))?;
                continue;
            }
            let name = label(*task, lang);
            let gap = 16usize.saturating_sub(Line::from(name).width());
            detail = clip(&detail, width.saturating_sub(21));
            let mark = ink.map_or_else(|| icon.into(), |v| paint(icon, v, self.theme).to_string());
            line(format!("  {mark}  {name}{}{detail}", " ".repeat(gap)))?;
        }
        if small && !finished {
            line(clip(&format!("{heading}  {done}/{total}"), width))?;
        }
        out.flush()
    }
}

// Stay in cooked mode for manager prompts. Redraw only on meaningful events.
pub(crate) fn run(plan: &UpdatePlan, config: &Config, cockpit: bool) -> Result<()> {
    let mut session = crate::modules::pkg::report::Report {
        calm: config.interface.calm || config.interface.reading,
        ..Default::default()
    };
    run_report(plan, config, cockpit, &mut session)
}
pub(super) fn run_report(
    plan: &UpdatePlan,
    config: &Config,
    cockpit: bool,
    session: &mut crate::modules::pkg::report::Report,
) -> Result<()> {
    session.manager = "Homebrew / App Store".into();
    let mut dashboard = Dashboard {
        rows: plan
            .mac_tasks()
            .context("Plan macOS invalide")?
            .into_iter()
            .map(|t| (t, State::Waiting))
            .collect(),
        start: Instant::now(),
        lang: config.lang,
        theme: color_enabled(true).then_some(config.theme),
        last_size: None,
        idle: 0,
    };
    let mut out = io::stdout().lock();
    let mut render = Ok(());
    let result = plan.run_mac(!cockpit, |event| {
        match &event {
            Event::Log(line) => {
                session.record(line);
                session.reboot |= crate::modules::pkg::report::reboot_signal(line);
                dashboard.idle = 0;
                return;
            }
            Event::End(i, report, error) => {
                session.warning |= !report.warning.is_empty() || error.is_some();
                if error.is_none() {
                    session.done += 1;
                    if matches!(dashboard.rows[*i].0, Task::Packages | Task::Store)
                        && report.changes > 0
                    {
                        session.confirmed = Some(session.confirmed.unwrap_or(0) + report.changes);
                    }
                }
            }
            Event::Item(..) | Event::Idle(_) if session.calm => return,
            _ => {}
        }
        dashboard.apply(event);
        if render.is_ok() {
            render = dashboard.draw(&mut out, false);
        }
    });
    render?;
    dashboard.draw(&mut out, true)?;

    for (task, state) in &dashboard.rows {
        if let State::Failed(message) = state {
            let width = dashboard
                .last_size
                .map_or(80, |size| size.0.saturating_sub(1).min(78));
            if Line::from(message.as_str()).width() > usize::from(width.saturating_sub(21)) {
                writeln!(out, "\n  {} · {message}", label(*task, config.lang))?;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_results_fit_and_do_not_claim_changes() {
        let r = Report::default();
        assert_eq!(
            outcome(Task::Store, &r, Lang::Fr),
            "Aucun changement signalé"
        );
        assert_eq!(clip("abc界", 4), "abc…");
        assert_eq!(clip("déjà", 4), "déjà");
    }
}
