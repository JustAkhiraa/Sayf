use super::{
    state::LiveSystem,
    theme::Palette,
    widgets::{rounded_block, section_block},
};
use crate::{
    config::Lang,
    modules::sys::{self, Section, Snapshot, size},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Sparkline},
};
use std::collections::VecDeque;

fn strong(color: Color) -> Style {
    Style::default().fg(color).add_modifier(Modifier::BOLD)
}

fn meter(width: u16, value: u64, color: Color) -> Line<'static> {
    let n = usize::from(width);
    let used = (n * value.min(100) as usize + 50) / 100;
    Line::from(vec![
        Span::styled("━".repeat(used), strong(color)),
        Span::styled(
            "┄".repeat(n - used),
            Style::default().add_modifier(Modifier::DIM),
        ),
    ])
}

struct Metric<'a> {
    label: &'static str,
    color: Color,
    value: String,
    percent: u64,
    detail: String,
    history: &'a VecDeque<u64>,
}

impl Metric<'_> {
    fn draw(&self, frame: &mut Frame, area: Rect, palette: &Palette, s: &LiveSystem, index: usize) {
        if area.height < 3 || area.width < 5 {
            return;
        }
        let compact = area.height < 5;
        let mut inner = area;
        if !compact {
            let block = rounded_block(palette).border_style(Style::default().fg(self.color));
            inner = block.inner(area);
            frame.render_widget(block, area);
        }
        let line = Line::from(vec![
            Span::styled(format!(" {}  ", self.label), strong(self.color)),
            Span::styled(
                self.value.clone(),
                Style::default().add_modifier(Modifier::BOLD),
            ),
        ]);
        frame.render_widget(line, inner);
        let width = inner.width.saturating_sub(2);
        frame.render_widget(
            meter(width, self.percent, self.color),
            Rect::new(inner.x + 1, inner.y + 1, width, 1),
        );
        frame.render_widget(
            Line::raw(format!(" {}", self.detail)),
            Rect::new(inner.x, inner.bottom() - 1, inner.width, 1),
        );
        if inner.height > 3 && !self.history.is_empty() {
            let count = self.history.len().min(width as usize);
            let skip = (s.inspect.cursor + 1).saturating_sub(count);
            let samples: Vec<_> = self
                .history
                .iter()
                .skip(self.history.len() - count - skip)
                .take(count)
                .copied()
                .collect();
            let graph = Rect::new(
                inner.right() - 1 - count as u16,
                inner.y + 2,
                count as u16,
                inner.height - 3,
            );
            frame.render_widget(
                Sparkline::default()
                    .data(&samples)
                    .max(100)
                    .style(Style::default().fg(self.color)),
                graph,
            );
            if s.inspect.threshold > 0 {
                let y = graph.bottom()
                    - 1
                    - ((graph.height - 1) * u16::from(s.inspect.threshold) / 100);
                frame.buffer_mut().set_style(
                    Rect::new(graph.x, y, graph.width, 1),
                    Style::default().add_modifier(Modifier::UNDERLINED),
                );
            }
            if s.paused {
                let x = graph.right() - 1 - (s.inspect.cursor - skip) as u16;
                frame.buffer_mut().set_style(
                    Rect::new(x, graph.y, 1, graph.height),
                    Style::default().add_modifier(Modifier::REVERSED),
                );
            }
            if !s.inspect.times.is_empty() {
                let axis = if s.paused {
                    let val = self
                        .history
                        .iter()
                        .rev()
                        .nth(s.inspect.cursor)
                        .copied()
                        .unwrap_or_default();
                    format!(" −{} · {val} %", s.inspect.time(s.inspect.cursor))
                } else if let Some(t) = s.inspect.since[index] {
                    format!(
                        " ≥{} % · {} s",
                        s.inspect.threshold,
                        s.inspect
                            .times
                            .back()
                            .map_or(0, |now| now.duration_since(t).as_secs())
                    )
                } else {
                    format!(" −{} → 0 s", s.inspect.time(count - 1))
                };
                frame.render_widget(
                    Line::styled(axis, strong(self.color)),
                    Rect::new(area.x + 1, area.bottom() - 1, area.width - 2, 1),
                );
            }
        }
    }
}

