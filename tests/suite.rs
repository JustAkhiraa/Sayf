use anyhow::{Result, ensure};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};
fn call(dir: &Path, args: &[&str]) -> Result<Output> {
    Ok(Command::new(env!("CARGO_BIN_EXE_sf"))
        .args(args)
        .current_dir(dir)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("SAYF_NO_UPDATE", "1")
        .env_remove("SAYF_NO_HISTORY")
        .output()?)
}
fn run(dir: &Path, args: &[&str]) -> Result<String> {
    let out = call(dir, args)?;
    ensure!(
        out.status.success(),
        "{:?} {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?)
}
#[test]
fn filters_and_depth_limit() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let d = temp.path();
    fs::create_dir_all(d.join("data/skip"))?;
    fs::write(d.join("data/word.rs"), "word 1\nword 2\n")?;
    fs::write(d.join("data/skip/a.rs"), "word 3\n")?;
    for (flag, n) in [("--names", "1"), ("--content", "3")] {
        assert_eq!(run(d, &["f", "word", "data", flag, "--count"])?.trim(), n);
    }
    for option in [["--exclude", "skip"], ["--depth", "1"], ["--limit", "2"]] {
        assert_eq!(
            run(
                d,
                &[
                    "f",
                    "word",
                    "data",
                    "--content",
                    "--count",
                    option[0],
                    option[1]
                ]
            )?
            .trim(),
            "2"
        );
    }
    assert!(run(d, &["du", "data", "--top", "1"])?.contains("word.rs"));
    Ok(())
}
#[test]
fn portable_profile_does_not_transfer_commands_or_paths() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let d = temp.path();
    let config = d.join("config/sayf/config.toml");
    fs::create_dir_all(config.parent().unwrap())?;
    fs::write(
        &config,
        "theme='parchment'\n[interface]\nreading=true\nmanager='private'\n[aliases]\nlocal=['l','/secret']\n",
    )?;
    run(d, &["backup", "profile.toml"])?;
    let saved = fs::read_to_string(d.join("profile.toml"))?;
    assert!(!saved.contains("private") && !saved.contains("secret"));
    assert!(!call(d, &["backup", "profile.toml"])?.status.success());
    run(d, &["theme", "mono"])?;
    run(d, &["restore", "profile.toml"])?;
    assert_eq!(run(d, &["theme"])?.trim(), "mono");
    run(d, &["restore", "profile.toml", "--apply"])?;
    assert_eq!(run(d, &["theme"])?.trim(), "parchment");
    assert!(fs::read_to_string(&config)?.contains("/secret"));
    fs::write(
        d.join("unknown.toml"),
        saved + "\n[aliases]\nunknown=['u']\n",
    )?;
    assert!(
        !call(d, &["restore", "unknown.toml", "--apply"])?
            .status
            .success()
    );
    Ok(())
}
#[test]
fn reset_is_opt_in_selective_and_preserves_personal_data() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let path = dir.join("config/sayf/config.toml");
    assert!(run(dir, &["reset"])?.contains("sf reset --apply"));
    assert!(!dir.join("config").exists());
    fs::create_dir_all(path.parent().unwrap())?;
    let before = r#"# Keep this file
