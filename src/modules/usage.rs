//! Sum apparent file lengths by first-level entry. Never follow symlinks.
use crate::modules::sys::{percent, size};
use anyhow::{Result, ensure};
use std::{
    collections::BTreeMap,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
pub struct Usage {
    pub allocated: bool,
    pub entries: Vec<(PathBuf, u64)>,
    pub total: u64,
    pub skipped: u64,
}
impl Usage {
    pub fn scan(root: &Path, stop: &AtomicBool) -> Result<Self> {
        Self::measure(root, stop, false)
    }
    pub fn measure(root: &Path, stop: &AtomicBool, allocated: bool) -> Result<Self> {
        ensure!(
            !allocated || cfg!(unix),
            "Les blocs alloués nécessitent Unix"
        );
        #[cfg(unix)]
        let links = Mutex::new(BTreeMap::<(u64, u64), (PathBuf, u64)>::new());
        ensure!(root.is_dir(), "Le chemin doit être un dossier accessible.");

        let all = Mutex::new(BTreeMap::<PathBuf, u64>::new());
        let mut builder = ignore::WalkBuilder::new(root);
        builder
            .standard_filters(false)
            .follow_links(false)
            .threads(4);
        builder.build_parallel().run(|| {
            #[cfg(unix)]
            let links = &links;
            let mut local = Batch {
                all: &all,
                values: BTreeMap::new(),
            };
            Box::new(move |result| {
                use ignore::WalkState::*;
                if stop.load(Ordering::Relaxed) {
                    return Quit;
                }
                let Ok(entry) = result else {
                    local.skip();
                    return Continue;
                };
                if entry.depth() == 0 || entry.path_is_symlink() {
                    return Continue;
                }
                let path = entry.path();
                let Ok(rel) = path.strip_prefix(root) else {
                    return Continue;
                };
                let Some(first) = rel.components().next() else {
                    return Continue;
                };
                let Ok(meta) = entry.metadata() else {
                    local.skip();
                    return Continue;
                };
                if meta.is_file() || meta.is_dir() {
                    let key = root.join(first.as_os_str());
                    #[cfg(unix)]
                    if allocated {
                        use std::os::unix::fs::MetadataExt;
                        let n = meta.blocks().saturating_mul(512);
                        if meta.is_file() && meta.nlink() > 1 {
                            let mut seen = links
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            let entry = seen
                                .entry((meta.dev(), meta.ino()))
                                .or_insert_with(|| (key.clone(), n));
                            if key < entry.0 {
                                entry.0 = key;
                            }
                        } else {
                            local.add(key, n);
                        }
                        return Continue;
                    }
                    local.add(key, if meta.is_file() { meta.len() } else { 0 });
                }
                Continue
            })
        });
        let mut values = all
            .into_inner()
            .map_err(|_| anyhow::anyhow!("Analyse interrompue"))?;
        #[cfg(unix)]
        for (_, (key, n)) in links
            .into_inner()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
        {
            let v = values.entry(key).or_default();
            *v = v.saturating_add(n);
        }
        let errors = values.remove(Path::new("")).unwrap_or_default();

        let total = values.values().copied().fold(0u64, u64::saturating_add);
        let mut entries: Vec<_> = values.into_iter().collect();
        entries.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        Ok(Self {
            allocated,
            entries,
            total,
            skipped: errors,
        })
    }
    pub fn write(&self, out: &mut impl Write) -> Result<()> {
        writeln!(
            out,
            "{} · {} · {} entrées · {} erreurs",
            if self.allocated {
                "Blocs alloués"
            } else {
                "Taille logique"
            },
            size(self.total),
            self.entries.len(),
            self.skipped
        )?;
        for (path, n) in &self.entries {
            writeln!(
                out,
                "{:>10}  {:>3} %  {}",
                size(*n),
                percent(*n, self.total),
                path.display().to_string().escape_debug()
            )?;
        }
        Ok(())
    }
}
struct Batch<'a> {
    all: &'a Mutex<BTreeMap<PathBuf, u64>>,
    values: BTreeMap<PathBuf, u64>,
}
impl Batch<'_> {
    fn skip(&mut self) {
        self.add(PathBuf::new(), 1);
    }
    fn add(&mut self, path: PathBuf, size: u64) {
        let n = self.values.entry(path).or_default();
        *n = n.saturating_add(size);
    }
}
impl Drop for Batch<'_> {
    fn drop(&mut self) {
        if let Ok(mut map) = self.all.lock() {
            for (p, n) in std::mem::take(&mut self.values) {
                let v = map.entry(p).or_default();
                *v = v.saturating_add(n)
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sums_hidden_files_without_following_links() -> Result<()> {
        let d = tempfile::tempdir()?;
        let dir = d.path().join("child");
        std::fs::create_dir(&dir)?;
        std::fs::write(dir.join(".a"), "abcd")?;
        std::fs::write(d.path().join("b"), "a")?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(d.path(), dir.join("loop"))?;
        let stats = Usage::scan(d.path(), &AtomicBool::new(false))?;
        assert_eq!(stats.total, 5);
        assert_eq!(stats.entries[0], (dir, 4));
        Ok(())
    }
}
