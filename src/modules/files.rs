use crate::{
    config::Theme,
    terminal::{Ink, paint},
};
use anyhow::{Context, Result};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs::{self, File, Metadata},
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::LazyLock,
};
use syntect::{easy::HighlightLines, highlighting::ThemeSet, parsing::SyntaxSet};

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

pub struct ListOptions {
    pub all: bool,
    pub detailed: bool,
    pub tree: bool,
    pub color: Option<Theme>,
}

pub fn list(path: &Path, options: ListOptions, mut out: impl Write) -> Result<()> {
    let metadata = fs::symlink_metadata(path)
        .with_context(|| format!("Impossible de lire {}", path.display()))?;
    let directory = if metadata.is_dir() {
        path
    } else {
        parent_directory(path)
    };
    let git = options
        .detailed
        .then(|| GitStatus::load(directory))
        .flatten();
    let listing = Listing { options, git };
    if !metadata.is_dir() || listing.options.tree {
        listing.show_entry(&mut out, path, &metadata, "")?;
    }
    if metadata.is_dir() {
        listing.show_directory(&mut out, path, "")?;
    }
    Ok(())
}

fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

pub fn directory_entries(path: &Path, all: bool) -> Result<Vec<PathBuf>> {
    let entries =
        fs::read_dir(path).with_context(|| format!("Impossible de lire {}", path.display()))?;
    let mut entries = entries.collect::<io::Result<Vec<_>>>()?;
    entries.retain(|entry| all || !entry.file_name().to_string_lossy().starts_with('.'));
    entries.sort_by_key(fs::DirEntry::file_name);
    Ok(entries.into_iter().map(|entry| entry.path()).collect())
}

struct Listing {
    options: ListOptions,
    git: Option<GitStatus>,
}

impl Listing {
    fn show_directory(&self, out: &mut impl Write, path: &Path, indent: &str) -> Result<()> {
        let mut entries = directory_entries(path, self.options.all)?
            .into_iter()
            .peekable();
        while let Some(path) = entries.next() {
            let metadata = fs::symlink_metadata(&path)
                .with_context(|| format!("Impossible de lire {}", path.display()))?;
            if self.options.tree {
                let last = entries.peek().is_none();
                let branch = if last { "└── " } else { "├── " };
                self.show_entry(out, &path, &metadata, &format!("{indent}{branch}"))?;
                if metadata.is_dir() {
                    let child_indent = if last { "    " } else { "│   " };
                    self.show_directory(out, &path, &format!("{indent}{child_indent}"))?;
                }
            } else {
                self.show_entry(out, &path, &metadata, "")?;
            }
        }
        Ok(())
    }

    fn show_entry(
        &self,
        out: &mut impl Write,
        path: &Path,
        metadata: &Metadata,
        prefix: &str,
    ) -> Result<()> {
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        if self.options.detailed {
            let symbol = entry_icon(path, metadata);
            let mode = permissions(metadata);
            let size = if metadata.is_dir() || metadata.is_symlink() {
                String::from("—")
            } else {
                display_size(metadata.len())
            };
            let status = self
                .git
                .as_ref()
                .map_or([b' '; 2], |git| git.status(path, metadata.is_dir()));
            let label = name.escape_debug();
            let directory_color = metadata.is_dir().then_some(self.options.color).flatten();
            writeln!(
                out,
                "{prefix}{} {mode:>9} {size:>12}  {}{}  {}",
                paint(symbol, Ink::Accent, self.options.color),
                status[0] as char,
                status[1] as char,
                paint(label, Ink::Accent, directory_color)
            )?;
        } else if self.options.tree {
            writeln!(out, "{prefix}{}", name.escape_debug())?;
        } else {
            writeln!(out, "{name}")?;
        }
        Ok(())
    }
}

fn entry_icon(path: &Path, metadata: &Metadata) -> &'static str {
    if metadata.is_dir() {
        return "▸";
    }
    if metadata.is_symlink() {
        return "↗";
    }
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png" | "jpg" | "jpeg" | "gif" | "svg" | "webp") => "▧",
        Some("zip" | "tar" | "gz" | "7z" | "xz") => "▣",
        Some("rs" | "py" | "js" | "ts" | "sh" | "ps1") => "⌘",
        Some("txt" | "md" | "pdf" | "docx" | "odt") => "≡",
        _ => "·",
    }
}

