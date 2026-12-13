//! Download named packages without installation or elevation. APT still
//! determines the candidate. A mirror is only usable for the same SHA-256.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};

#[derive(Debug)]
struct FileSpec {
    uri: String,
    name: String,
    size: u64,
    digest: String,
}

fn parse(line: &str) -> Result<FileSpec> {
    let parts = line.split_ascii_whitespace().collect::<Vec<_>>();
    let [url, name, size, digest] = parts.as_slice() else {
        bail!("Métadonnées APT incomplètes")
    };
    let uri = url
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .context("Lien APT invalide")?;
    let path = uri.split_once(':').context("Source APT invalide")?.1;
    ensure!(
        !uri.contains(['@', '?', '#', '\\'])
            && !path.contains("..")
            && name.ends_with(".deb")
            && !name.starts_with(['.', '-'])
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.+:~%".contains(&c)),
        "Nom ou source APT invalide"
    );
    let digest = digest
        .split_once(':')
        .filter(|(algo, _)| algo.eq_ignore_ascii_case("sha256"))
        .map(|(_, sum)| sum)
        .context("SHA-256 absent des index APT")?;
    ensure!(
        digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
        "SHA-256 incorrect"
    );
    Ok(FileSpec {
        uri: uri.into(),
        name: name.to_string(),
        size: size.parse()?,
        digest: digest.to_ascii_lowercase(),
    })
}

