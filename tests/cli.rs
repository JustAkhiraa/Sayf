use std::{
    env, fs,
    path::Path,
    process::{Command, Output},
};

const SAYF: &str = env!("CARGO_BIN_EXE_sayf");
const SF: &str = env!("CARGO_BIN_EXE_sf");

#[test]
fn additional_languages_persist_and_translate_command_help() -> anyhow::Result<()> {
    let sandbox = tempfile::tempdir()?;
    let run = |args: &[&str]| {
        Command::new(SF)
            .args(args)
            .env("XDG_CONFIG_HOME", sandbox.path())
            .output()
    };
    let file = sandbox.path().join("example.txt");
    fs::write(&file, "Sayf")?;
    let file = file.to_str().unwrap();
    for (code, heading, read, command, help_command) in [
        ("en", "Usage", "Read a file", "read", "help"),
        ("es", "Uso", "Leer un archivo", "leer", "ayuda"),
        ("de", "Aufruf", "Datei lesen", "lesen", "hilfe"),
        ("it", "Uso", "Leggi un file", "leggi", "aiuto"),
        ("ar", "الاستخدام", "قراءة ملف", "قراءة", "مساعدة"),
        ("ru", "Использование", "Читать файл", "читать", "справка"),
        ("pt", "Uso", "Ler um arquivo", "ler", "ajuda"),
        ("zh", "用法", "读取文件", "读取", "帮助"),
        ("ja", "使い方", "ファイルを読む", "読む", "ヘルプ"),
    ] {
        assert_eq!(successful(run(&["lang", code])?)?.trim(), code);
        assert_eq!(successful(run(&["lang"])?)?.trim(), code);
        let help = successful(run(&["c", "--help"])?)?;
        assert!(help.contains(heading), "{code}: {help}");
        assert!(help.contains(read), "{code}: {help}");
        assert_eq!(successful(run(&[command, file])?)?, "Sayf");
        assert_eq!(successful(run(&["c", file])?)?, "Sayf");
        let localized_help = successful(run(&[help_command, command])?)?;
        assert!(
            localized_help.contains(&format!("sf {command}")),
            "{code}: {localized_help}"
        );
        assert!(successful(run(&["completions", "bash"])?)?.contains(command));
        assert_eq!(successful(run(&["fr", "on"])?)?.trim(), "mixte");
        assert_eq!(successful(run(&[command, file])?)?, "Sayf");
        assert_eq!(successful(run(&["lire", file])?)?, "Sayf");
        assert_eq!(successful(run(&["fr", "off"])?)?.trim(), "off");
    }
    Ok(())
}

#[test]
fn language_and_french_commands_keep_preferences_and_simulation_safety() -> anyhow::Result<()> {
    let sandbox = tempfile::tempdir()?;
    let run = |args: &[&str]| {
        Command::new(SF)
            .args(args)
            .env("XDG_CONFIG_HOME", sandbox.path())
            .output()
    };
    assert_eq!(successful(run(&["lang"])?)?.trim(), "fr");
    let path = sandbox.path().join("sayf").join("config.toml");
    let french_help = successful(run(&["--help"])?)?;
    assert!(french_help.contains("Utilisation :"));
    assert!(french_help.contains("Commandes:"));
    assert!(french_help.contains("Afficher l’aide"));
    assert_eq!(successful(run(&["aide"])?)?, french_help);
    assert_eq!(successful(run(&["--aide"])?)?, french_help);
    assert!(!path.exists());
    assert_eq!(successful(run(&["lang", "en"])?)?.trim(), "en");
    assert!(successful(run(&["l", "--help"])?)?.contains("List files"));
    assert_eq!(successful(run(&["vf", "strict"])?)?.trim(), "strict");
    assert_eq!(successful(run(&["langue"])?)?.trim(), "en");
    let denied = run(&["u", "--dry-run"])?;
    assert!(!denied.status.success());
    assert!(String::from_utf8_lossy(&denied.stderr).contains("sf maj"));
    let request = successful(run(&["ask", "update packages"])?)?;
    assert!(request.contains("sf maj --dry-run"));
    assert!(request.contains("Shows the update plan"));
    assert!(successful(run(&["completions", "bash"])?)?.contains("maj"));
    assert!(successful(run(&["vf", "shell", "--shell", "pwsh"])?)?.contains("Get-Command git"));
    assert_eq!(successful(run(&["vf", "off"])?)?.trim(), "off");
    assert!(!run(&["langue"])?.status.success());
    assert_eq!(successful(run(&["lang"])?)?.trim(), "en");
    assert_eq!(successful(run(&["lang", "fr"])?)?.trim(), "fr");
    assert_eq!(successful(run(&["fr", "on"])?)?.trim(), "mixte");
    assert!(successful(run(&["--help"])?)?.contains("[alias : lire]"));
    for args in [["lire", "--aide"], ["aide", "lire"]] {
        let help = successful(run(&args)?)?;
        assert!(help.contains("Utilisation : sf lire"));
        assert!(help.contains("--aide"));
    }
    assert!(successful(run(&["aide", "voir la RAM"])?)?.contains("sf sys --once"));
    assert_eq!(successful(run(&["vf", "strict"])?)?.trim(), "strict");
    let help = successful(run(&["--help"])?)?;
    assert!(
        help.lines()
            .any(|line| line.split_whitespace().next() == Some("lire"))
    );
    assert!(
        !help
            .lines()
            .any(|line| line.split_whitespace().next() == Some("c"))
    );
    for args in [["lire", "--help"], ["help", "lire"], ["c", "--help"]] {
        let help = successful(run(&args)?)?;
        assert!(help.contains("Utilisation : sf lire"));
        assert!(help.contains("[par défaut : auto]"));
    }
    Ok(())
}