lang = "en"
theme = "parchment"
vf_mode = "mixte"
guided = true
favorites = ["/example"]
[interface]
simple = true
reading = true
pinned = 2
dashboard = true
reboot = 123
manager = "brew"
future_setting = 14
[modules]
pkg = false
sys = false
search = false
files = false
[aliases]
ll = ["l", "-l"]
[packages]
nix_flake = "/private/flake"
"#;
    fs::write(&path, before)?;
    let preview = run(dir, &["reset", "--display-only"])?;
    assert!(preview.contains("sf reset --display-only --apply"));
    assert_eq!(fs::read_to_string(&path)?, before);
    run(dir, &["reset", "--display-only", "--apply"])?;
    let display = fs::read_to_string(&path)?;
    assert_eq!(run(dir, &["theme"])?.trim(), "obsidian");
    for saved in [
        "lang = \"en\"",
        "vf_mode = \"mixte\"",
        "pkg = false",
        "sys = false",
    ] {
        assert!(display.contains(saved));
    }
    let values: toml::Value = toml::from_str(&display)?;
    assert!(values["interface"].get("pinned").is_none());
    assert_eq!(values["guided"].as_bool(), Some(false));
    for key in ["simple", "reading", "dashboard"] {
        assert_eq!(values["interface"][key].as_bool(), Some(false));
    }
    run(dir, &["reset", "--apply"])?;
    let all = fs::read_to_string(&path)?;
    let values: toml::Value = toml::from_str(&all)?;
    assert_eq!(values["lang"].as_str(), Some("fr"));
    assert_eq!(values["vf_mode"].as_str(), Some("off"));
    for key in ["pkg", "files", "search", "sys"] {
        assert_eq!(values["modules"][key].as_bool(), Some(true));
    }
    for saved in [
        "# Keep this file",
        "/example",
        "ll = [",
        "/private/flake",
        "future_setting = 14",
        "reboot = 123",
        "manager = \"brew\"",
    ] {
        assert!(all.contains(saved), "{saved}");
    }
    run(dir, &["reset", "--apply"])?;
    assert_eq!(fs::read_to_string(&path)?, all);
    fs::write(&path, "invalid = [")?;
    assert!(!call(dir, &["reset", "--apply"])?.status.success());
    assert_eq!(fs::read_to_string(&path)?, "invalid = [");
    Ok(())
}

#[test]
fn jump_integration_and_history_are_private() -> Result<()> {
    let t = tempfile::tempdir()?;
    let d = t.path();
    for shell in ["bash", "fish", "powershell", "zsh"] {
        assert!(run(d, &["z", "--init", shell])?.contains("sz"));
    }
    assert!(!d.join("config").exists());
    fs::create_dir(d.join("mon projet"))?;
    run(d, &["z", "--add", "mon projet"])?;
    assert!(
        run(d, &["z", "mon", "projet"])?
            .trim()
            .ends_with("mon projet")
    );
    assert!(!call(d, &["i", "bad arg private"])?.status.success());
    let history = fs::read_to_string(d.join("config/sayf/history.toml"))?;
    assert!(!history.contains("private"));
    assert!(run(d, &["h"])?.contains("Échec"));
    Ok(())
}
#[cfg(unix)]
#[test]
fn allocated_blocks_count_hard_links_once() -> Result<()> {
    let d = tempfile::tempdir()?;
    fs::create_dir(d.path().join("files"))?;
    let first = d.path().join("files/one");
    fs::write(&first, vec![42; 65536])?;
    fs::hard_link(&first, d.path().join("files/two"))?;
    let text = run(d.path(), &["du", "files", "--allocated"])?;
    assert!(text.contains("Blocs alloués"));
    assert!(text.contains("100 %"));
    Ok(())
}

#[test]
fn short_reports_and_locales() -> Result<()> {
    let t = tempfile::tempdir()?;
    let d = t.path();
    let text = run(d, &["info", "--short"])?;
    assert_eq!(text.lines().count(), 1);
    assert!(!text.contains("config.toml"));
    assert!(run(d, &["s", "--top", "--memory"])?.contains("RAM"));
    assert!(run(d, &["s", "--disks"])?.contains("Volume"));
    assert!(!call(d, &["i", "invalid private name"])?.status.success());
    for locale in ["en", "es", "it", "de", "pt", "ar", "ru", "zh", "ja"] {
        run(d, &["lang", locale])?;
        let history = run(d, &["h"])?;
        assert!(history.contains('✗') && !history.contains("Échec") && !history.contains("{}"));
        assert!(!run(d, &["s", "--disks"])?.contains("Capacité"));
        let text = run(d, &["--help"])?;
        assert!(!text.contains("Télécharger des paquets"));
        let error = call(d, &["f", "["])?;
        assert!(!error.status.success());
        assert!(!String::from_utf8_lossy(&error.stderr).contains("Expression régulière invalide"));
    }
    Ok(())
}