fn metrics(
    frame: &mut Frame,
    area: Rect,
    s: &Snapshot,
    system: &LiveSystem,
    lang: Lang,
    palette: &Palette,
) {
    let [cards, meta] = Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).areas(area);
    let [cpu, mem] = Layout::horizontal([Constraint::Fill(1); 2])
        .spacing(1)
        .areas(cards);
    let (cpu, mem) = match system.inspect.zoom {
        Some('1') => (cards, Rect::default()),
        Some('2') => (Rect::default(), cards),
        _ => (cpu, mem),
    };
    let load = s.cpu.clamp(0.0, 100.0);
    let ram = sys::percent(s.memory_used, s.memory_total);
    Metric {
        label: "CPU",
        color: palette.secondary,
        value: format!("{load:.1} %"),
        percent: load.round() as u64,
        detail: format!("{} {}", s.cores, lang.text("cœurs", "cores")),
        history: &system.cpu_history,
    }
    .draw(frame, cpu, palette, system, 0);
    Metric {
        label: lang.text("Mémoire", "Memory"),
        color: palette.accent,
        value: if s.memory_total == 0 {
            "—".into()
        } else {
            format!("{ram} %")
        },
        percent: ram,
        detail: format!("{} / {}", size(s.memory_used), size(s.memory_total)),
        history: &system.memory_history,
    }
    .draw(frame, mem, palette, system, 1);
    let uptime = format!(
        "{} {} {:02} h {:02} min",
        s.uptime / 86400,
        lang.text("j", "d"),
        s.uptime / 3600 % 24,
        s.uptime / 60 % 60
    );
    let [left, right] = Layout::horizontal([Constraint::Fill(1); 2]).areas(meta);
    frame.render_widget(
        Line::raw(format!(
            " {}{uptime}",
            if left.width >= 30 {
                lang.text("Actif · ", "Up · ")
            } else {
                ""
            }
        )),
        left,
    );
    let swap = format!(" Swap  {} / {}", size(s.swap_used), size(s.swap_total));
    let swap = if swap.len() > usize::from(right.width) {
        format!(
            " Swap  {}  ·  {} %",
            size(s.swap_used),
            sys::percent(s.swap_used, s.swap_total)
        )
    } else {
        swap
    };
    frame.render_widget(Line::raw(swap), right);
    if system.paused && !system.inspect.times.is_empty() {
        let pos = system.inspect.cursor;
        let cpu = system
            .cpu_history
            .iter()
            .rev()
            .nth(pos)
            .copied()
            .unwrap_or_default();
        let ram = system
            .memory_history
            .iter()
            .rev()
            .nth(pos)
            .copied()
            .unwrap_or_default();
        frame.render_widget(ratatui::widgets::Clear, meta);
        frame.render_widget(
            Line::styled(
                format!(
                    " ← −{}   CPU {cpu} %   RAM {ram} % →",
                    system.inspect.time(pos)
                ),
                strong(palette.accent),
            ),
            meta,
        );
    }
}

struct Row {
    name: String,
    values: Line<'static>,
}

