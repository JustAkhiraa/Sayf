use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
const MAX: usize = 2 * 1024 * 1024;

pub struct Document {
    pub path: PathBuf,
    original: Option<String>,
    pub text: String,
    crlf: bool,
}
fn read(path: &Path) -> Result<Option<String>> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    ensure!(
        meta.is_file(),
        "Seuls les fichiers ordinaires peuvent être modifiés."
    );
    ensure!(meta.len() <= MAX as u64, "Fichier supérieur à 2 Mio.");
    let mut text = String::new();
    fs::File::open(path)?
        .take(MAX as u64 + 1)
        .read_to_string(&mut text)
        .context("Fichier UTF-8 requis")?;
    ensure!(
        text.len() <= MAX && !text.contains('\0'),
        "Fichier trop grand ou binaire."
    );
    Ok(Some(text))
}
impl Document {
    pub fn open(path: PathBuf) -> Result<Self> {
        let original = read(&path)?;
        let src = original.as_deref().unwrap_or_default();
        let crlf = src.contains("\r\n");
        let text = src.replace("\r\n", "\n");
        ensure!(
            !text.contains('\r') && (!crlf || text.replace('\n', "\r\n") == src),
            "Fins de lignes mélangées. Ouverture en lecture seule avec sf c."
        );
        Ok(Self {
            path,
            original,
            text,
            crlf,
        })
    }
    fn raw(&self) -> String {
        if self.crlf {
            self.text.replace('\n', "\r\n")
        } else {
            self.text.clone()
        }
    }
    pub fn dirty(&self) -> bool {
        self.original.as_deref().unwrap_or_default() != self.raw()
    }
    pub fn save(&mut self) -> Result<()> {
        let text = self.raw();
        ensure!(text.len() <= MAX, "La taille maximale est de 2 Mio.");
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
        tmp.write_all(text.as_bytes())?;
        if self.original.is_some() {
            let meta = fs::symlink_metadata(&self.path)?;
            ensure!(!meta.permissions().readonly(), "Fichier en lecture seule.");
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(
                    meta.nlink() == 1
                        && meta.uid() == tmp.as_file().metadata()?.uid()
                        && meta.mode() & 0o7000 == 0,
                    "Fichier protégé, propriétaire différent ou liens multiples."
                );
            }
            fs::OpenOptions::new().write(true).open(&self.path)?;
            tmp.as_file().set_permissions(meta.permissions())?;
        }
        tmp.as_file().sync_all()?;
        ensure!(
            read(&self.path)? == self.original,
            "Fichier modifié ailleurs. Enregistrement annulé."
        );
        if self.original.is_none() {
            tmp.persist_noclobber(&self.path)?;
        } else {
            tmp.persist(&self.path)?;
        }
        self.original = Some(text);
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn conflict_and_line_endings() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let p = tmp.path().join("f");
        fs::write(&p, "été\r\n")?;
        let mut d = Document::open(p.clone())?;
        d.text.push_str("abc\n");
        d.save()?;
        assert_eq!(fs::read_to_string(&p)?, "été\r\nabc\r\n");
        fs::write(&p, "ailleurs")?;
        assert!(d.save().is_err());
        assert_eq!(fs::read_to_string(&p)?, "ailleurs");
        Ok(())
    }
}