#[test]
fn assistant_file_previews_leave_the_directory_intact() -> anyhow::Result<()> {
    let sandbox = tempfile::tempdir()?;
    let root = sandbox.path().join("files");
    fs::create_dir(&root)?;
    fs::write(root.join("a file.txt"), "a")?;
    fs::write(root.join("b.log"), "b")?;
    fs::write(root.join(".private.txt"), "private")?;
    fs::create_dir(root.join("folder.txt"))?;
    let run = |args: &[&str]| {
        Command::new(SF)
            .args(["ask", "--directory"])
            .arg(&root)
            .args(args)
            .env("XDG_CONFIG_HOME", sandbox.path().join("config"))
            .output()
    };
    let rename = successful(run(&[
        "renommer les fichiers",
        "--prefix",
        "Photo",
        "--select",
        r"\.txt$",
    ])?)?;
    assert!(rename.contains("a file.txt → Photo1.txt"));
    assert!(!rename.contains(".private.txt"));
    assert!(!root.join("Photo1.txt").exists());
    let remove = successful(run(&["supprimer les fichiers", "--select", r"\.log$"])?)?;
    assert!(remove.contains("− b.log"));
    assert_eq!(fs::read_to_string(root.join("b.log"))?, "b");
    assert!(!run(&["supprimer les fichiers"])?.status.success());
    Ok(())
}

#[test]
fn configured_aliases_forward_arguments_and_respect_builtin_commands() -> anyhow::Result<()> {
    let sandbox = tempfile::tempdir()?;
    let directory = sandbox.path().join("sayf");
    fs::create_dir(&directory)?;
    fs::write(
        directory.join("config.toml"),
        "[aliases]\nlecture = ['c', '--plain']\nc = ['s', '--once']\ninvalide = []\nboucle = ['boucle']\n",
    )?;
    let file = sandbox.path().join("avec espace.txt");
    fs::write(&file, "texte attendu\n")?;
    for (binary, name) in [(SF, "lecture"), (SAYF, "lecture"), (SF, "c")] {
        let output = Command::new(binary)
            .env("XDG_CONFIG_HOME", sandbox.path())
            .arg(name)
            .arg(&file)
            .output()?;
        assert_eq!(successful(output)?.trim(), "texte attendu");
    }
    for (name, expected) in [
        ("invalide", "doit commencer"),
        ("boucle", "commande intégrée"),
        ("introuvable", "unrecognized subcommand"),
    ] {
        let output = Command::new(SF)
            .env("XDG_CONFIG_HOME", sandbox.path())
            .arg(name)
            .output()?;
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(expected), "{stderr}");
    }
    Ok(())
}

