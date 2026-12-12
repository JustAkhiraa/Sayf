mod linux;
pub mod mac;
use crate::{
    config::{Packages, Theme},
    os::{Host, Platform},
    terminal::{Ink, color_enabled, paint},
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use std::{
    collections::VecDeque,
    ffi::OsString,
    io::{self, BufRead, BufReader, IsTerminal, Write},
    path::PathBuf,
    process::{Command, Stdio},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum StepKind {
    Main,
    Secondary,
    Cleanup,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PlanOption {
    Secondary,
    Cleanup,
    Simulation,
    Verbose,
}

impl PlanOption {
    pub const ALL: [Self; 4] = [
        Self::Secondary,
        Self::Cleanup,
        Self::Simulation,
        Self::Verbose,
    ];

    pub fn label(self, lang: crate::config::Lang) -> &'static str {
        match self {
            Self::Secondary => lang.text("Secondaires", "Secondary"),
            Self::Cleanup => lang.text("Nettoyage", "Cleanup"),
            Self::Simulation => "Simulation",
            Self::Verbose => lang.text("Détails", "Verbose"),
        }
    }
}

pub struct UpdatePlan {
    steps: Vec<Step>,
    parallel_tail: bool,
    options: Vec<PlanOption>,
}

impl UpdatePlan {
    pub fn enabled(&self, option: PlanOption) -> bool {
        self.options.contains(&option)
    }

    pub fn supports(&self, option: PlanOption) -> bool {
        match option {
            PlanOption::Secondary => self
                .steps
                .iter()
                .any(|step| step.kind == StepKind::Secondary),
            PlanOption::Cleanup => self.steps.iter().any(|step| {
                step.kind == StepKind::Cleanup
                    || step
                        .args
                        .iter()
                        .any(|arg| arg == "--autoremove" || arg == "-Rs")
            }),
            _ => true,
        }
    }

    pub fn toggle(&mut self, option: PlanOption) {
        if self.supports(option) {
            if self.enabled(option) {
                self.options.retain(|entry| *entry != option);
            } else {
                self.options.push(option);
            }
        }
    }

    fn planned(&self) -> impl Iterator<Item = &Step> {
        self.steps.iter().filter(|step| match step.kind {
            StepKind::Main => true,
            StepKind::Secondary => self.enabled(PlanOption::Secondary),
            StepKind::Cleanup => self.enabled(PlanOption::Cleanup),
        })
    }

    fn args<'a>(&self, step: &'a Step) -> impl Iterator<Item = &'a std::ffi::OsStr> {
        let cleanup = self.enabled(PlanOption::Cleanup);
        step.args.iter().filter_map(move |arg| {
            if cleanup {
                return Some(arg.as_os_str());
            }
            if arg == "--autoremove" {
                None
            } else if arg == "-Rs" {
                Some(std::ffi::OsStr::new("-R"))
            } else {
                Some(arg.as_os_str())
            }
        })
    }

    pub fn preview(&self) -> String {
        let total = self.step_count();
        if self.mac_tasks().is_some() {
            return self
                .planned()
                .enumerate()
                .map(|(i, step)| {
                    let args = self
                        .args(step)
                        .map(|a| a.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join(" ");
                    format!(
                        "  {}  {}\n     {} {args}",
                        i + 1,
                        step.label,
                        step.program.display()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n\n");
        }
        self.planned()
            .enumerate()
            .map(|(index, step)| {
                format!(
                    "➜ {}/{} · {}\n  {:?} {:?}",
                    index + 1,
                    total,
                    step.label,
                    step.program,
                    self.args(step).collect::<Vec<_>>()
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    pub fn compact_upgrade(&self) -> bool {
        self.planned().any(Step::winget_upgrade) && !self.enabled(PlanOption::Verbose)
    }

    pub fn step_count(&self) -> usize {
        self.planned().count()
    }

    pub fn run_in_cockpit(
        &self,
        diagnostics: &mut VecDeque<String>,
        completed: &mut usize,
        theme: Theme,
    ) -> Result<()> {
        if self.enabled(PlanOption::Simulation) {
            return Ok(());
        }
        let color = color_enabled(io::stdout().is_terminal()).then_some(theme);
        let total = self.step_count();
        for (index, step) in self.planned().enumerate() {
            diagnostics.clear();
            if step.winget_upgrade() && !self.enabled(PlanOption::Verbose) {
                super::winget::run(
                    &mut step.command(),
                    color,
                    io::stdout().is_terminal(),
                    diagnostics,
                )?;
                *completed += 1;
                continue;
            }
            println!(
                "{} {}/{} · {}",
                paint("➜", Ink::Accent, color),
                index + 1,
                total,
                step.label
            );
            let mut command = Command::new(&step.program);
            command.args(self.args(step));
            if !step.interactive && !self.enabled(PlanOption::Verbose) {
                command.stdout(Stdio::null());
            }
            let mut child = command
                .stderr(Stdio::piped())
                .spawn()
                .with_context(|| format!("Lancement de {}", step.program.display()))?;
            let stderr = child
                .stderr
                .take()
                .context("Sortie d’erreur indisponible")?;
            let mut stderr = BufReader::new(stderr);
            let mut line = Vec::new();
            let read = (|| -> io::Result<()> {
                while stderr.read_until(b'\n', &mut line)? != 0 {
                    let _ = io::stderr().write_all(&line);
                    if diagnostics.len() == 20 {
                        diagnostics.pop_front();
                    }
                    diagnostics.push_back(String::from_utf8_lossy(&line).trim_end().into());
                    line.clear();
                }
                Ok(())
            })();
            drop(stderr);
            let status = child.wait().context("Attente du gestionnaire de paquets")?;
            read.context("Lecture de la sortie d’erreur")?;
            ensure!(status.success(), "{} a échoué ({status})", step.label);
            *completed += 1;
            println!("{} {}", paint("✓", Ink::Success, color), step.label);
        }
        Ok(())
    }

    pub fn run(&self, dry_run: bool, verbose: bool, theme: Theme) -> Result<()> {
        let tty = io::stdout().is_terminal();
        let color = color_enabled(tty).then_some(theme);
        if tty && !dry_run && !verbose && self.compact_linux() {
            return self.run_linux(theme, &mut 0);
        }
        if self.parallel_tail
            && !dry_run
            && !verbose
            && let [refresh, brew, cleanup, mas] = self.steps.as_slice()
        {
            refresh.run(false, false, tty, color)?;
            return std::thread::scope(|scope| {
                let app_store = std::thread::Builder::new()
                    .name("sayf-mas".into())
                    .spawn_scoped(scope, || mas.run(false, false, tty, color))
                    .context("Démarrage de la mise à jour Mac App Store")?;
                let homebrew = brew
                    .run(false, false, tty, color)
                    .and_then(|()| cleanup.run(false, false, tty, color));
                let app_store = app_store
                    .join()
                    .map_err(|_| anyhow!("La mise à jour Mac App Store a été interrompue"))?;
                match (homebrew, app_store) {
                    (Err(brew), Err(mas)) => bail!("{brew:#} ; {mas:#}"),
                    (brew_result, mas_result) => brew_result.and(mas_result),
                }
            });
        }
        for step in &self.steps {
            step.run(dry_run, verbose, tty, color)?;
        }
        Ok(())
    }
}

struct Step {
    label: &'static str,
    program: PathBuf,
    args: Vec<OsString>,
    interactive: bool,
    kind: StepKind,
}

impl Step {
    fn new(host: &Host, label: &'static str, tool: &str, args: &[&str]) -> Result<Self> {
        let program = host
            .tool(tool)
            .with_context(|| format!("{tool} est introuvable dans le PATH"))?;
        Ok(Self {
            label,
            program: program.to_path_buf(),
            args: args.iter().map(OsString::from).collect(),
            interactive: false,
            kind: StepKind::Main,
        })
    }

    fn of_kind(mut self, kind: StepKind) -> Self {
        self.kind = kind;
        self
    }

    fn privileged(mut self, host: &Host) -> Self {
        if let Some(sudo) = host.tool("sudo") {
            let program = std::mem::replace(&mut self.program, sudo.to_path_buf());
            self.args.insert(0, program.into_os_string());
            self.args.insert(0, "--".into());
        }
        self.interactive = true;
        self
    }

    fn winget_upgrade(&self) -> bool {
        self.program
            .file_stem()
            .is_some_and(|s| s.eq_ignore_ascii_case("winget"))
            && self.args.first().is_some_and(|a| a == "upgrade")
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.args(&self.args);
        command
    }

    fn run(&self, dry_run: bool, verbose: bool, tty: bool, color: Option<Theme>) -> Result<()> {
        let arrow = paint("➜", Ink::Accent, color);
        if dry_run {
            if tty {
                println!(
                    "\n{arrow} {}\n  {:?} {:?}",
                    self.label, self.program, self.args
                );
            } else {
                println!("{arrow} {}  {:?} {:?}", self.label, self.program, self.args);
            }
            return Ok(());
        }

        if self.winget_upgrade() && !verbose {
            return super::winget::run(&mut self.command(), color, tty, &mut VecDeque::new());
        }
        println!("{arrow} {}", self.label);
        let mut command = self.command();
        let context = || format!("Lancement de {}", self.program.display());
        let status = if self.interactive || verbose {
            command.status().with_context(context)?
        } else {
            let output = command.output().with_context(context)?;
            if !output.status.success() {
                eprint!("{}", String::from_utf8_lossy(&output.stdout));
                eprint!("{}", String::from_utf8_lossy(&output.stderr));
            } else if self.program.file_name().is_some_and(|name| name == "brew") {
                for line in String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .chain(String::from_utf8_lossy(&output.stderr).lines())
                    .filter(|line| matches!(line.trim_start(), line if line.starts_with("==> Upgrading") || line.starts_with("Removing:") || line.starts_with("🍺") || line.contains("###")))
                {
                    println!("{line}");
                }
            }
            output.status
        };

        ensure!(status.success(), "{} a échoué ({status})", self.label);
        println!("{} {}", paint("✓", Ink::Success, color), self.label);
        Ok(())
    }
}

fn aur_helper(host: &Host) -> Option<&'static str> {
    ["paru", "yay"]
        .into_iter()
        .find(|name| host.tool(name).is_some())
}

fn fedora_manager(host: &Host) -> &'static str {
    if host.tool("dnf5").is_none() && host.tool("dnf").is_some() {
        "dnf"
    } else {
        "dnf5"
    }
}

fn default_options() -> Vec<PlanOption> {
    vec![
        PlanOption::Secondary,
        PlanOption::Cleanup,
        PlanOption::Verbose,
    ]
}

pub fn update_plan(host: &Host, config: &Packages) -> Result<UpdatePlan> {
    let step = |label, tool, args: &[&str]| Step::new(host, label, tool, args);
    let mut steps = Vec::new();
    match host.platform {
        Platform::Debian => {
            ensure!(
                host.tool("nala").is_some(),
                "Nala est requis. Installez-le avec `sudo apt install nala`, puis relancez `sf u`."
            );
            steps.push(step("Actualiser les index Nala", "nala", &["update"])?.privileged(host));
            steps.push(
                step("Mettre à jour les paquets système", "nala", &["upgrade"])?.privileged(host),
            );
            if host.tool("flatpak").is_some() {
                let mut flatpak = step(
                    "Mettre à jour les applications Flatpak",
                    "flatpak",
                    &["update"],
                )?;
                flatpak.interactive = true;
                steps.push(flatpak.of_kind(StepKind::Secondary));
            }
        }
        Platform::NixOS => {
            if let Some(flake) = &config.nix_flake {
                ensure!(
                    flake.is_absolute(),
                    "packages.nix_flake doit être un chemin absolu"
                );
                let mut update = step(
                    "Mettre à jour le verrou du flake",
                    "nix",
                    &["flake", "update", "--flake"],
                )?;
                update.args.push(flake.as_os_str().to_owned());
                steps.push(update);
                let mut rebuild = step(
                    "Reconstruire la génération NixOS",
                    "nixos-rebuild",
                    &["switch", "--flake"],
                )?;
                rebuild.args.push(flake.as_os_str().to_owned());
                steps.push(rebuild.privileged(host));
            } else {
                steps.push(step(
                    "Mettre à jour le profil Nix utilisateur",
                    "nix",
                    &["profile", "upgrade", "--all"],
                )?);
            }
        }
        Platform::Arch => {
            let update = if let Some(helper) = aur_helper(host) {
                let mut update = step("Mettre à jour les paquets Arch et AUR", helper, &["-Syu"])?;
                update.interactive = true;
                update
            } else {
                step("Mettre à jour les paquets Arch", "pacman", &["-Syu"])?.privileged(host)
            };
            steps.push(update);
        }
        Platform::Fedora => {
            steps.push(
                step(
                    "Mettre à jour les paquets Fedora",
                    fedora_manager(host),
                    &["upgrade", "--refresh"],
                )?
                .privileged(host),
            );
        }
        Platform::MacOS => {
            steps.push(step("Actualiser les index Homebrew", "brew", &["update"])?);
            steps.push(step(
                "Mettre à jour les paquets Homebrew",
                "brew",
                &["upgrade"],
            )?);
            steps.push(
                step("Nettoyer le cache Homebrew", "brew", &["cleanup"])?
                    .of_kind(StepKind::Cleanup),
            );
            if host.tool("mas").is_some() {
                steps.push(
                    step(
                        "Mettre à jour les applications du Mac App Store",
                        "mas",
                        &["upgrade"],
                    )?
                    .of_kind(StepKind::Secondary),
                );
            }
        }
        Platform::Windows => {
            steps.push(step(
                "Mettre à jour les applications WinGet",
                "winget",
                &["upgrade", "--all", "--silent", "--disable-interactivity"],
            )?);
            if host.tool("scoop").is_some() {
                let shell = ["pwsh", "powershell"]
                    .into_iter()
                    .find(|name| host.tool(name).is_some())
                    .ok_or_else(|| anyhow!("PowerShell est requis pour piloter Scoop"))?;
                steps.push(
                    step(
                        "Actualiser Scoop et ses dépôts",
                        shell,
                        &[
                            "-NoLogo",
                            "-NoProfile",
                            "-NonInteractive",
                            "-Command",
                            "scoop update --quiet; exit $LASTEXITCODE",
                        ],
                    )?
                    .of_kind(StepKind::Secondary),
                );
                steps.push(
                    step(
                        "Mettre à jour les applications Scoop",
                        shell,
                        &[
                            "-NoLogo",
                            "-NoProfile",
                            "-NonInteractive",
                            "-Command",
                            "scoop update --all --quiet; exit $LASTEXITCODE",
                        ],
                    )?
                    .of_kind(StepKind::Secondary),
                );
            }
        }
        Platform::Other => bail!("Aucun gestionnaire pris en charge pour {}", host.label),
    }
    Ok(UpdatePlan {
        parallel_tail: host.platform == Platform::MacOS && host.tool("mas").is_some(),
        options: if matches!(
            host.platform,
            Platform::MacOS | Platform::Windows | Platform::Debian
        ) {
            vec![PlanOption::Secondary, PlanOption::Cleanup]
        } else {
            default_options()
        },
        steps,
    })
}

#[derive(Clone, Copy)]
pub enum Change {
    Install,
    Remove,
}

impl Change {
    fn choose<T>(self, install: T, remove: T) -> T {
        match self {
            Self::Install => install,
            Self::Remove => remove,
        }
    }
}

pub fn change_plan(host: &Host, change: Change, packages: &[String]) -> Result<UpdatePlan> {
    ensure!(
        !packages.is_empty()
            && packages.iter().all(|package| {
                package.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && package
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".+_:@/#-".contains(&c))
            }),
        "Utilisez des identifiants de paquets sans espaces ni options."
    );

    let label = change.choose("Installer les paquets", "Supprimer les paquets");
    let verb = change.choose("install", "remove");
    let (tool, args, privileged) = match host.platform {
        Platform::Debian => {
            ensure!(
                host.tool("nala").is_some(),
                "Nala est requis. Installez-le avec `sudo apt install nala`."
            );
            (
                "nala",
                change.choose(vec![verb], vec![verb, "--autoremove"]),
                true,
            )
        }
        Platform::Fedora => (fedora_manager(host), vec![verb], true),
        Platform::Arch => {
            let tool = aur_helper(host).unwrap_or("pacman");
            (tool, vec![change.choose("-S", "-Rs")], tool == "pacman")
        }
        Platform::MacOS => ("brew", vec![change.choose("install", "uninstall")], false),
        Platform::NixOS => ("nix", vec!["profile", verb], false),
        Platform::Windows => {
            let mut steps = Vec::new();
            for package in packages {
                let mut step = Step::new(
                    host,
                    label,
                    "winget",
                    &[
                        change.choose("install", "uninstall"),
                        "--id",
                        package,
                        "--exact",
                        "--silent",
                        "--disable-interactivity",
                    ],
                )?;
                step.interactive = true;
                steps.push(step);
            }
            return Ok(UpdatePlan {
                steps,
                parallel_tail: false,
                options: default_options(),
            });
        }
        Platform::Other => bail!("Aucun gestionnaire pris en charge pour {}", host.label),
    };

    let mut step = Step::new(host, label, tool, &args)?;
    step.args.push("--".into());
    step.args.extend(packages.iter().map(OsString::from));
    step.interactive = true;
    if privileged {
        step = step.privileged(host);
    }
    Ok(UpdatePlan {
        parallel_tail: false,
        options: if step.linux_tool().is_some() {
            vec![PlanOption::Secondary, PlanOption::Cleanup]
        } else {
            default_options()
        },
        steps: vec![step],
    })
}

pub fn catalog_plan(host: &Host, selection: &super::catalog::Selection) -> Result<UpdatePlan> {
    use super::catalog::{APPS, Source};
    let mut steps = Vec::new();
    for app in APPS.iter().filter(|a| selection.apps.contains(a.id)) {
        let Ok(source) = app.source(host) else {
            continue;
        };
        let mut step = match source {
            Source::Cask(id) => Step::new(host, app.name, "brew", &["install", "--cask", id])?,
            Source::Formula(id) => {
                Step::new(host, app.name, "brew", &["install", "--formula", id])?
            }
            Source::Winget(id) => Step::new(
                host,
                app.name,
                "winget",
                &[
                    "install",
                    "--id",
                    id,
                    "--exact",
                    "--source",
                    "winget",
                    "--silent",
                    "--disable-interactivity",
                ],
            )?,
            Source::Flatpak(id) => {
                Step::new(host, app.name, "flatpak", &["install", "flathub", id])?
            }
            Source::Native(id) => {
                let name = if host.platform == Platform::NixOS {
                    format!("nixpkgs#{id}")
                } else {
                    id.to_owned()
                };
                change_plan(host, Change::Install, &[name])?.steps.remove(0)
            }
        };
        step.label = app.name;
        step.interactive = !matches!(source, Source::Winget(_));
        steps.push(step);
    }
    ensure!(
        !steps.is_empty(),
        "Aucune application installable dans la sélection."
    );
    Ok(UpdatePlan {
        parallel_tail: false,
        options: if steps.iter().all(|s| s.linux_tool().is_some()) {
            vec![PlanOption::Secondary, PlanOption::Cleanup]
        } else {
            default_options()
        },
        steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_and_remove_plans_match_each_platform() -> Result<()> {
        let packages = vec!["ripgrep".into(), "fd".into()];
        let cases = [
            (
                Platform::Debian,
                vec!["nala", "sudo"],
                vec!["--", "nala", "install", "--", "ripgrep", "fd"],
                vec![
                    "--",
                    "nala",
                    "remove",
                    "--autoremove",
                    "--",
                    "ripgrep",
                    "fd",
                ],
                "sudo",
            ),
            (
                Platform::Fedora,
                vec!["dnf5", "sudo"],
                vec!["--", "dnf5", "install", "--", "ripgrep", "fd"],
                vec!["--", "dnf5", "remove", "--", "ripgrep", "fd"],
                "sudo",
            ),
            (
                Platform::Arch,
                vec!["paru", "pacman", "sudo"],
                vec!["-S", "--", "ripgrep", "fd"],
                vec!["-Rs", "--", "ripgrep", "fd"],
                "paru",
            ),
            (
                Platform::Arch,
                vec!["pacman", "sudo"],
                vec!["--", "pacman", "-S", "--", "ripgrep", "fd"],
                vec!["--", "pacman", "-Rs", "--", "ripgrep", "fd"],
                "sudo",
            ),
            (
                Platform::MacOS,
                vec!["brew"],
                vec!["install", "--", "ripgrep", "fd"],
                vec!["uninstall", "--", "ripgrep", "fd"],
                "brew",
            ),
            (
                Platform::NixOS,
                vec!["nix"],
                vec!["profile", "install", "--", "ripgrep", "fd"],
                vec!["profile", "remove", "--", "ripgrep", "fd"],
                "nix",
            ),
        ];
        for (platform, tools, install, remove, program) in cases {
            let host = Host::fixture(platform, &tools);
            for (change, expected) in [(Change::Install, install), (Change::Remove, remove)] {
                let plan = change_plan(&host, change, &packages)?;
                assert_eq!(plan.steps.len(), 1);
                assert_eq!(plan.steps[0].program, PathBuf::from(program));
                assert_eq!(
                    plan.steps[0].args,
                    expected.into_iter().map(OsString::from).collect::<Vec<_>>()
                );
                assert!(!plan.parallel_tail);
            }
        }
        let windows = Host::fixture(Platform::Windows, &["winget"]);
        for change in [Change::Install, Change::Remove] {
            let plan = change_plan(&windows, change, &packages)?;
            assert_eq!(plan.steps.len(), 2);
            for (step, package) in plan.steps.iter().zip(&packages) {
                assert_eq!(
                    step.args,
                    [
                        change.choose("install", "uninstall"),
                        "--id",
                        package,
                        "--exact",
                        "--silent",
                        "--disable-interactivity"
                    ]
                    .into_iter()
                    .map(OsString::from)
                    .collect::<Vec<_>>()
                );
            }
        }
        Ok(())
    }

    #[test]
    fn missing_managers_and_empty_packages_are_errors() {
        for platform in [
            Platform::Debian,
            Platform::Fedora,
            Platform::Arch,
            Platform::MacOS,
            Platform::NixOS,
            Platform::Windows,
            Platform::Other,
        ] {
            let host = Host::fixture(platform, &[]);
            assert!(change_plan(&host, Change::Install, &["ripgrep".into()]).is_err());
        }
        let host = Host::fixture(Platform::MacOS, &["brew"]);
        assert!(change_plan(&host, Change::Install, &[]).is_err());
    }

    #[test]
    fn update_plans_use_native_tools_and_absolute_flakes() -> Result<()> {
        let cases = [
            (Platform::Debian, vec!["nala", "flatpak", "sudo"], 3),
            (Platform::Fedora, vec!["dnf5", "sudo"], 1),
            (Platform::Fedora, vec!["dnf", "sudo"], 1),
            (Platform::Arch, vec!["paru", "sudo"], 1),
            (Platform::Arch, vec!["yay", "sudo"], 1),
            (Platform::Arch, vec!["pacman", "sudo"], 1),
            (Platform::NixOS, vec!["nix"], 1),
            (Platform::MacOS, vec!["brew", "mas"], 4),
            (Platform::Windows, vec!["winget", "scoop", "pwsh"], 3),
        ];
        for (platform, tools, count) in cases {
            let plan = update_plan(&Host::fixture(platform, &tools), &Packages::default())?;
            assert_eq!(plan.steps.len(), count);
            assert_eq!(plan.parallel_tail, platform == Platform::MacOS);
            assert!(
                !plan
                    .steps
                    .iter()
                    .any(|step| step.program == std::path::Path::new("apt")
                        || step.program == std::path::Path::new("apt-get"))
            );
        }
        let host = Host::fixture(Platform::NixOS, &["nix", "nixos-rebuild", "sudo"]);
        assert!(
            update_plan(
                &host,
                &Packages {
                    nix_flake: Some("relative".into())
                }
            )
            .is_err()
        );
        let root = std::env::current_dir()?.join("flake");
        let plan = update_plan(
            &host,
            &Packages {
                nix_flake: Some(root.clone()),
            },
        )?;
        assert_eq!(plan.steps.len(), 2);
        assert_eq!(
            plan.steps[0].args.last(),
            Some(&root.clone().into_os_string())
        );
        assert_eq!(plan.steps[1].args.last(), Some(&root.into_os_string()));
        Ok(())
    }
}
