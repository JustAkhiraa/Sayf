use super::{
    TerminalSession,
    theme::Palette,
    widgets::{rounded_block, safe_text, shorten},
};
use crate::{config::Config, modules::document::Document};
use anyhow::{Result, ensure};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout},
    style::{Modifier, Style},
    text::Line,
    widgets::Paragraph,
};
use std::{
    collections::VecDeque,
    io::{self, IsTerminal},
    path::PathBuf,
};
use unicode_segmentation::UnicodeSegmentation;

struct Editor {
    doc: Document,
    pos: usize,
    undo: VecDeque<(usize, String)>,
    notice: String,
    quit: bool,
}
fn start(s: &str, i: usize) -> usize {
    s[..i].rfind('\n').map_or(0, |n| n + 1)
}
fn end(s: &str, i: usize) -> usize {
    s[i..].find('\n').map_or(s.len(), |n| n + i)
}
fn prev(s: &str, i: usize) -> usize {
    s[..i]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(n, _)| n)
}
fn next(s: &str, i: usize) -> usize {
    s[i..].graphemes(true).next().map_or(i, |g| i + g.len())
}
fn shown(s: &str) -> String {
    safe_text(s).replace('\t', "    ")
}
impl Editor {
    fn replace(&mut self, from: usize, to: usize, text: &str) {
        if self.doc.text.len() - (to - from) + text.len() > 2 * 1024 * 1024 {
            self.notice = "Limite de 2 Mio".into();
            return;
        }
        let mut n = self.doc.text.len();
        while self.undo.len() >= 80
            || self.undo.iter().any(|(_, s)| {
                n += s.len();
                n > 8 * 1024 * 1024
            })
        {
            self.undo.pop_front();
            n = self.doc.text.len();
        }
        self.undo.push_back((self.pos, self.doc.text.clone()));
        self.doc.text.replace_range(from..to, text);
        self.pos = from + text.len();
    }
    fn vertical(&mut self, down: bool) {
        let s = &self.doc.text;
        let a = start(s, self.pos);
        let b = end(s, self.pos);
        let col = s[a..self.pos].graphemes(true).count();
        let row = if down {
            if b == s.len() {
                return;
            };
            b + 1
        } else {
            if a == 0 {
                return;
            };
            start(s, a - 1)
        };
        self.pos = row
            + s[row..end(s, row)]
                .graphemes(true)
                .take(col)
                .map(str::len)
                .sum::<usize>();
    }
    fn key(&mut self, code: KeyCode, ctrl: bool) -> bool {
        use KeyCode::*;
        if code == Esc || ctrl && matches!(code, Char('q' | 'c')) {
            if !self.doc.dirty() || self.quit {
                return true;
            }
            self.quit = true;
            self.notice = "Échap encore pour abandonner · Ctrl+S pour sauver".into();
            return false;
        }
        self.quit = false;
        self.notice.clear();
        let i = self.pos;
        let s = &self.doc.text;
        match code {
            Char('s') if ctrl => {
                self.notice = match self.doc.save() {
                    Ok(()) => "✓ Enregistré".into(),
                    Err(e) => format!("! {e}"),
                }
            }
            Char('z') if ctrl => {
                if let Some((pos, text)) = self.undo.pop_back() {
                    self.pos = pos;
                    self.doc.text = text
                }
            }
            Left => self.pos = prev(s, i),
            Right => self.pos = next(s, i),
            Up | Down => self.vertical(code == Down),
            Home => self.pos = start(s, i),
            End => self.pos = end(s, i),
            Backspace if i > 0 => self.replace(prev(s, i), i, ""),
            Delete if i < s.len() => self.replace(i, next(s, i), ""),
            Enter => self.replace(i, i, "\n"),
            Tab => self.replace(i, i, "\t"),
            Char(c) if !ctrl && !c.is_control() => self.replace(i, i, &c.to_string()),
            _ => {}
        }
        false
    }
}
pub(crate) fn run(path: PathBuf, line: Option<usize>, config: &Config) -> Result<bool> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Terminal interactif requis"
    );
    let doc = Document::open(path)?;
    let pos = line
        .filter(|n| *n > 1)
        .and_then(|n| doc.text.match_indices('\n').nth(n - 2))
        .map_or(0, |(n, _)| n + 1);
    let mut editor = Editor {
        doc,
        pos,
        undo: VecDeque::new(),
        notice: String::new(),
        quit: false,
    };
    let mut saved = false;
    let _guard = TerminalSession::enter()?;
    let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let palette = Palette::from_theme(config.theme);
    let style = Style::default()
        .fg(palette.accent)
        .add_modifier(Modifier::BOLD);
    let mut top = 0;
    loop {
        term.draw(|frame| {
            let r = frame.area();
            if r.width < 18 || r.height < 5 {
                return;
            }
            let s = &editor.doc.text;
            let i = editor.pos;
            let name = shorten(
                &shown(&editor.doc.path.display().to_string()),
                r.width.saturating_sub(18) as usize,
            );
            let block = rounded_block(&palette).title(format!(
                " ╱ Édition · {name} {} ",
                if editor.doc.dirty() { "●" } else { "" }
            ));
            let inner = block.inner(r);
            frame.render_widget(block, r);
            let [body, footer] =
                Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
            let y = s[..i].bytes().filter(|b| *b == b'\n').count();
            let x = Line::raw(shown(&s[start(s, i)..i])).width();
            top = top.min(y).max((y + 1).saturating_sub(body.height.into()));
            let dx = x.saturating_sub(usize::from(body.width.saturating_sub(9)));
            for (idx, row) in s
                .split('\n')
                .skip(top)
                .take(body.height as usize)
                .enumerate()
            {
                let n = idx + top;
                let rect = ratatui::layout::Rect::new(body.x, body.y + idx as u16, body.width, 1);
                frame.render_widget(
                    Line::styled(
                        format!("{:>6} ", n + 1),
                        if n == y {
                            style
                        } else {
                            Style::default().fg(palette.secondary)
                        },
                    ),
                    rect,
                );
                let mut skip = if n == y { dx } else { 0 };
                let visible = shown(row);
                let text = visible
                    .graphemes(true)
                    .skip_while(|g| {
                        if skip == 0 {
                            return false;
                        }
                        skip = skip.saturating_sub(Line::raw(*g).width());
                        true
                    })
                    .take(body.width as usize)
                    .collect::<String>();
                frame.render_widget(
                    Paragraph::new(text),
                    ratatui::layout::Rect::new(rect.x + 7, rect.y, rect.width - 7, 1),
                );
            }
            frame.set_cursor_position((body.x + 7 + (x - dx) as u16, body.y + (y - top) as u16));
            let hint = if editor.notice.is_empty() {
                "Ctrl+S  Enregistrer   Ctrl+Z  Annuler   Échap  Fermer".into()
            } else {
                shown(&editor.notice)
            };
            frame.render_widget(Line::styled(hint, style), footer);
        })?;
        match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
                if editor.key(k.code, ctrl) {
                    return Ok(saved);
                }
                if k.code == KeyCode::Char('s') && ctrl && editor.notice.starts_with('✓') {
                    saved = true;
                }
            }
            Event::Paste(text) => {
                editor.quit = false;
                let input = text
                    .replace("\r\n", "\n")
                    .replace('\r', "\n")
                    .replace('\0', "");
                editor.replace(editor.pos, editor.pos, &input);
            }
            _ => {}
        }
    }
}