#[cfg(unix)]
fn permissions(metadata: &Metadata) -> String {
    use std::os::unix::fs::PermissionsExt;
    let mode = metadata.permissions().mode();
    let mut display = String::with_capacity(9);
    for (shift, special) in [(6, 0o4000), (3, 0o2000), (0, 0o1000)] {
        let bits = (mode >> shift) & 7;
        display.push(if bits & 4 != 0 { 'r' } else { '-' });
        display.push(if bits & 2 != 0 { 'w' } else { '-' });
        display.push(match (bits & 1 != 0, mode & special != 0, shift == 0) {
            (true, false, _) => 'x',
            (false, false, _) => '-',
            (true, true, true) => 't',
            (false, true, true) => 'T',
            (true, true, false) => 's',
            (false, true, false) => 'S',
        });
    }
    display
}

#[cfg(not(unix))]
fn permissions(metadata: &Metadata) -> &'static str {
    if metadata.permissions().readonly() {
        "lecture"
    } else {
        "écriture"
    }
}

struct GitStatus {
    root: PathBuf,
    entries: BTreeMap<PathBuf, [u8; 2]>,
}

impl GitStatus {
    fn load(directory: &Path) -> Option<Self> {
        let run = |args: &[&str]| {
            Command::new("git")
                .arg("-C")
                .arg(directory)
                .args(args)
                .env("GIT_OPTIONAL_LOCKS", "0")
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .ok()
        };
        let root = run(&["rev-parse", "--show-toplevel"])?;
        if !root.status.success() {
            return None;
        }
        let bytes = root.stdout.strip_suffix(b"\n").unwrap_or(&root.stdout);
        let bytes = bytes.strip_suffix(b"\r").unwrap_or(bytes);
        let root = fs::canonicalize(PathBuf::from(native_string(bytes))).ok()?;
        let output = run(&["status", "--porcelain=v1", "-z", "--untracked-files=normal"])?;
        if !output.status.success() {
            return None;
        }
        let entries = parse_status(&output.stdout);
        Some(Self { root, entries })
    }

    fn status(&self, path: &Path, directory: bool) -> [u8; 2] {
        // Resolve the parent only: canonicalizing a symlink would inspect its target's status.
        let absolute = if let Some(name) = path.file_name() {
            fs::canonicalize(parent_directory(path)).map(|parent| parent.join(name))
        } else {
            fs::canonicalize(path)
        };
        let Ok(absolute) = absolute else {
            return [b' '; 2];
        };
        let Ok(relative) = absolute.strip_prefix(&self.root) else {
            return [b' '; 2];
        };
        if let Some(status) = self.entries.get(relative) {
            return *status;
        }
        let mut status = [b' '; 2];
        if directory {
            for (_, child) in self.entries.iter().filter(|(p, _)| p.starts_with(relative)) {
                for i in 0..2 {
                    if child[i] != b' ' {
                        status[i] = if status[i] == b' ' || status[i] == child[i] {
                            child[i]
                        } else {
                            b'*'
                        };
                    }
                }
            }
        }
        status
    }
}

fn parse_status(bytes: &[u8]) -> BTreeMap<PathBuf, [u8; 2]> {
    let mut entries = BTreeMap::new();
    let mut fields = bytes.split(|byte| *byte == 0);
    while let Some(record) = fields.next() {
        if record.len() < 4 {
            continue;
        }
        let status = [record[0], record[1]];
        entries.insert(PathBuf::from(native_string(&record[3..])), status);
        if status.iter().any(|byte| matches!(byte, b'R' | b'C')) {
            // With -z, the destination comes first, then the original path.
            if let Some(original) = fields.next() {
                entries.insert(PathBuf::from(native_string(original)), *b"D ");
            }
        }
    }
    entries
}

#[cfg(unix)]
fn native_string(bytes: &[u8]) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(bytes.to_vec())
}

#[cfg(not(unix))]
fn native_string(bytes: &[u8]) -> OsString {
    String::from_utf8_lossy(bytes).into_owned().into()
}

fn display_size(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} o");
    }
    crate::modules::sys::size(bytes)
}

#[derive(Default)]
struct LineChanges {
    modified: BTreeMap<usize, char>,
    deleted: std::collections::BTreeSet<usize>,
}

