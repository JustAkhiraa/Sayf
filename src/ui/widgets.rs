use super::theme::Palette;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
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
        .title(" Sayf · Cockpit ")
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
    let accent = Style::default().fg(palette.accent);
    frame.render_widget(
        Paragraph::new(back).style(accent).wrap(Wrap { trim: true }),
        back_rect,
    );
    frame.render_widget(
        Paragraph::new(action)
            .style(accent)
            .wrap(Wrap { trim: true }),
        action_rect,
    );
    (
        Rect {
            height: back_rect.height.min(1),
            ..back_rect
        },
        Rect {
            height: action_rect.height.min(1),
            ..action_rect
        },
    )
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