#[test]
fn both_names_expose_the_same_commands() -> anyhow::Result<()> {
    let sayf = successful(Command::new(SAYF).arg("--help").output()?)?;
    let sf = successful(Command::new(SF).arg("--help").output()?)?;
    let command_list = |help: &str| {
        help.lines()
            .skip_while(|line| !matches!(*line, "Commands:" | "Commandes:"))
            .skip(1)
            .take_while(|line| !line.trim().is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let commands = command_list(&sf);
    assert_eq!(command_list(&sayf), commands);
    for expected in ["u", "i", "rm", "l", "c", "f", "s", "theme"] {
        assert!(
            commands
                .iter()
                .any(|line| line.split_whitespace().next() == Some(expected))
        );
    }
    Ok(())
}

#[test]
fn package_simulations_leave_the_host_untouched() -> anyhow::Result<()> {
    let sandbox = tempfile::tempdir()?;
    let bin = sandbox.path().join("bin");
    let config = sandbox.path().join("config");
    fs::create_dir(&bin)?;

    // These executables can be discovered. Launching any of them would fail.
    for manager in ["nala", "nix", "paru", "pacman", "dnf5", "brew", "winget"] {
        let marker = bin.join(format!("{manager}{}", env::consts::EXE_SUFFIX));
        fs::write(&marker, b"invalid executable\n")?;
        set_executable(&marker)?;
    }

    let simulate = |binary, args: &[&str]| {
        Command::new(binary)
            .args(args)
            .env("XDG_CONFIG_HOME", &config)
            .env("PATH", &bin)
            .output()
    };
    for mut args in [
        vec!["u", "--dry-run"],
        vec!["i", "ripgrep", "--dry-run"],
        vec!["rm", "ripgrep", "--dry-run"],
        vec!["i", "ripgrep", "fd", "--dry-run"],
        vec!["rm", "ripgrep", "fd", "--dry-run"],
    ] {
        for verbose in [false, true] {
            if verbose {
                args.push("--verbose");
            }
            let sayf = successful(simulate(SAYF, &args)?)?;
            let sf = successful(simulate(SF, &args)?)?;
            assert_eq!(sayf, sf);
            assert!(sf.contains("Simulation"));
            assert!(sf.contains("➜"));
            if args[0] != "u" {
                let label = if args[0] == "i" {
                    "Installer les paquets"
                } else {
                    "Supprimer les paquets"
                };
                assert!(sf.contains(label));
                assert!(sf.contains("\"ripgrep\""));
                if args.contains(&"fd") {
                    assert!(sf.contains("\"fd\""));
                }
            }
            assert!(!config.exists());
        }
    }
    Ok(())
}

fn successful(output: Output) -> anyhow::Result<String> {
    anyhow::ensure!(
        output.status.success(),
        "{}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}

#[cfg(unix)]
fn set_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn set_executable(path: &Path) -> std::io::Result<()> {
    fs::metadata(path).map(|_| ())
}

#[test]
fn files_list_read_and_search() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let config = tempfile::tempdir()?;
    let run = |args: &[&str]| {
        Command::new(SF)
            .current_dir(root)
            .env("XDG_CONFIG_HOME", config.path())
            .args(args)
            .output()
    };
    fs::write(root.join(".gitignore"), "ignored.txt\n")?;
    fs::write(root.join("ignored.txt"), "needle")?;
    fs::write(root.join(".secret.txt"), "needle")?;
    fs::write(root.join("needle-name.txt"), "unrelated")?;
    fs::write(root.join("open.txt"), "first\nneedle  \n")?;
    fs::write(root.join("binary.dat"), b"\0needle")?;

    let list = successful(run(&["l"])?)?;
    assert!(list.lines().any(|entry| entry == "open.txt"));
    assert!(!list.contains(".secret.txt"));

    let plain = successful(run(&["c", "--plain", "open.txt"])?)?;
    assert_eq!(plain, "first\nneedle  \n");
    let numbered = successful(run(&["c", "-n", "open.txt"])?)?;
    assert!(numbered.contains("2 │ needle"));

    let hits = successful(run(&["f", "needle"])?)?;
    assert!(hits.contains("needle-name.txt"));
    assert!(hits.contains("open.txt:2:needle  "));
    assert!(!hits.contains("ignored.txt"));
    assert!(!hits.contains(".secret.txt"));
    assert!(!hits.contains("binary.dat"));
    fs::create_dir(root.join("nested"))?;
    fs::write(root.join("nested/extra.LOG"), "needle")?;
    let filtered = successful(run(&["f", "--ext", ".log", "needle"])?)?;
    assert!(filtered.contains("extra.LOG:1:needle"));
    assert!(!filtered.contains("open.txt"));
    fs::write(root.join("pattern.txt"), "needle[1]\nneedle1\n")?;
    let literal = successful(run(&["f", "--literal", "needle[1]"])?)?;
    assert!(literal.contains("pattern.txt:1:needle[1]"));
    assert!(!literal.contains("pattern.txt:2:"));
    let regex = successful(run(&["f", "needle[1]"])?)?;
    assert!(regex.contains("pattern.txt:2:needle1"));
    assert!(!regex.contains("pattern.txt:1:"));
    Ok(())
}

#[test]
fn syntax_colors_are_opt_in_for_pipes_and_no_color_is_respected() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let source = root.path().join("sample.rs");
    let contents = b"fn main() { println!(\"hello\"); }\n";
    fs::write(&source, contents)?;
    let run = |args: &[&str], no_color: bool| {
        let mut command = Command::new(SF);
        command
            .args(["c"])
            .arg(&source)
            .args(args)
            .env("XDG_CONFIG_HOME", root.path().join("config"))
            .env("COLORTERM", "truecolor")
            .env_remove("NO_COLOR");
        if no_color {
            command.env("NO_COLOR", "1");
        }
        command.output()
    };
    assert_eq!(successful(run(&[], false)?)?.as_bytes(), contents);
    let colored = successful(run(&["--color", "always", "-n"], false)?)?;
    assert!(colored.contains("\x1b[38;2;"));
    assert!(colored.contains("1 │"));
    assert!(!successful(run(&["--color", "always"], true)?)?.contains('\x1b'));
    assert_eq!(
        successful(run(&["--plain", "--color", "always"], false)?)?.as_bytes(),
        contents
    );
    fs::write(&source, b"\x1b[2Jmalicious\n")?;
    let escaped = successful(run(&["--color", "always"], false)?)?;
    assert!(!escaped.contains("\x1b[2J"));
    let config = root.path().join("config/sayf");
    fs::create_dir_all(&config)?;
    fs::write(config.join("config.toml"), "theme = 'mono'\n")?;
    let mono = successful(run(&["--color", "always", "-n"], false)?)?;
    assert!(!mono.contains('\x1b'));
    assert!(mono.contains("1 │"));
    Ok(())
}

#[test]
fn detailed_listing_reports_git_changes_and_directory_status() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let git = |args: &[&str]| -> anyhow::Result<String> {
        successful(
            Command::new("git")
                .current_dir(root.path())
                .args(args)
                .output()?,
        )
    };
    git(&["init", "-q"])?;
    fs::create_dir(root.path().join("nested"))?;
    fs::write(root.path().join("tracked.txt"), "first")?;
    fs::write(
        root.path().join("nested/child.txt"),
        "first\nkeep\nremove\nlast\n",
    )?;
    git(&["add", "."])?;
    git(&[
        "-c",
        "user.name=Sayf Test",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "fixture",
    ])?;
    fs::write(root.path().join("tracked.txt"), "changed")?;
    fs::write(
        root.path().join("nested/child.txt"),
        "changed\nadded\nkeep\nlast\n",
    )?;
    fs::write(root.path().join("untracked space.txt"), "new")?;
    let output = successful(
        Command::new(SF)
            .args(["l", "--long"])
            .arg(root.path())
            .env("XDG_CONFIG_HOME", root.path().join(".config"))
            .output()?,
    )?;
    assert!(
        output.lines().any(|line| line.contains(" M  tracked.txt")),
        "{output}"
    );
    assert!(
        output.lines().any(|line| line.contains(" M  nested")),
        "{output}"
    );
    assert!(
        output
            .lines()
            .any(|line| line.contains("??  untracked space.txt")),
        "{output}"
    );
    let plain = successful(
        Command::new(SF)
            .arg("l")
            .arg(root.path())
            .env("XDG_CONFIG_HOME", root.path().join(".config"))
            .output()?,
    )?;
    assert!(plain.lines().any(|line| line == "tracked.txt"));
    fs::write(root.path().join("nested/.hidden"), "hidden")?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("..", root.path().join("nested/loop"))?;
    let tree = |args: &[&str]| {
        successful(
            Command::new(SF)
                .args(["l", "-t"])
                .args(args)
                .arg(root.path())
                .env("XDG_CONFIG_HOME", root.path().join(".config"))
                .output()?,
        )
    };
    let plain_tree = tree(&[])?;
    assert!(plain_tree.contains("├── nested"));
    assert!(plain_tree.contains("── child.txt"));
    assert!(!plain_tree.contains(".hidden"));
    assert!(tree(&["--all"])?.contains("── .hidden"));
    let detailed_tree = tree(&["--long"])?;
    assert!(detailed_tree.contains(" M  child.txt"));
    let marked = successful(
        Command::new(SF)
            .args(["c", "--git", "--color", "never"])
            .arg(root.path().join("nested/child.txt"))
            .env("XDG_CONFIG_HOME", root.path().join(".config"))
            .output()?,
    )?;
    assert_eq!(
        marked,
        "~      1 │ changed\n+      2 │ added\n -     3 │ keep\n       4 │ last\n"
    );
    #[cfg(unix)]
    {
        assert_eq!(plain_tree.matches("loop").count(), 1);
        assert!(detailed_tree.contains("↗"));
    }
    Ok(())
}

#[test]
fn system_snapshot_works_in_pipes_and_respects_disabled_module() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let run = |args: &[&str]| {
        Command::new(SF)
            .args(args)
            .env("XDG_CONFIG_HOME", root.path())
            .output()
    };
    let snapshot = successful(run(&["s", "--once"])?)?;
    for heading in ["CPU", "Mémoire", "Swap", "DISQUES", "RÉSEAU"] {
        assert!(snapshot.contains(heading), "{snapshot}");
    }
    assert!(!snapshot.contains('\x1b'));
    assert!(run(&["s", "--interval", "0"])?.status.code() == Some(2));
    fs::write(
        root.path().join("sayf/config.toml"),
        "[modules]\nsys = false\n",
    )?;
    let disabled = run(&["s", "--once"])?;
    assert!(!disabled.status.success());
    assert!(String::from_utf8_lossy(&disabled.stderr).contains("module sys est désactivé"));
    Ok(())
}