pub fn working_diff(path: &Path, zero_context: bool) -> Result<String> {
    let name = path.file_name().context("Nom de fichier manquant")?;
    let output = Command::new("git")
        .arg("-C")
        .arg(parent_directory(path))
        .args([
            "--literal-pathspecs",
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--no-renames",
            "--no-indent-heuristic",
            "--no-function-context",
            if zero_context { "-U0" } else { "-U3" },
            "HEAD",
            "--",
        ])
        .arg(name)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::null())
        .output()
        .context("Impossible de lancer Git")?;
    anyhow::ensure!(
        output.status.success(),
        "Diff Git indisponible : {}",
        String::from_utf8_lossy(&output.stderr).trim(),
    );
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

impl LineChanges {
    fn load(path: &Path) -> Self {
        let Ok(diff) = working_diff(path, true) else {
            return Self::default();
        };
        let mut changes = Self::default();
        for line in diff.lines() {
            let Some(ranges) = line
                .strip_prefix("@@ ")
                .and_then(|line| line.split_once(" @@"))
            else {
                continue;
            };
            let Some((old, new)) = ranges.0.split_once(" +") else {
                continue;
            };
            let (Some((_, removed)), Some((start, added))) =
                (parse_range(old.trim_start_matches('-')), parse_range(new))
            else {
                continue;
            };
            for offset in 0..added {
                changes
                    .modified
                    .insert(start + offset, if offset < removed { '~' } else { '+' });
            }
            if removed > added {
                let anchor = if added == 0 {
                    start.max(1)
                } else {
                    start + added - 1
                };
                changes.deleted.insert(anchor);
            }
        }
        changes
    }

    fn write_margin(&self, out: &mut impl Write, number: usize) -> io::Result<()> {
        if !self.modified.is_empty() || !self.deleted.is_empty() {
            let marker = self.modified.get(&number).copied().unwrap_or(' ');
            let deletion = if self.deleted.contains(&number) {
                '-'
            } else {
                ' '
            };
            write!(out, "{marker}{deletion} ")?;
        }
        write!(out, "{number:>5} │ ")
    }

    fn finish(&self, out: &mut impl Write, next_line: usize) -> io::Result<()> {
        if next_line == 1 && self.deleted.contains(&1) {
            writeln!(out, " -      │ Toutes les lignes ont été supprimées")?;
        }
        Ok(())
    }
}

fn parse_range(range: &str) -> Option<(usize, usize)> {
    let (start, count) = range.split_once(',').unwrap_or((range, "1"));
    Some((start.parse().ok()?, count.parse().ok()?))
}

pub fn read(
    path: &Path,
    numbered: bool,
    color: bool,
    git: bool,
    theme: Theme,
    mut out: impl Write,
) -> Result<()> {
    let file =
        File::open(path).with_context(|| format!("Impossible d’ouvrir {}", path.display()))?;
    let mut input = BufReader::new(file);
    if !numbered && !color {
        io::copy(&mut input, &mut out)?;
        return Ok(());
    }
    let changes = if git {
        LineChanges::load(path)
    } else {
        LineChanges::default()
    };
    if color && theme.allows_color() {
        return highlight(path, input, numbered, theme, &changes, out);
    }
    numbered_lines(input, 1, &changes, &|| false, out).map(|_| ())
}

pub fn read_at(
    path: &Path,
    matched_line: Option<usize>,
    cancelled: &dyn Fn() -> bool,
    out: impl Write,
) -> Result<()> {
    let mut reader = BufReader::new(
        File::open(path).with_context(|| format!("Impossible d’ouvrir {}", path.display()))?,
    );
    let start = matched_line.map_or(1, |line| line.saturating_sub(3).max(1));
    for _ in 1..start {
        if cancelled() {
            return Ok(());
        }
        if reader.skip_until(b'\n')? == 0 {
            anyhow::bail!("Cette ligne n’existe plus dans le fichier.");
        }
    }
    let changes = LineChanges::load(path);
    let target = matched_line.unwrap_or(start);
    let mut out = out;
    // Keep preceding lines from consuming the preview before the match is reached.
    for number in start..target {
        if cancelled() {
            return Ok(());
        }
        let mut prefix = Vec::new();
        let length = (&mut reader).take(1024).read_until(b'\n', &mut prefix)?;
        anyhow::ensure!(length != 0, "Cette ligne n’existe plus dans le fichier.");
        changes.write_margin(&mut out, number)?;
        out.write_all(display_text(&String::from_utf8_lossy(&prefix)).as_bytes())?;
        if !prefix.ends_with(b"\n") {
            if length == 1024 && reader.skip_until(b'\n')? > 1 {
                out.write_all("…".as_bytes())?;
            }
            out.write_all(b"\n")?;
        }
    }
    let next = numbered_lines(reader, target, &changes, cancelled, out)?;
    anyhow::ensure!(
        cancelled() || matched_line.is_none_or(|line| line < next),
        "Cette ligne n’existe plus dans le fichier."
    );
    Ok(())
}

