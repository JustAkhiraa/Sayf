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

#[derive(Default)]
pub struct Filters<'a> {
    pub hidden: bool,
    pub ignore_case: bool,
    pub extension: Option<&'a str>,
    pub names: bool,
    pub content: bool,
    pub depth: Option<usize>,
    pub exclude: Vec<String>,
    pub limit: Option<usize>,
    pub count: bool,
}
pub fn find(
    pattern: &str,
    root: &Path,
    filters: Filters<'_>,
    color: Option<Theme>,
    out: impl Write + Send,
) -> Result<()> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let out = Mutex::new(out);
    let seen = AtomicUsize::new(0);
    let limit = filters.limit.unwrap_or(usize::MAX);
    visit(
        pattern,
        root,
        &filters,
        &|| seen.load(Ordering::Relaxed) >= limit,
        |hit| {
            let mut out = out
                .lock()
                .map_err(|_| io::Error::other("Verrou de sortie"))?;
            if seen.load(Ordering::Relaxed) >= limit {
                return Ok(());
            }
            seen.fetch_add(1, Ordering::Relaxed);
            if filters.count {
                return Ok(());
            }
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
    )?;
    if filters.count {
        writeln!(
            out.into_inner()
                .map_err(|_| io::Error::other("Sortie indisponible"))?,
            "{}",
            seen.load(Ordering::Relaxed)
        )?;
    }
    Ok(())
}

pub fn visit(
    pattern: &str,
    root: &Path,
    filters: &Filters<'_>,
    cancelled: &(dyn Fn() -> bool + Sync),
    emit: impl Fn(Hit) -> std::io::Result<()> + Sync,
) -> Result<()> {
    let pattern = RegexBuilder::new(pattern)
        .case_insensitive(filters.ignore_case)
        .build()
        .context("Expression régulière invalide")?;
    let extension = filters
        .extension
        .map(|value| value.trim().trim_start_matches('.'))
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);
    fs::symlink_metadata(root).with_context(|| format!("Impossible de lire {}", root.display()))?;
    let mut walk = WalkBuilder::new(root);
    let mut glob = ignore::overrides::OverrideBuilder::new(root);
    for value in &filters.exclude {
        anyhow::ensure!(
            !value.is_empty() && !value.starts_with('!'),
            "Motif d’exclusion invalide"
        );
        glob.add(&format!("!{value}"))?;
    }
    walk.max_depth(filters.depth)
        .overrides(glob.build()?)
        .hidden(!filters.hidden)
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
                search_entry(entry, &pattern, &emit, cancelled, filters)
            });
            if let Err(failure) = result {
                error
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .get_or_insert(failure);
                return WalkState::Quit;
            }
            WalkState::Continue
        })
    });
    error
        .into_inner()
        .map_err(|_| io::Error::other("Recherche interrompue"))?
        .map_or(Ok(()), Err)
}

fn search_entry(
    entry: DirEntry,
    pattern: &Regex,
    emit: &impl Fn(Hit) -> std::io::Result<()>,
    cancelled: &dyn Fn() -> bool,
    filters: &Filters<'_>,
) -> Result<()> {
    let path = entry.path();
    if !filters.content && pattern.is_match(entry.file_name().as_encoded_bytes()) {
        emit(Hit {
            path: path.to_owned(),
            line: None,
            text: String::new(),
        })?;
    }
    if !filters.names && entry.file_type().is_some_and(|kind| kind.is_file()) {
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
