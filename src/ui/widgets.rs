use super::theme::Palette;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

/// Échappe les caractères de contrôle hors sauts de ligne et tabulations.
pub(super) fn safe_text(text: &str) -> String {
    text.chars()
        .flat_map(|ch| {
            if ch.is_control() && !matches!(ch, '\n' | '\t') {
                ch.escape_default().collect::<Vec<_>>()
            } else {
                vec![ch]
            }
        })
        .collect()
}

/// Cadre principal arrondi du Cockpit.
pub(super) fn shell_block(palette: &Palette) -> Block<'static> {
    let style = Style::default().bg(palette.background).fg(palette.text);
    let accent = Style::default().fg(palette.accent);
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .title(" ╱ Sayf · Cockpit ")
        .style(style)
        .border_style(accent)
}

/// En-tête de section avec filet supérieur et titre.
pub(super) fn section_block(title: impl Into<String>, palette: &Palette) -> Block<'static> {
    Block::default()
        .title(title.into())
        .borders(Borders::TOP)
        .border_style(Style::default().fg(palette.accent))
}

/// Cadre arrondi pour les zones de saisie.
pub(super) fn rounded_block(palette: &Palette) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(palette.accent))
}

/// Extrait la fin d'une chaîne saisie pour rester dans la largeur disponible sans couper l'UTF-8.
pub(super) fn tail_input(value: &str, max_width: usize) -> String {
    let mut used = 0;
    let mut tail_chars = Vec::new();
    for ch in value.chars().rev() {
        let width = Line::from(ch.to_string()).width();
        if used + width > max_width {
            break;
        }
        used += width;
        tail_chars.push(ch);
    }
    tail_chars.into_iter().rev().collect()
}

/// Rend le pied de page à deux colonnes et retourne uniquement les zones cliquables de la 1re ligne.
pub(super) fn render_footer(
    frame: &mut Frame,
    footer: Rect,
    back: &str,
    action: &str,
    palette: &Palette,
) -> (Rect, Rect) {
    let [back_rect, action_rect] =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(footer);
    let key_style = Style::default()
        .fg(palette.accent)
        .add_modifier(Modifier::BOLD);
    let mut draw = |text: &str, area: Rect| {
        let lines: Vec<_> = text
            .lines()
            .map(|line| match line.split_once(']') {
                Some((key, label)) if key.starts_with('[') => Line::from(vec![
                    Span::styled(format!("{key}]"), key_style),
                    Span::raw(label.to_owned()),
                ]),
                _ => Line::raw(line.to_owned()),
            })
            .collect();
        let width = lines
            .first()
            .map_or(0, Line::width)
            .min(usize::from(area.width)) as u16;
        frame.render_widget(Paragraph::new(lines), area);
        Rect::new(area.x, area.y, width, area.height.min(1))
    };
    (draw(back, back_rect), draw(action, action_rect))
}

pub(super) fn reader_line<'a>(
    line: &'a str,
    matched_line: Option<usize>,
    palette: &Palette,
) -> Line<'a> {
    let Some((gutter, content)) = reader_gutter(line) else {
        return Line::raw(line);
    };
    let matched = matched_line.is_some_and(|number| reader_number(line) == Some(number));
    if matched {
        let style = Style::default()
            .fg(palette.accent)
            .add_modifier(Modifier::BOLD);
        return Line::from(vec![
            Span::styled(
                format!("›{}│", gutter.strip_prefix(' ').unwrap_or(gutter)),
                style,
            ),
            Span::styled(content, style),
        ]);
    }
    Line::from(vec![
        Span::styled(format!("{gutter}│"), Style::default().fg(palette.secondary)),
        Span::raw(content),
    ])
}

pub(super) fn reader_gutter(line: &str) -> Option<(&str, &str)> {
    let (gutter, content) = line.split_once('│')?;
    let marker = gutter.trim();
    (!marker.is_empty()
        && marker
            .bytes()
            .all(|byte| matches!(byte, b' ' | b'0'..=b'9' | b'+' | b'-' | b'~')))
    .then_some((gutter, content))
}

pub(super) fn reader_number(line: &str) -> Option<usize> {
    let (gutter, _) = line.split_once('│')?;
    gutter
        .trim()
        .trim_start_matches(['+', '-', '~'])
        .trim()
        .parse()
        .ok()
}

/// Interprets only the foreground sequences emitted by the syntax highlighter.
pub(super) fn highlighted_preview(text: &str) -> Vec<Line<'static>> {
    text.lines()
        .map(|line| {
            let mut spans = Vec::new();
            let mut style = Style::default();
            let mut chunks = line.split('\x1b');
            if let Some(first) = chunks.next().filter(|first| !first.is_empty()) {
                spans.push(Span::styled(safe_text(first), style));
            }
            for chunk in chunks {
                if let Some((code, content)) = chunk
                    .strip_prefix('[')
                    .and_then(|code| code.split_once('m'))
                {
                    let values: Vec<_> = code
                        .split(';')
                        .map(str::parse::<u8>)
                        .collect::<Result<_, _>>()
                        .unwrap_or_default();
                    match values.as_slice() {
                        [0] => style = Style::default(),
                        [38, 5, index] => style = Style::default().fg(Color::Indexed(*index)),
                        [38, 2, r, g, b] => style = Style::default().fg(Color::Rgb(*r, *g, *b)),
                        _ => {}
                    }
                    if !content.is_empty() {
                        spans.push(Span::styled(safe_text(content), style));
                    }
                }
            }
            Line::from(spans)
        })
        .collect()
}

pub(super) fn shorten(text: &str, width: usize) -> String {
    use unicode_segmentation::UnicodeSegmentation;
    if Line::raw(text).width() <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut left = String::new();
    let mut right = String::new();
    let mut remaining = width - 1;
    for g in text.graphemes(true).rev() {
        let n = Line::raw(g).width();
        if n > remaining.saturating_sub(width / 2) {
            break;
        }
        right.insert_str(0, g);
        remaining -= n;
    }
    for g in text.graphemes(true) {
        let n = Line::raw(g).width();
        if n > remaining {
            break;
        }
        left.push_str(g);
        remaining -= n;
    }
    format!("{left}…{right}")
}

#[cfg(test)]
mod clipping_tests {
    use super::*;
    #[test]
    fn short_names_preserve_both_ends() {
        let short = shorten("re\u{301}sume\u{301} fichier très long 日本語.pdf", 11);
        assert!(short.starts_with("re\u{301}"));
        assert!(short.ends_with(".pdf"));
        assert!(Line::raw(short).width() <= 11);
        assert_eq!(shorten("日", 0), "");
    }
}