fn table(
    frame: &mut Frame,
    area: Rect,
    title: String,
    rows: Vec<Row>,
    system: &LiveSystem,
    palette: &Palette,
) {
    let shown = usize::from(area.height.saturating_sub(1));
    let offset = usize::from(system.scroll).min(rows.len().saturating_sub(shown));
    let range = if rows.len() > shown {
        format!("  {}–{}/{}", offset + 1, offset + shown, rows.len())
    } else {
        String::new()
    };
    let block = section_block(format!(" {title}{range} "), palette);
    let body = block.inner(area);
    frame.render_widget(block, area);
    let width = rows.iter().map(|r| r.values.width()).max().unwrap_or(0) as u16;
    let [names, values] =
        Layout::horizontal([Constraint::Min(8), Constraint::Length(width + 1)]).areas(body);
    for (i, row) in rows.into_iter().skip(offset).take(shown).enumerate() {
        let y = body.y + i as u16;
        let name = Line::raw(format!(" {}", row.name));
        let shift = system
            .horizontal
            .min((name.width() as u16).saturating_sub(names.width.saturating_sub(1)));
        frame.render_widget(
            Paragraph::new(name).scroll((0, shift)),
            Rect::new(names.x, y, names.width - 1, 1),
        );
        frame.render_widget(
            row.values.right_aligned(),
            Rect::new(values.x, y, values.width - 1, 1),
        );
    }
}

fn disks(
    frame: &mut Frame,
    area: Rect,
    s: &Snapshot,
    system: &LiveSystem,
    lang: Lang,
    palette: &Palette,
) {
    let title = if s.disks.is_empty() {
        lang.text("Aucun volume accessible", "No volumes available")
    } else {
        lang.text(
            "Disques  ·  libre / capacité  ·  % utilisé",
            "Disks  ·  free / capacity  ·  % used",
        )
    };
    let mut sorted: Vec<_> = s.disks.iter().collect();
    if !system.inspect.by_name {
        sorted.sort_by_key(|d| d.total.saturating_sub(d.used));
    }
    let rows = sorted
        .into_iter()
        .map(|d| {
            let percent = sys::percent(d.used, d.total);
            let mut spans = vec![Span::raw(format!(
                "{:>10} / {:>10}   ",
                size(d.total.saturating_sub(d.used)),
                size(d.total)
            ))];
            if area.width >= 80 {
                spans.extend(meter(12, percent, palette.secondary).spans);
            }
            spans.push(Span::styled(
                if d.total == 0 {
                    "     —".into()
                } else {
                    format!(" {percent:>3} %")
                },
                strong(palette.secondary),
            ));
            Row {
                name: d.mount.escape_debug().to_string(),
                values: Line::from(spans),
            }
        })
        .collect();
    table(frame, area, title.into(), rows, system, palette);
}

fn network(
    frame: &mut Frame,
    area: Rect,
    s: &Snapshot,
    system: &LiveSystem,
    lang: Lang,
    palette: &Palette,
) {
    let mut interfaces: Vec<_> = s.networks.iter().collect();
    if system.section == Section::All && system.inspect.zoom != Some('4') {
        interfaces.retain(|n| n.received != 0 || n.transmitted != 0);
        interfaces.sort_by_key(|n| std::cmp::Reverse(n.received.saturating_add(n.transmitted)));
    }
    let hidden = s.networks.len() - interfaces.len();
    let mut title = lang
        .text("Réseau  ·  ↓ reçu  ↑ envoyé", "Network  ·  ↓ in  ↑ out")
        .to_owned();
    if hidden > 0 {
        title.push_str(&format!("  ·  {hidden} {}", lang.text("au repos", "idle")));
    }
    if s.networks.is_empty() {
        title = lang
            .text("Aucune interface accessible", "No interfaces available")
            .into();
    }
    let scale = interfaces
        .iter()
        .map(|n| n.received.max(n.transmitted))
        .max()
        .unwrap_or(1)
        .max(1);
    let half = (area.width.saturating_sub(46) / 2).min(14) as usize;
    let bar = |n: u64, left: bool| {
        let k = (n as u128 * half as u128).div_ceil(scale as u128) as usize;
        let solid = "━".repeat(k);
        let blank = " ".repeat(half - k);
        if left {
            format!("{blank}{solid}")
        } else {
            format!("{solid}{blank}")
        }
    };
    let mut rows: Vec<_> = interfaces
        .into_iter()
        .map(|n| Row {
            name: n.name.escape_debug().to_string(),
            values: Line::from(vec![
                Span::styled(
                    format!("↓ {:>10}/s {}│", size(n.received), bar(n.received, true)),
                    strong(palette.secondary),
                ),
                Span::styled(
                    format!(
                        "{} ↑ {:>10}/s",
                        bar(n.transmitted, false),
                        size(n.transmitted)
                    ),
                    strong(palette.accent),
                ),
            ]),
        })
        .collect();
    if rows.is_empty() && hidden > 0 {
        rows.push(Row {
            name: lang
                .text(
                    "Aucun trafic  ·  F pour changer de vue",
                    "No traffic  ·  F to change view",
                )
                .into(),
            values: Line::default(),
        });
    }
    table(frame, area, title, rows, system, palette);
}