fn numbered_lines(
    mut input: impl BufRead,
    mut number: usize,
    changes: &LineChanges,
    cancelled: &dyn Fn() -> bool,
    mut out: impl Write,
) -> Result<usize> {
    let mut line = Vec::new();
    while !cancelled() && input.read_until(b'\n', &mut line)? != 0 {
        changes.write_margin(&mut out, number)?;
        out.write_all(display_text(&String::from_utf8_lossy(&line)).as_bytes())?;
        line.clear();
        number += 1;
    }
    changes.finish(&mut out, number)?;
    Ok(number)
}

fn display_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .flat_map(|ch| {
            if ch.is_control() && !matches!(ch, '\n' | '\t') {
                ch.escape_default().collect::<Vec<_>>()
            } else {
                vec![ch]
            }
        })
        .collect()
}

fn highlight(
    path: &Path,
    mut input: impl BufRead,
    numbered: bool,
    theme: Theme,
    changes: &LineChanges,
    mut out: impl Write,
) -> Result<()> {
    let syntaxes = &*SYNTAXES;
    let themes = &*THEMES;
    let name = match theme {
        Theme::Obsidian | Theme::Contrast | Theme::Mono => "base16-ocean.dark",
        Theme::Parchment => "InspiredGitHub",
    };
    let theme = themes
        .themes
        .get(name)
        .context("Thème de coloration introuvable")?;
    let syntax = syntaxes
        .find_syntax_for_file(path)?
        .unwrap_or_else(|| syntaxes.find_syntax_plain_text());
    let mut highlighter = HighlightLines::new(syntax, theme);
    let truecolor = std::env::var("COLORTERM")
        .is_ok_and(|value| matches!(value.as_str(), "truecolor" | "24bit"));
    let mut line = Vec::new();
    let mut number = 1;
    while input.read_until(b'\n', &mut line)? != 0 {
        if numbered {
            changes.write_margin(&mut out, number)?;
        }
        let text = String::from_utf8_lossy(&line);
        let text = display_text(&text);
        for (style, text) in highlighter.highlight_line(&text, syntaxes)? {
            let c = style.foreground;
            if truecolor {
                write!(out, "\x1b[38;2;{};{};{}m{text}", c.r, c.g, c.b)?;
            } else {
                let index = 16
                    + 36 * (u16::from(c.r) * 5 / 255)
                    + 6 * (u16::from(c.g) * 5 / 255)
                    + u16::from(c.b) * 5 / 255;
                write!(out, "\x1b[38;5;{index}m{text}")?;
            }
        }
        write!(out, "\x1b[0m")?;
        line.clear();
        number += 1;
    }
    changes.finish(&mut out, number)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_excerpt_keeps_line_numbers_and_limits_long_context() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("notes.txt");
        fs::write(
            &path,
            format!("first\n{}\nbefore\nneedle\nafter\n", "x".repeat(4096)),
        )?;
        let mut output = Vec::new();
        read_at(&path, Some(4), &|| false, &mut output)?;
        let text = String::from_utf8(output)?;
        assert!(text.contains("…\n    3 │ before\n    4 │ needle\n    5 │ after"));
        assert!(text.len() < 1300);
        assert!(read_at(&path, Some(6), &|| false, io::sink()).is_err());
        Ok(())
    }

    #[test]
    fn git_records_preserve_names_and_consume_rename_sources() {
        let records = parse_status(b" M name with space\0R  new\0old\0?? folder/\0");
        assert_eq!(records.get(Path::new("name with space")), Some(b" M"));
        assert_eq!(records.get(Path::new("new")), Some(b"R "));
        assert_eq!(records.get(Path::new("old")), Some(b"D "));
        assert_eq!(records.get(Path::new("folder")), Some(b"??"));
    }
}
