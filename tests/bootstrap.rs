#[test]
fn verify_bootstrap() -> anyhow::Result<()> {
    use std::process::Command;
    let home = tempfile::tempdir()?;
    let (mut installer, bin) = if cfg!(windows) {
        let mut ps = Command::new("powershell.exe");
        ps.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../scripts/install.ps1"),
        ]);
        ps.env("LOCALAPPDATA", home.path());
        (ps, home.path().join("Sayf/bin"))
    } else {
        let mut sh = Command::new("/bin/sh");
        sh.arg("scripts/install.sh").env("HOME", home.path());
        (sh, home.path().join(".local/share/sayf/bin"))
    };
    installer.env("SAYF_CURRENT_VERSION", "0.0.1");
    assert!(installer.status()?.success());
    assert!(bin.join(".sayf-managed").exists());
    for name in ["sf", "sayf"] {
        let exe = bin.join(format!("{}{}", name, std::env::consts::EXE_SUFFIX));
        let result = Command::new(exe).arg("--version").output()?;
        assert!(result.status.success());
        assert!(String::from_utf8_lossy(&result.stdout).contains("sayf 0."));
    }
    Ok(())
}
