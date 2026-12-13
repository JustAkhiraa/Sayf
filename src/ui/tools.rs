use super::{
    state::LiveSystem,
    theme::Palette,
    widgets::{rounded_block, shorten},
};
use crate::{
    config::Interface,
    modules::sys::{self, percent, size},
};
use crossterm::event::KeyCode;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::Line,
    widgets::Paragraph,
};
use std::time::Instant;

#[derive(Default)]
pub(super) struct Inspect {
    pub zoom: Option<char>,
    pub cursor: usize,
    pub by_name: bool,
    pub layout: String,
    pub threshold: u8,
    pub since: [Option<Instant>; 2],
    pub times: std::collections::VecDeque<Instant>,
    pub cores: Vec<f32>,
    pub processes: Vec<sys::ProcessRow>,
    pub memory_first: bool,
    pub offset: usize,
    pub focus: bool,
}
impl Inspect {
    pub fn configure(&mut self, p: &Interface, focus: bool) {
        self.layout = if p.layout.is_empty() {
            "cdn".into()
        } else {
            p.layout.clone()
        };
        self.focus = focus;
        if self.threshold != p.threshold {
            self.since = [None; 2];
            self.threshold = p.threshold;
        }
    }
    pub fn record(&mut self, values: [u64; 2], now: Instant) {
        if self.times.len() >= 60 {
            self.times.pop_front();
        }
        self.times.push_back(now);
        for (i, v) in values.iter().enumerate() {
            if self.threshold == 0 || *v < self.threshold as u64 {
                self.since[i] = None;
            } else {
                self.since[i].get_or_insert(now);
            }
        }
    }
    pub fn time(&self, n: usize) -> String {
        let Some(now) = self.times.back() else {
            return String::new();
        };
        let Some(t) = self.times.iter().rev().nth(n) else {
            return String::new();
        };
        let ms = now.duration_since(*t).as_millis();
        if ms.is_multiple_of(1000) || ms >= 10000 {
            format!("{} s", ms / 1000)
        } else {
            format!("{:.1} s", ms as f32 / 1000.)
        }
    }
}
pub(super) fn layout_text(p: &Interface) -> String {
    let layout = if p.layout.is_empty() {
        "cdn"
    } else {
        &p.layout
    };
    let label = layout
        .chars()
        .map(|c| match c {
            'c' => "CPU et RAM",
            'd' => "Disques",
            _ => "Réseau",
        })
        .collect::<Vec<_>>()
        .join(" › ");
    format!(
        "{label}\n\n1 Bureau   2 Réseau   3 Ma vue\nC D N   Ajouter ou retirer un panneau\nO       Déplacer le premier à la fin\nS       Mémoriser comme « Ma vue »\n\n+ / -   Seuil CPU et RAM · {}\n0       Désactiver le seuil",
        if p.threshold == 0 {
            "inactif".into()
        } else {
            format!("{} %", p.threshold)
        }
    )
}
pub(super) fn layout_key(p: &mut Interface, c: char) {
    if p.layout.is_empty() {
        p.layout = "cdn".into()
    }
    match c.to_ascii_lowercase() {
        '1' => p.layout = "cdn".into(),
        '2' => p.layout = "nc".into(),
        '3' if !p.custom.is_empty() => p.layout = p.custom.clone(),
        's' => p.custom = p.layout.clone(),
        'o' => {
            let c = p.layout.remove(0);
            p.layout.push(c);
        }
        k @ ('c' | 'd' | 'n') => {
            if !p.layout.contains(k) {
                p.layout.push(k)
            } else if p.layout.len() > 1 {
                p.layout.retain(|v| v != k)
            }
        }
        '+' => {
            p.threshold = if p.threshold == 0 {
                80
            } else {
                (p.threshold + 5).min(100)
            }
        }
        '-' => p.threshold = p.threshold.saturating_sub(5),
        '0' => p.threshold = 0,
        _ => {}
    }
}
pub(super) fn handle(s: &mut LiveSystem, code: KeyCode) -> bool {
    use KeyCode::*;
    let a = &mut s.inspect;
    match code {
        Esc if a.zoom.is_some() => {
            a.zoom = None;
            a.processes.clear();
        }
        Char('d') => a.by_name = !a.by_name,
        Char('1' | '2' | '3' | '4' | 'c' | 'p') => {
            let Char(c) = code else { return false };
            if c == 'p' && a.zoom == Some('p') && !a.memory_first {
                if !s.paused {
                    a.memory_first = true;
                    a.processes.sort_by_key(|r| std::cmp::Reverse(r.memory));
                }
            } else {
                a.zoom = if a.zoom == Some(c) { None } else { Some(c) };
                a.memory_first = false;
                a.offset = 0;
                if a.zoom != Some('p') {
                    a.processes.clear();
                }
            }
        }
        Left if s.paused => a.cursor = (a.cursor + 1).min(a.times.len().saturating_sub(1)),
        Right if s.paused => a.cursor = a.cursor.saturating_sub(1),
        Down if a.zoom == Some('c') => {
            a.offset = (a.offset + 1).min(a.cores.len().saturating_sub(1))
        }
        Up if a.zoom == Some('c') => a.offset = a.offset.saturating_sub(1),
        _ => return false,
    };
    true
}
pub(super) fn ticket(s: &LiveSystem) -> String {
    let Some(t) = s.snapshot.as_ref() else {
        return "En attente de mesures".into();
    };
    let rx = t
        .networks
        .iter()
        .map(|n| n.received)
        .fold(0u64, u64::saturating_add);
    let tx = t
        .networks
        .iter()
        .map(|n| n.transmitted)
        .fold(0u64, u64::saturating_add);
    let free = t
        .disks
        .iter()
        .filter(|d| d.total > 0)
        .map(|d| d.total.saturating_sub(d.used))
        .min()
        .map(size)
        .unwrap_or_else(|| "—".into());
    format!(
        "Sayf · état du système\nCPU {:.1} % · {} cœurs\nRAM {} / {} · {} %\nSwap {} / {}\nPlus petit espace libre  {free}\nRéseau reçu {} /s · envoyé {} /s",
        t.cpu,
        t.cores,
        size(t.memory_used),
        size(t.memory_total),
        percent(t.memory_used, t.memory_total),
        size(t.swap_used),
        size(t.swap_total),
        size(rx),
        size(tx)
    )
}
pub(super) fn extras(frame: &mut Frame, body: Rect, s: &LiveSystem, p: &Palette) {
    let a = &s.inspect;
    let cores = a.zoom == Some('c');
    let title = if cores {
        "Cœurs · ↑ ↓ Défiler"
    } else if a.memory_first {
        "Top 5 · Mémoire    P Fermer"
    } else {
        "Top 5 · CPU    P Trier par mémoire"
    };
    let border = rounded_block(p).title(format!(" ╱ {title} "));
    let inner = border.inner(body);
    frame.render_widget(border, body);
    let style = Style::default()
        .fg(p.secondary)
        .add_modifier(Modifier::BOLD);
    if cores {
        let cols = (inner.width / 15).max(1);
        for (i, v) in a
            .cores
            .iter()
            .enumerate()
            .skip(a.offset)
            .take((cols as usize) * (inner.height as usize))
        {
            let pos = (i - a.offset) as u16;
            let dot = ["·", "○", "◔", "◑", "◕", "●"][(*v / 20.).ceil().min(5.) as usize];
            let line = Line::styled(format!(" {:>3}  {dot} {:>3.0} %", i + 1, v), style);
            frame.render_widget(
                line,
                Rect::new(inner.x + (pos % cols) * 15, inner.y + pos / cols, 15, 1),
            );
        }
    } else {
        let mut lines = vec![
            Line::styled("   CPU        RAM       Processus", style),
            Line::default(),
        ];
        for item in &a.processes {
            lines.push(Line::raw(format!(
                " {:>5.1} %  {:>10}   {}",
                item.cpu,
                size(item.memory),
                shorten(
                    &item.name.escape_debug().to_string(),
                    inner.width.saturating_sub(24) as usize
                )
            )));
        }
        if a.processes.is_empty() {
            lines.push(Line::raw(if s.paused {
                "En pause · Espace pour mesurer"
            } else {
                "Mesure en cours…"
            }));
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timed_history_and_user_layout() {
        let mut p = Interface::default();
        for key in ['2', 'd', 'o', 's', '1', '3', '+'] {
            layout_key(&mut p, key);
        }
        assert_eq!(p.layout, "cdn");
        assert_eq!(p.threshold, 80);
        let mut a = Inspect::default();
        a.configure(&p, false);
        let now = Instant::now();
        a.record([84, 40], now);
        a.record([82, 42], now + std::time::Duration::from_secs(18));
        assert_eq!(a.time(1), "18 s");
        assert_eq!(a.since, [Some(now), None]);
        a.record([5, 12], now + std::time::Duration::from_secs(19));
        assert_eq!(a.since, [None, None]);
    }
}