fn urls(uri: &str) -> Vec<String> {
    let Some((base, file)) = uri.split_once("/pool/") else {
        return vec![uri.into()];
    };
    let host = base.split_once("://").map_or("", |(_, host)| host);
    // Keep private repositories, security archives and PPAs on their own host.
    let sites: &[&str] = match host {
        "deb.debian.org/debian" | "ftp.debian.org/debian" | "ftp.fr.debian.org/debian" => &[
            "deb.debian.org/debian",
            "ftp.fr.debian.org/debian",
            "ftp.debian.org/debian",
        ],
        "archive.ubuntu.com/ubuntu"
        | "fr.archive.ubuntu.com/ubuntu"
        | "us.archive.ubuntu.com/ubuntu" => &[
            "archive.ubuntu.com/ubuntu",
            "fr.archive.ubuntu.com/ubuntu",
            "us.archive.ubuntu.com/ubuntu",
        ],
        _ => return vec![uri.into()],
    };
    sites
        .iter()
        .map(|host| format!("https://{host}/pool/{file}"))
        .collect()
}
fn curl() -> Command {
    let mut c = Command::new("curl");
    c.args([
        "-q",
        "--globoff",
        "--proto",
        "=https,http",
        "--proto-redir",
        "=https",
        "-fsL",
        "--connect-timeout",
        "5",
    ])
    .stdin(Stdio::null())
    .stderr(Stdio::null())
    .stdout(Stdio::null());
    c
}
fn candidates(file: &FileSpec, probe: bool) -> Vec<String> {
    if !probe {
        return vec![file.uri.clone()];
    }
    let urls = urls(&file.uri);
    if urls.len() < 2 {
        return urls;
    }
    let mut ordered = std::thread::scope(|s| {
        let probes = urls
            .into_iter()
            .map(|url| {
                s.spawn(move || {
                    let start = Instant::now();
                    let ok = curl()
                        .args(["--head", "--max-time", "6", "--url", &url])
                        .status()
                        .is_ok_and(|s| s.success());
                    (!ok, start.elapsed(), url)
                })
            })
            .collect::<Vec<_>>();
        probes
            .into_iter()
            .filter_map(|p| p.join().ok())
            .collect::<Vec<_>>()
    });
    ordered.sort();
    ordered.into_iter().map(|(_, _, url)| url).collect()
}
fn valid(path: &Path, file: &FileSpec) -> Result<bool> {
    let m = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    ensure!(m.is_file(), "Fichier de cache non ordinaire");
    if m.len() != file.size {
        return Ok(false);
    }
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()) == file.digest)
}
fn native(apt: &Path, file: &FileSpec, dir: &Path) -> Result<()> {
    // APT alone interprets mirror+file, local or other source transports.
    let dest = dir.join(&file.name);
    if valid(&dest, file)? {
        return Ok(());
    }
    ensure!(
        !dest.try_exists()?,
        "Archive existante différente · {}",
        file.name
    );
    let name = file
        .name
        .split_once('_')
        .context("Nom de paquet APT inconnu")?
        .0;
    ensure!(
        name.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b)),
        "Nom de paquet invalide"
    );
    let temp = tempfile::tempdir_in(dir)?;
    let op = Command::new(apt)
        .current_dir(temp.path())
        .args(["-o", "Acquire::Retries=3", "download", "--", name])
        .stdin(Stdio::null())
        .output()?;
    ensure!(op.status.success(), "APT ne peut pas télécharger {name}");
    let archive = temp.path().join(&file.name);
    ensure!(valid(&archive, file)?, "Archive APT inattendue · {name}");
    fs::hard_link(archive, dest)?;
    Ok(())
}
fn one(file: &FileSpec, dir: &Path, probe: bool) -> Result<()> {
    let dest = dir.join(&file.name);
    let part = dir.join(format!(".{}.part", file.digest));
    if valid(&dest, file)? {
        return Ok(());
    }
    ensure!(
        !dest.try_exists()?,
        "Archive existante différente · {}",
        file.name
    );
    if !valid(&part, file)? {
        for url in candidates(file, probe) {
            for attempt in 0..2 {
                let meta = fs::symlink_metadata(&part).ok();
                if let Some(m) = meta {
                    ensure!(m.is_file(), "Cache non ordinaire");
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::MetadataExt;
                        ensure!(m.nlink() == 1, "Fichier de reprise partagé");
                    }
                    if m.len() >= file.size || attempt > 0 {
                        fs::remove_file(&part)?;
                    }
                }
                let done = curl()
                    .args([
                        "--max-time",
                        "600",
                        "--retry",
                        "2",
                        "--max-filesize",
                        &file.size.to_string(),
                        "--continue-at",
                        "-",
                        "--output",
                    ])
                    .arg(&part)
                    .args(["--url", &url])
                    .status()?;
                if valid(&part, file)? {
                    break;
                }
                // Keep partial bytes after a network outage. Restart only for
                // a server refusing ranges or a corrupt full transfer.
                if !done.success() && !matches!(done.code(), Some(33 | 36)) {
                    break;
                }
            }
            if valid(&part, file)? {
                break;
            }
        }
    }
    ensure!(
        valid(&part, file)?,
        "Téléchargement interrompu ou SHA-256 incorrect · {} · relancez sf fetch",
        file.name
    );
    fs::hard_link(&part, &dest)?;
    fs::remove_file(&part)?;
    Ok(())
}

// Workers share partial files keyed by digest. Reserve both names and
// digests before touching the destination, even for non-adjacent entries.
fn unique_archives(mut files: Vec<FileSpec>) -> Result<Vec<FileSpec>> {
    ensure!(!files.is_empty(), "Aucune archive à télécharger");
    files.sort_by(|a, b| a.name.cmp(&b.name));
    files.dedup_by(|a, b| a.name == b.name && a.digest == b.digest && a.size == b.size);
    let mut digests = std::collections::BTreeSet::new();
    ensure!(
        files.windows(2).all(|s| s[0].name != s[1].name)
            && files.iter().all(|f| digests.insert(&f.digest)),
        "Archives APT en conflit"
    );
    Ok(files)
}