pub(super) fn draw(
    frame: &mut Frame,
    controls: Rect,
    body: Rect,
    system: &mut LiveSystem,
    lang: Lang,
    palette: &Palette,
) {
    let [refresh, filter] = Layout::horizontal([Constraint::Fill(1); 2]).areas(controls);
    let live = if system.paused {
        lang.text("Ⅱ en pause", "Ⅱ paused")
    } else {
        lang.text("● en direct", "● live")
    };
    let ms = system.interval.as_millis();
    let interval = if ms.is_multiple_of(1000) {
        format!("{} s", ms / 1000)
    } else {
        format!("{ms} ms")
    };
    frame.render_widget(
        Line::from(vec![
            Span::styled(
                live,
                strong(if system.paused {
                    palette.accent
                } else {
                    palette.secondary
                }),
            ),
            Span::raw(format!("  [I] {interval}")),
        ]),
        refresh,
    );
    frame.render_widget(
        Line::styled(
            format!("[F] {}  ›", system.section.label(lang)),
            strong(palette.accent),
        )
        .right_aligned(),
        filter,
    );
    let Some(s) = system.snapshot.as_ref() else {
        frame.render_widget(
            Line::raw(lang.text("Mesure du CPU en cours…", "Sampling the CPU…")),
            body,
        );
        return;
    };
    let section = match system.inspect.zoom {
        Some('p' | 'c') => return super::tools::extras(frame, body, system, palette),
        Some('1' | '2') => Section::Core,
        Some('3') => Section::Disks,
        Some('4') => Section::Network,
        _ if system.inspect.focus && system.section == Section::All => Section::Core,
        _ => system.section,
    };
    let max_scroll = match section {
        Section::Core => {
            metrics(frame, body, s, system, lang, palette);
            0
        }
        Section::All => {
            let layout = if system.inspect.layout.is_empty() {
                "cdn"
            } else {
                &system.inspect.layout
            };
            let height = match body.height {
                0..=13 => 4,
                14..=16 => 6,
                _ => 8,
            };
            let parts = Layout::vertical(layout.chars().map(|c| {
                if c == 'c' && layout.len() > 1 {
                    Constraint::Length(height)
                } else {
                    Constraint::Fill(1)
                }
            }))
            .split(body);
            let mut max = 0;
            for (panel, r) in layout.chars().zip(parts.iter().copied()) {
                let count = match panel {
                    'd' => {
                        disks(frame, r, s, system, lang, palette);
                        s.disks.len()
                    }
                    'n' => {
                        network(frame, r, s, system, lang, palette);
                        s.networks
                            .iter()
                            .filter(|n| n.received != 0 || n.transmitted != 0)
                            .count()
                    }
                    _ => {
                        metrics(frame, r, s, system, lang, palette);
                        0
                    }
                };
                max = max.max(count.saturating_sub(r.height.saturating_sub(1) as usize));
            }
            max
        }
        Section::Disks => {
            disks(frame, body, s, system, lang, palette);
            s.disks.len().saturating_sub(body.height as usize - 1)
        }
        Section::Network => {
            network(frame, body, s, system, lang, palette);
            s.networks.len().saturating_sub(body.height as usize - 1)
        }
    };
    system.scroll = system.scroll.min(max_scroll.min(u16::MAX as usize) as u16);
}
