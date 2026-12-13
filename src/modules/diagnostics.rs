use crate::{
    config::{self, Config},
    modules::pkg,
    os::{Host, Platform},
};
use anyhow::{Context, Result};
use std::{
    io::Write,
    process::{Command, Stdio},
};

pub fn info(host: &Host, config: &Config, wide: bool, color: bool) -> String {
    let sword = [
        "                    ▗",
        "                  ▗██",
        "                 ▐██▌",
        "               ▗███▀",
        "             ▗████▀",
        "           ▄████▀",
        "        ▄█████▀",
        "    ▗██████▀",
        " ▗██████▀",
        " ▝▀██▀",
        "  ▗██",
        " ▀▀",
    ];
    let path =
        config::path().map_or_else(|_| "indisponible".into(), |path| path.display().to_string());
    let modules = [
        ("pkg", config.modules.pkg),
        ("files", config.modules.files),
        ("search", config.modules.search),
        ("sys", config.modules.sys),
    ]
    .into_iter()
    .filter_map(|(name, active)| active.then_some(name))
    .collect::<Vec<_>>()
    .join(", ");
    let sys = if config.modules.sys {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        format!(
            "RAM · {} / {}   ·   {} h d’activité",
            super::sys::size(system.used_memory()),
            super::sys::size(system.total_memory()),
            sysinfo::System::uptime() / 3600
        )
    } else {
        "Système · mesures désactivées".to_string()
    };
    let facts = [
        format!("Sayf (سيف) · {}", env!("CARGO_PKG_VERSION")),
        format!("Système · {} · {}", host.label, std::env::consts::ARCH),
        sys,
        format!("Outils · {}", tools(host)),
        format!("Thème · {}", config.theme.name()),
        format!("Langue · {}", config.lang.name()),
        format!("Mode FR · {}", config.vf_mode.name()),
        format!(
            "Modules actifs · {}",
            if modules.is_empty() {
                "aucun"
            } else {
                &modules
            }
        ),
        format!("Configuration · {path}"),
    ];
    let art = sword.iter().enumerate().map(|(index, line)| {
        let pad = 22 - line.chars().count();
        let ink = if index < 8 {
            "\x1b[38;2;56;189;248m"
        } else {
            "\x1b[38;2;245;158;11m"
        };
        if color {
            format!("{ink}{line}\x1b[0m{:<pad$}", "")
        } else {
            format!("{line}{:<pad$}", "")
        }
    });
    if wide {
        art.zip(
            facts
                .iter()
                .map(String::as_str)
                .chain(std::iter::repeat("")),
        )
        .map(|(line, fact)| format!("{line} {fact}"))
        .collect::<Vec<_>>()
        .join("\n")
    } else {
        format!(
            "{}\n\n{}",
            art.collect::<Vec<_>>().join("\n"),
            facts.join("\n")
        )
    }
}

pub fn doctor(host: &Host, config: &Config, updates: bool, mut out: impl Write) -> Result<()> {
    writeln!(out, "Système · {} · {}", host.label, std::env::consts::ARCH)?;
    let path = config::path()?;
    let status = match path.metadata() {
        Ok(_) => "valide",
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "valeurs par défaut",
        Err(error) => return Err(error).with_context(|| format!("Lecture de {}", path.display())),
    };
    writeln!(out, "Configuration · {status} · {}", path.display())?;
    writeln!(out, "Outils · {}", tools(host))?;
    if !config.modules.pkg {
        writeln!(out, "Paquets · module désactivé")?;
        return Ok(());
    }
    let plan =
        pkg::update_plan(host, &config.packages).context("Plan de mise à jour indisponible")?;
    writeln!(out, "Plan de mise à jour\n{}", plan.preview())?;
    if updates {
        let choices: &[(&str, &[&str], &[i32])] = match host.platform {
            Platform::MacOS => &[("brew", &["outdated"], &[0])],
            Platform::Debian => &[
                (
                    "apt-get",
                    &["--simulate", "upgrade", "--with-new-pkgs", "--no-remove"],
                    &[0],
                ),
                ("nala", &["list", "--upgradable", "--no-tui"], &[0]),
            ],
            Platform::Fedora => &[
                ("dnf5", &["--cacheonly", "check-upgrade"], &[0, 100]),
                ("dnf", &["--cacheonly", "check-update"], &[0, 100]),
            ],
            Platform::Arch => &[("pacman", &["-Qu"], &[0, 1])],
            Platform::Windows => &[(
                "winget",
                &["list", "--upgrade-available", "--disable-interactivity"],
                &[0],
            )],
            Platform::NixOS | Platform::Other => &[],
        };
        if let Some((name, args, success, tool)) =
            choices.iter().find_map(|(name, args, success)| {
                host.tool(name).map(|tool| (name, args, success, tool))
            })
        {
            writeln!(out, "Mises à jour en attente · {name}")?;
            let result = Command::new(tool)
                .args(*args)
                .stdin(Stdio::null())
                .env("HOMEBREW_NO_AUTO_UPDATE", "1")
                .output()
                .with_context(|| format!("Consultation des mises à jour · {name}"))?;
            out.write_all(&result.stdout)?;
            let empty_arch = *name == "pacman" && result.stderr.is_empty();
            anyhow::ensure!(
                result
                    .status
                    .code()
                    .is_some_and(|code| success.contains(&code)
                        && (*name != "pacman" || code == 0 || empty_arch)),
                "{name} a échoué ({}) : {}",
                result.status,
                String::from_utf8_lossy(&result.stderr).trim(),
            );
        } else {
            writeln!(
                out,
                "Mises à jour en attente · aucun outil de consultation compatible"
            )?;
        }
    }
    Ok(())
}

fn tools(host: &Host) -> String {
    let tools = host.available_tools().collect::<Vec<_>>().join(", ");
    if tools.is_empty() {
        "aucun détecté".into()
    } else {
        tools
    }
}