#[test]
fn invalid_packages_cannot_turn_into_options_or_shell_commands() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    for action in ["i", "rm"] {
        for package in ["--help", "a;echo", "with space", ""] {
            let output = Command::new(SF)
                .args([action, "--dry-run", "--", package])
                .env("XDG_CONFIG_HOME", root.path().join("config"))
                .output()?;
            assert!(!output.status.success(), "{action}: {package}");
            assert!(!root.path().join("config").exists());
        }
        let missing = Command::new(SF).args([action, "--dry-run"]).output()?;
        assert_eq!(missing.status.code(), Some(2));
    }
    Ok(())
}

#[cfg(unix)]
#[test]
fn package_execution_passes_arguments_and_propagates_failures() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let bin = root.path().join("bin");
    fs::create_dir(&bin)?;
    let log = root.path().join("arguments");
    for name in ["brew", "nala", "nix", "paru", "pacman", "dnf5"] {
        let script = bin.join(name);
        fs::write(&script, b"#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$SAYF_TEST_LOG\"\nexit \"${SAYF_TEST_STATUS:-0}\"\n")?;
        set_executable(&script)?;
    }
    for action in ["i", "rm"] {
        let run = |status| {
            Command::new(SF)
                .args([action, "ripgrep", "fd"])
                .env("PATH", &bin)
                .env("XDG_CONFIG_HOME", root.path().join("config"))
                .env("SAYF_TEST_LOG", &log)
                .env("SAYF_TEST_STATUS", status)
                .output()
        };
        successful(run("0")?)?;
        let arguments = fs::read_to_string(&log)?;
        assert!(arguments.ends_with("--\nripgrep\nfd\n"), "{arguments}");
        let failed = run("23")?;
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains("échoué"));
    }
    Ok(())
}

