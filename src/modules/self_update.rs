use anyhow::{Context, Result, ensure};
use std::{
    env, fs,
    process::{Command, Stdio},
    time::Duration,
};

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
        .env("SAYF_CURRENT_VERSION", env!("CARGO_PKG_VERSION"))
        .stdin(Stdio::null());
    if background {
        command.stdout(Stdio::null()).stderr(Stdio::null());
    }
    ensure!(
        command.status()?.success(),
        "Mise à jour de Sayf interrompue"
    );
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
