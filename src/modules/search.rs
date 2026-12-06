use crate::{
    config::Theme,
    terminal::{Ink, paint},
};
use anyhow::{Context, Result};
use ignore::{DirEntry, WalkBuilder, WalkState};
use regex::bytes::{Regex, RegexBuilder};
use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

pub struct Hit {
    pub path: PathBuf,
    pub line: Option<usize>,
    pub text: String,
}

impl Hit {
    pub fn display(&self) -> String {
        match self.line {
            Some(line) => format!("{}:{line}:{}", self.path.display(), self.text),
            None => self.path.display().to_string(),
        }
    }
}

pub fn find(
    pattern: &str,
    root: &Path,
    hidden: bool,
    ignore_case: bool,
    extension: Option<&str>,
    color: Option<Theme>,
    out: impl Write + Send,
) -> Result<()> {
    let out = Mutex::new(out);
    visit(
        pattern,
        root,
        hidden,
        ignore_case,
        extension,
        &|| false,
        |hit| {
            let mut out = out
                .lock()
                .map_err(|_| io::Error::other("Verrou de sortie"))?;
            if color.is_none() {
                return writeln!(out, "{}", hit.display());
            }
            let path = hit.path.to_string_lossy();
            let label = paint(path.escape_debug(), Ink::Accent, color);
            match hit.line {
                Some(line) => writeln!(out, "{label}:{line}:{}", hit.text.escape_debug()),
                None => writeln!(out, "{label}"),
            }
        },
    )
}

pub fn visit(
    pattern: &str,
    root: &Path,
    hidden: bool,
    ignore_case: bool,
    extension: Option<&str>,
    cancelled: &(dyn Fn() -> bool + Sync),
    emit: impl Fn(Hit) -> std::io::Result<()> + Sync,
) -> Result<()> {
    let pattern = RegexBuilder::new(pattern)
        .case_insensitive(ignore_case)
        .build()
        .context("Expression régulière invalide")?;
    let extension = extension
        .map(|value| value.trim().trim_start_matches('.'))
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);
    fs::symlink_metadata(root).with_context(|| format!("Impossible de lire {}", root.display()))?;
    let mut walk = WalkBuilder::new(root);
    walk.hidden(!hidden)
        .require_git(false)
        .filter_entry(|entry| entry.depth() == 0 || entry.file_name() != ".git");
    let workers = std::thread::available_parallelism().map_or(1, |count| count.get().min(8));
    let error = Mutex::new(None);
    walk.threads(workers).build_parallel().run(|| {
        Box::new(|entry| {
            if cancelled() {
                return WalkState::Quit;
            }
            let result = entry.map_err(anyhow::Error::from).and_then(|entry| {
                if let Some(extension) = &extension
                    && (!entry.file_type().is_some_and(|kind| kind.is_file())
                        || !entry.path().extension().is_some_and(|value| {
                            value.to_string_lossy().to_lowercase() == *extension
                        }))
                {
                    return Ok(());
                }
                search_entry(entry, &pattern, &emit, cancelled)
            });
            if let Err(failure) = result {
                error
                    .lock()
                    .expect("Verrou d’erreur")
                    .get_or_insert(failure);
                return WalkState::Quit;
            }
            WalkState::Continue
        })
    });
    error
        .into_inner()
        .expect("Verrou d’erreur")
        .map_or(Ok(()), Err)
}

fn search_entry(
    entry: DirEntry,
    pattern: &Regex,
    emit: &impl Fn(Hit) -> std::io::Result<()>,
    cancelled: &dyn Fn() -> bool,
) -> Result<()> {
    let path = entry.path();
    if pattern.is_match(entry.file_name().as_encoded_bytes()) {
        emit(Hit {
            path: path.to_owned(),
            line: None,
            text: String::new(),
        })?;
    }
    if entry.file_type().is_some_and(|kind| kind.is_file()) {
        search_file(pattern, path, emit, cancelled)
            .with_context(|| format!("Impossible de chercher dans {}", path.display()))?;
    }
    Ok(())
}

fn search_file(
    pattern: &Regex,
    path: &Path,
    emit: &impl Fn(Hit) -> std::io::Result<()>,
    cancelled: &dyn Fn() -> bool,
) -> Result<()> {
    let mut input = BufReader::new(File::open(path)?);
    if input.fill_buf()?.contains(&0) {
        return Ok(());
    }

    let mut line = Vec::new();
    let mut number = 1;
    while input.read_until(b'\n', &mut line)? != 0 {
        if cancelled() {
            return Ok(());
        }
        if line.contains(&0) {
            break;
        }
        let contents = line.strip_suffix(b"\n").unwrap_or(&line);
        let contents = contents.strip_suffix(b"\r").unwrap_or(contents);
        if pattern.is_match(contents) {
            emit(Hit {
                path: path.to_owned(),
                line: Some(number),
                text: String::from_utf8_lossy(contents).into_owned(),
            })?;
        }
        line.clear();
        number += 1;
    }
    Ok(())
}
