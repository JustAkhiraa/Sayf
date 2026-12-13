use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    process::{Command, Stdio},
    time::Duration,
};

pub fn included() -> bool {
    env::var_os("SAYF_NO_UPDATE").is_none()
        && env::current_exe().is_ok_and(|path| path.with_file_name(".sayf-managed").is_file())
}
pub fn update(background: bool) -> Result<()> {
    let exe = env::current_exe()?;
    let dir = exe.parent().context("Dossier Sayf introuvable")?;
    let marker = dir.join(".sayf-managed");
    if !marker.is_file() {
        if background {
            return Ok(());
        }
        anyhow::bail!(
            "Installation externe. Avec Homebrew, lancez brew upgrade justakhiraa/sayf/sayf. Sinon, utilisez l’installateur Sayf."
        )
    }
    if background
        && (env::var_os("SAYF_NO_UPDATE").is_some()
            || marker
                .metadata()?
                .modified()?
                .elapsed()
                .is_ok_and(|age| age < Duration::from_secs(86400)))
    {
        return Ok(());
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".update.lock"))?;
    if background {
        if lock.try_lock().is_err() {
            return Ok(());
        }
    } else {
        lock.lock()?;
    }
    // A background check may already have swapped the executable while this
    // session was open. Use the installed version, never downgrade it.
    let current = env!("CARGO_PKG_VERSION");
    let version = |s: &str| -> Option<[u32; 3]> {
        let mut parts = s.split('.');
        let numbers = [
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
            parts.next()?.parse().ok()?,
        ];
        parts.next().is_none().then_some(numbers)
    };
    let saved = fs::read_to_string(&marker).unwrap_or_default();
    let installed = if version(saved.trim()) > version(current) {
        saved.trim()
    } else {
        current
    };
    #[cfg(windows)]
    let mut command = {
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../../scripts/install.ps1"),
        ]);
        cmd
    };
    #[cfg(not(windows))]
    let mut command = {
        let mut cmd = Command::new("/bin/sh");
        cmd.args(["-c", include_str!("../../scripts/install.sh")]);
        cmd
    };
    command
        .env("SAYF_CURRENT_VERSION", installed)
        .stdin(Stdio::null());
    if background {
        command.stdout(Stdio::null()).stderr(Stdio::null());
    }
    ensure!(
        command.status()?.success(),
        "Mise à jour de Sayf interrompue"
    );
    if !background
        && let Ok(v) = fs::read_to_string(&marker)
        && version(v.trim()) > version(current)
    {
        println!("  ✓ Sayf {} sera actif au prochain lancement.", v.trim());
    }
    fs::File::options()
        .write(true)
        .open(marker)?
        .set_modified(std::time::SystemTime::now())?;
    Ok(())
}

pub fn check_on_start() {
    if let Ok(exe) = env::current_exe()
        && exe.with_file_name(".sayf-managed").is_file()
        && env::var_os("SAYF_NO_UPDATE").is_none()
    {
        let _ = Command::new(exe)
            .args(["self-update", "--background"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}