pub fn run(host: &Host, packages: &[String], dir: &Path, fast: bool, dry: bool) -> Result<()> {
    ensure!(
        host.platform == Platform::Debian,
        "sf fetch requiert un système Debian ou Ubuntu"
    );
    let apt = host.tool("apt-get").context("APT introuvable")?;
    ensure!(
        !packages.is_empty()
            && packages.len() <= 100
            && packages
                .iter()
                .all(|name| name.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && !name.ends_with('-')
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".+:-".contains(&b))),
        "Noms de paquets Debian requis, 100 au maximum"
    );
    println!(
        "Téléchargement seul · {} · {}",
        packages.join(", "),
        dir.display().to_string().escape_debug()
    );
    if dry {
        return Ok(());
    }
    let result = Command::new(apt)
        .args([
            "--print-uris",
            "-o",
            "Acquire::ForceHash=sha256",
            "download",
            "--",
        ])
        .args(packages)
        .env("LC_ALL", "C")
        .output()?;
    ensure!(
        result.status.success(),
        "APT ne trouve pas tous les paquets. Vérifiez les noms et les index."
    );
    let files = String::from_utf8_lossy(&result.stdout)
        .lines()
        .filter(|s| s.starts_with('\''))
        .map(parse)
        .collect::<Result<Vec<_>>>()?;
    let files = unique_archives(files)?;
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = fs::symlink_metadata(dir)?;
        ensure!(
            meta.is_dir() && meta.mode() & 0o022 == 0,
            "Choisissez un dossier privé, accessible en écriture uniquement par votre compte."
        );
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".sayf-fetch.lock"))?;
    lock.try_lock().context("Téléchargement déjà en cours")?;
    let progress = Mutex::new((0usize, 0u64, Vec::new()));
    let cursor = AtomicUsize::new(0);
    let size = files.iter().map(|f| f.size).fold(0u64, u64::saturating_add);
    std::thread::scope(|s| {
        for _ in 0..files.len().min(4) {
            s.spawn(|| {
                while let Some(file) = files.get(cursor.fetch_add(1, Ordering::Relaxed)) {
                    let result =
                        if file.uri.starts_with("https://") || file.uri.starts_with("http://") {
                            one(file, dir, fast)
                        } else {
                            native(apt, file, dir)
                        };
                    let mut p = progress
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if let Err(e) = result {
                        p.2.push(format!("{e:#}"));
                        continue;
                    }
                    p.0 += 1;
                    p.1 = p.1.saturating_add(file.size);
                    let pct = crate::modules::sys::percent(p.1, size);
                    println!(
                        "✓ {:>3}%  {}  {}/{} · {}",
                        pct,
                        report::bar(pct as usize, 100),
                        p.0,
                        files.len(),
                        file.name
                    );
                }
            });
        }
    });
    let (_, _, errors) = progress
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    ensure!(errors.is_empty(), "{}", errors.join("\n"));
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parallel_workers_never_share_partial_files() -> Result<()> {
        let archive = |name: &str, data: &[u8]| {
            parse(&format!(
                "'https://example.org/{name}.deb' {name}.deb {} SHA256:{:x}",
                data.len(),
                Sha256::digest(data)
            ))
        };
        assert_eq!(
            unique_archives(vec![archive("a", b"x")?, archive("a", b"x")?])?.len(),
            1
        );
        assert!(unique_archives(vec![archive("a", b"x")?, archive("a", b"y")?]).is_err());
        assert!(
            unique_archives(vec![
                archive("a", b"x")?,
                archive("b", b"y")?,
                archive("c", b"x")?,
            ])
            .is_err()
        );
        Ok(())
    }
    #[test]
    fn protected_downloads() -> Result<()> {
        let digest = format!("{:x}", Sha256::digest(b"abc"));
        let f = parse(&format!(
            "'https://deb.debian.org/debian/pool/a/abc.deb' abc.deb 3 SHA256:{digest}"
        ))?;
        assert_eq!(urls(&f.uri).len(), 3);
        assert_eq!(urls("https://internal.invalid/pool/private").len(), 1);
        assert!(
            parse(&format!(
                "'https://example.org/a.deb' ../a.deb 1 SHA256:{digest}"
            ))
            .is_err()
        );
        let dir = tempfile::tempdir()?;
        fs::write(dir.path().join(format!(".{digest}.part")), b"abc")?;
        one(&f, dir.path(), false)?;
        assert_eq!(fs::read(dir.path().join("abc.deb"))?, b"abc");
        fs::write(dir.path().join("abc.deb"), b"xxx")?;
        assert!(one(&f, dir.path(), false).is_err());
        Ok(())
    }
}
