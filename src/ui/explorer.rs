use crate::{config::Lang, modules::files};
use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;
use std::{cmp::Reverse, fs, path::PathBuf};

#[derive(Clone, Copy, Default)]
pub(super) enum Sort {
    #[default]
    Name,
    Size,
    Modified,
    Extension,
}

impl Sort {
    fn next(self) -> Self {
        match self {
            Self::Name => Self::Size,
            Self::Size => Self::Modified,
            Self::Modified => Self::Extension,
            Self::Extension => Self::Name,
        }
    }

    pub(super) fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Name => lang.text("Nom", "Name"),
            Self::Size => lang.text("Taille ↓", "Size ↓"),
            Self::Modified => lang.text("Date ↓", "Date ↓"),
            Self::Extension => lang.text("Extension", "Extension"),
        }
    }
}

pub(super) struct Explorer {
    pub(super) root: PathBuf,
    pub(super) entries: Vec<PathBuf>,
    pub(super) selection: ListState,
    pub(super) hidden: bool,
    pub(super) sort: Sort,
    pub(super) filter: String,
    pub(super) draft: Option<String>,
    before_filter: Option<ListState>,
    paths: Vec<PathBuf>,
}

impl Explorer {
    pub(super) fn open(root: PathBuf, hidden: bool) -> Result<Self> {
        let paths = files::directory_entries(&root, hidden)?;
        let selection = ListState::default().with_selected((!paths.is_empty()).then_some(0));
        Ok(Self {
            root,
            entries: paths.clone(),
            selection,
            hidden,
            sort: Sort::Name,
            filter: String::new(),
            draft: None,
            before_filter: None,
            paths,
        })
    }

    pub(super) fn apply_sort(&mut self, sort: Sort) {
        self.sort = sort;
        // Keep the original name order for entries with equal sort keys.
        self.paths.sort();
        match sort {
            Sort::Name => {}
            Sort::Size => self.paths.sort_by_cached_key(|path| {
                Reverse(
                    fs::symlink_metadata(path)
                        .ok()
                        .filter(|metadata| metadata.is_file())
                        .map(|metadata| metadata.len()),
                )
            }),
            Sort::Modified => self.paths.sort_by_cached_key(|path| {
                Reverse(
                    fs::symlink_metadata(path)
                        .and_then(|metadata| metadata.modified())
                        .ok(),
                )
            }),
            Sort::Extension => self.paths.sort_by_cached_key(|path| {
                path.extension()
                    .map(|ext| ext.to_string_lossy().to_lowercase())
            }),
        }
        self.apply_filter();
    }

    pub(super) fn set_filter(&mut self, filter: String) {
        self.filter = filter;
        self.apply_filter();
    }

    fn apply_filter(&mut self) {
        let needle = self.draft.as_deref().unwrap_or(&self.filter).to_lowercase();
        let selected = self
            .entries
            .get(self.selection.selected().unwrap_or_default());
        let mut next = None;
        let entries = self
            .paths
            .iter()
            .filter(|path| {
                needle.is_empty()
                    || path
                        .file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy()
                        .to_lowercase()
                        .contains(&needle)
            })
            .enumerate()
            .map(|(index, path)| {
                if selected == Some(path) {
                    next = Some(index);
                }
                path.clone()
            })
            .collect::<Vec<_>>();
        self.selection =
            ListState::default().with_selected(next.or_else(|| (!entries.is_empty()).then_some(0)));
        self.entries = entries;
    }

    pub(super) fn append_filter(&mut self, text: &str) {
        if let Some(draft) = &mut self.draft {
            draft.extend(
                text.chars()
                    .filter(|ch| !ch.is_control())
                    .take(256usize.saturating_sub(draft.chars().count())),
            );
            self.apply_filter();
        }
    }

    pub(super) fn edit_filter(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc => {
                self.draft = None;
                self.apply_filter();
                if let Some(selection) = self.before_filter.take() {
                    self.selection = selection;
                }
                return;
            }
            KeyCode::Enter => {
                self.filter = self.draft.take().unwrap_or_default();
                self.before_filter = None;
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
                self.append_filter(ch.encode_utf8(&mut [0; 4]));
                return;
            }
            _ => return,
        }
        self.apply_filter();
    }

    pub(super) fn active_file(&self) -> Option<PathBuf> {
        self.entries
            .get(self.selection.selected()?)
            .filter(|path| path.is_file())
            .cloned()
    }

    pub(super) fn destination(&mut self, key: KeyCode) -> Option<(PathBuf, bool)> {
        match key {
            KeyCode::Up if !self.entries.is_empty() => self.selection.select_previous(),
            KeyCode::Down if !self.entries.is_empty() => self.selection.select_next(),
            KeyCode::Backspace => return Some((self.root.parent()?.to_owned(), self.hidden)),
            KeyCode::Char('a' | 'A') => return Some((self.root.clone(), !self.hidden)),
            KeyCode::Char('/') => {
                self.before_filter = Some(self.selection.clone());
                self.draft = Some(self.filter.clone());
            }
            KeyCode::Char('s' | 'S') => self.apply_sort(self.sort.next()),
            KeyCode::Enter => {
                return Some((
                    self.entries.get(self.selection.selected()?)?.clone(),
                    self.hidden,
                ));
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_and_filters_without_losing_the_selected_file() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        fs::write(root.join("a.log"), b"small")?;
        fs::write(root.join("b.txt"), b"a longer file")?;
        fs::write(root.join("c.LOG"), b"medium")?;
        let mut explorer = Explorer::open(root.to_owned(), false)?;
        explorer.selection.select(Some(1));
        explorer.apply_sort(Sort::Size);
        assert_eq!(explorer.active_file(), Some(root.join("b.txt")));
        assert_eq!(
            explorer.entries,
            [root.join("b.txt"), root.join("c.LOG"), root.join("a.log")]
        );

        explorer.destination(KeyCode::Char('/'));
        explorer.append_filter(".log");
        assert_eq!(explorer.entries, [root.join("c.LOG"), root.join("a.log")]);
        explorer.edit_filter(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        explorer.selection.select(Some(1));
        explorer.destination(KeyCode::Char('/'));
        explorer.append_filter("x");
        assert!(explorer.entries.is_empty());
        explorer.edit_filter(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert_eq!(explorer.entries, [root.join("c.LOG"), root.join("a.log")]);
        assert_eq!(explorer.active_file(), Some(root.join("a.log")));

        explorer.set_filter(String::new());
        explorer.apply_sort(Sort::Extension);
        assert_eq!(
            explorer.entries,
            [root.join("a.log"), root.join("c.LOG"), root.join("b.txt")]
        );
        Ok(())
    }
}
