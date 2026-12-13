//! Only coarse operation summaries are kept. Never persist output, paths or package names.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Serialize, Deserialize, Clone, Copy)]
pub enum Kind {
    Install,
    Remove,
    Update,
    Rollback,
    Download,
}
impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Install => "Installation",
            Self::Remove => "Retrait",
            Self::Update => "Mise à jour",
            Self::Rollback => "Retour arrière",
            Self::Download => "Téléchargement",
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Entry {
    timestamp: u64,
    kind: Kind,
    elapsed_ms: u64,
    success: Option<bool>,
    pid: u32,
}
#[derive(Serialize, Deserialize, Default)]
struct Log {
    entries: Vec<Entry>,
}
fn read(path: &Path) -> Result<Log> {
    match fs::symlink_metadata(path) {
        Ok(m) => {
            ensure!(m.is_file() && m.len() < 262144, "Historique invalide");
            Ok(toml::from_str(&fs::read_to_string(path)?)?)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Log::default()),
        Err(e) => Err(e.into()),
    }
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn change(f: impl FnOnce(&mut Log)) -> Result<()> {
    let path = crate::config::path()?.with_file_name("history.toml");
    let dir = path.parent().context("Dossier d’historique introuvable")?;
    fs::create_dir_all(dir)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("history.lock"))?;
    lock.lock()?;
    let mut log = read(&path)?;
    f(&mut log);
    log.entries.truncate(200);
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(toml::to_string(&log)?.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}
pub struct Session {
    start: Instant,
    timestamp: u64,
    pid: u32,
}
impl Session {
    pub fn begin(kind: Kind) -> Option<Self> {
        if std::env::var_os("SAYF_NO_HISTORY").is_some() {
            return None;
        }
        let timestamp = now();
        let pid = std::process::id();
        change(|log| {
            log.entries.insert(
                0,
                Entry {
                    timestamp,
                    kind,
                    pid,
                    success: None,
                    elapsed_ms: 0,
                },
            )
        })
        .ok()?;
        Some(Self {
            start: Instant::now(),
            timestamp,
            pid,
        })
    }
    pub fn finish(self, success: bool) {
        let _ =
            change(|log| {
                if let Some(row) = log.entries.iter_mut().find(|e| {
                    e.timestamp == self.timestamp && e.pid == self.pid && e.success.is_none()
                }) {
                    row.success = Some(success);
                    row.elapsed_ms = self.start.elapsed().as_millis() as u64;
                }
            });
    }
}
pub fn lines(limit: usize) -> Result<Vec<String>> {
    let log = read(&crate::config::path()?.with_file_name("history.toml"))?;
    Ok(log
        .entries
        .into_iter()
        .take(limit)
        .map(|row| {
            let secs = now().saturating_sub(row.timestamp);
            let age = match secs {
                0..=59 => format!("{secs} s"),
                60..=3599 => format!("{} min", secs / 60),
                3600..=86399 => format!("{} h", secs / 3600),
                _ => format!("{} j", secs / 86400),
            };
            let status = match row.success {
                Some(true) => "✓ Terminé",
                Some(false) => "✗ Échec",
                None => "… En cours ou interrompu",
            };
            format!(
                "{} · {status} · il y a {age} · {:.1} s",
                row.kind.label(),
                row.elapsed_ms as f64 / 1000.
            )
        })
        .collect())
}
