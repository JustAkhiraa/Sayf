use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::Rect,
    style::Modifier,
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use regex::RegexBuilder;
use std::ops::Range;

#[derive(Default)]
pub(super) struct ReaderSearch {
    pub(super) draft: Option<String>,
    pub(super) query: String,
    pub(super) index: usize,
    pub(super) hits: Vec<Occurrence>,
    pub(super) reveal: bool,
}

pub(super) struct Occurrence {
    pub(super) row: usize,
    pub(super) bytes: Range<usize>,
}

impl Occurrence {
    pub(super) fn reveal(
        &self,
        source: &str,
        rendered: &[Line<'_>],
        viewport: Rect,
        wrap: bool,
        scroll: &mut u16,
        horizontal: &mut u16,
    ) {
        let start = self.bytes.start;
        if wrap {
            let word_start = source[..start]
                .rfind(char::is_whitespace)
                .map_or(0, |index| {
                    index + source[index..].chars().next().map_or(0, char::len_utf8)
                });
            let word_end = source[start..]
                .find(char::is_whitespace)
                .map_or(source.len(), |offset| start + offset);
            let first = source[start..].chars().next().map_or(0, char::len_utf8);
            let end = if Line::from(&source[word_start..word_end]).width()
                > usize::from(viewport.width)
            {
                start + first
            } else {
                word_end.max(start + first)
            };
            let wrap = Wrap { trim: false };
            let before = Paragraph::new(rendered[..self.row].to_vec()).wrap(wrap);
            let prefix = Paragraph::new(&source[..end]).wrap(wrap);
            let row = before.line_count(viewport.width)
                + prefix.line_count(viewport.width).saturating_sub(1);
            *scroll = row.saturating_sub(2).min(u16::MAX as usize) as u16;
        } else {
            *scroll = self.row.saturating_sub(2).min(u16::MAX as usize) as u16;
            let first_column = Line::from(&source[..start]).width();
            let last_column = Line::from(&source[..self.bytes.end]).width();
            if first_column < usize::from(*horizontal)
                || last_column > usize::from(*horizontal) + usize::from(viewport.width)
            {
                *horizontal = first_column.saturating_sub(4).min(u16::MAX as usize) as u16;
            }
        }
    }
}

impl ReaderSearch {
    pub(super) fn append(&mut self, text: &str) {
        if let Some(draft) = &mut self.draft {
            draft.extend(
                text.chars()
                    .filter(|ch| !ch.is_control())
                    .take(256usize.saturating_sub(draft.chars().count())),
            );
        }
    }

    pub(super) fn edit(&mut self, key: KeyEvent, lines: &[String], numbered: bool) {
        match key.code {
            KeyCode::Esc => self.draft = None,
            KeyCode::Enter => {
                self.query = self.draft.take().unwrap_or_default();
                self.hits.clear();
                self.index = 0;
                let literal = regex::escape(&self.query);
                if !literal.is_empty()
                    && let Ok(pattern) = RegexBuilder::new(&literal).case_insensitive(true).build()
                {
                    for (row, line) in lines.iter().enumerate() {
                        let offset = numbered
                            .then(|| super::widgets::reader_gutter(line))
                            .flatten()
                            .map_or(0, |(gutter, _)| gutter.len() + '│'.len_utf8());
                        self.hits
                            .extend(pattern.find_iter(&line[offset..]).map(|hit| Occurrence {
                                row,
                                bytes: offset + hit.start()..offset + hit.end(),
                            }));
                    }
                }
                self.reveal = !self.hits.is_empty();
            }
            KeyCode::Backspace => {
                if let Some(draft) = &mut self.draft {
                    draft.pop();
                }
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let Some(draft) = &mut self.draft {
                    draft.clear();
                }
            }
            KeyCode::Char(ch)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.append(ch.encode_utf8(&mut [0; 4]));
            }
            _ => {}
        }
    }

    pub(super) fn step(&mut self, previous: bool) {
        let count = self.hits.len();
        if count != 0 {
            self.index = (self.index + if previous { count - 1 } else { 1 }) % count;
            self.reveal = true;
        }
    }
}

pub(super) fn highlight(line: &mut Line<'_>, range: Range<usize>) {
    let mut offset = 0;
    let mut spans = Vec::new();
    for mut span in std::mem::take(&mut line.spans) {
        let end = offset + span.content.len();
        if range.start < end && range.end > offset {
            let start = range.start.saturating_sub(offset);
            let stop = range.end.min(end) - offset;
            if let (Some(before), Some(found), Some(after)) = (
                span.content.get(..start),
                span.content.get(start..stop),
                span.content.get(stop..),
            ) {
                spans.push(Span::styled(before.to_owned(), span.style));
                spans.push(Span::styled(
                    found.to_owned(),
                    span.style
                        .add_modifier(Modifier::REVERSED | Modifier::UNDERLINED),
                ));
                span.content = after.to_owned().into();
            }
        }
        spans.push(span);
        offset = end;
    }
    line.spans = spans;
}