#[test]
fn theme_updates_only_the_theme_and_leaves_invalid_configuration_intact() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let config = root.path().join("sayf/config.toml");
    let run = |args: &[&str]| {
        Command::new(SF)
            .arg("theme")
            .args(args)
            .env("XDG_CONFIG_HOME", root.path())
            .output()
    };
    assert_eq!(successful(run(&[])?)?.trim(), "obsidian");
    assert!(!config.exists());

    assert_eq!(successful(run(&["parchment"])?)?.trim(), "parchment");
    assert_eq!(successful(run(&[])?)?.trim(), "parchment");

    let original = concat!(
        "# Préférences personnelles\n",
        "theme = \"parchment\" # côté clair\n\n",
        "[modules]\npkg = false\n\n",
        "[extension]\noption = 'à conserver'\n",
    );
    fs::write(&config, original)?;
    successful(run(&["obsidian"])?)?;
    let updated = original.replace("\"parchment\"", "\"obsidian\"");
    assert_eq!(fs::read_to_string(&config)?, updated);
    assert!(!run(&["autre"])?.status.success());
    assert_eq!(fs::read_to_string(&config)?, updated);

    let invalid = "theme = [\n";
    fs::write(&config, invalid)?;
    assert!(!run(&["parchment"])?.status.success());
    assert_eq!(fs::read_to_string(&config)?, invalid);

    #[cfg(unix)]
    {
        let linked = root.path().join("linked.toml");
        fs::write(&linked, original)?;
        fs::remove_file(&config)?;
        std::os::unix::fs::symlink(&linked, &config)?;
        successful(run(&["obsidian"])?)?;
        assert!(fs::symlink_metadata(&config)?.is_symlink());
        assert_eq!(fs::read_to_string(linked)?, updated);
    }
    Ok(())
}
