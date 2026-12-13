mod debian;
pub mod fetch;
mod linux;
pub mod mac;
pub mod report;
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
    pub refresh_sayf: bool,
    unavailable: Option<String>,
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

    pub fn operation(&self) -> super::history::Kind {
        use super::history::Kind;
        if self.refresh_sayf {
            return Kind::Update;
        }
        let Some(s) = self.planned().next() else {
            return Kind::Update;
        };
        let action = if s.action() == Some("profile") {
            s.args.get(1).and_then(|v| v.to_str())
        } else {
            s.action()
        };
        match action {
            Some("uninstall" | "remove" | "-Rs" | "-R") => Kind::Remove,
            Some("install" | "-S") => Kind::Install,
            _ => Kind::Update,
        }
    }
    pub fn rights(&self) -> &'static str {
        self.rights_in(crate::config::Lang::Fr)
    }
    pub fn rights_in(&self, lang: crate::config::Lang) -> &'static str {
        if self.enabled(PlanOption::Simulation) {
            lang.text("Aucun droit requis", "No special permissions needed")
        } else if self
            .planned()
            .any(|s| s.program.file_name().is_some_and(|p| p == "sudo"))
        {
            lang.text(
                "Administrateur requis · sudo",
                "Administrator required · sudo",
            )
        } else {
            lang.text(
                "Droits administrateur possibles",
                "May need administrator access",
            )
        }
    }
    pub fn preview(&self) -> String {
        let total = self.step_count();
        let display = |arg: &std::ffi::OsStr| {
            let text = arg.to_string_lossy();
            if text
                .chars()
                .all(|c| c.is_alphanumeric() || "-.:_/@+#=".contains(c))
            {
                text.to_string()
            } else {
                format!("{arg:?}")
            }
        };
        let system = self
            .planned()
            .enumerate()
            .map(|(i, step)| {
                let command = std::iter::once(step.program.as_os_str())
                    .chain(self.args(step))
                    .map(display)
                    .collect::<Vec<_>>()
                    .join(" ");
                format!("➜ {}/{} · {}\n  {}", i + 1, total, step.label, command)
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        if !self.refresh_sayf {
            return system;
        }
        let details = if let Some(reason) = &self.unavailable {
            format!("Paquets indisponibles · {reason}")
        } else {
            system
        };
        format!("╱ Sayf · vérifier la version stable\n  sf self-update\n\n{details}")
    }
    pub fn check_sayf(&self, simulate: bool) -> Result<bool> {
        if !self.refresh_sayf {
            return Ok(false);
        }
        if simulate || self.enabled(PlanOption::Simulation) {
            println!("Sayf · sf self-update · simulation, aucun téléchargement");
            return Ok(false);
        }
        println!("  ╱ Sayf · vérification de la version stable");
        super::self_update::update(false).context("Vérification de Sayf")?;
        Ok(true)
    }
    pub fn manager_ready(&self) -> Result<()> {
        if let Some(reason) = &self.unavailable {
            bail!("Paquets indisponibles · {reason}")
        }
        Ok(())
    }

    pub fn compact_upgrade(&self) -> bool {
        self.planned().any(Step::winget_upgrade) && !self.enabled(PlanOption::Verbose)
    }

    pub fn total_actions(&self) -> usize {
        self.step_count() + usize::from(self.refresh_sayf)
    }
    pub fn step_count(&self) -> usize {
        self.planned().count()
    }

    pub fn run_in_cockpit(
        &self,
        diagnostics: &mut VecDeque<String>,
        completed: &mut usize,
        theme: Theme,
        session: &mut report::Report,
    ) -> Result<()> {
        if self.enabled(PlanOption::Simulation) {
            return Ok(());
        }
        let color = color_enabled(io::stdout().is_terminal()).then_some(theme);
        let total = self.step_count();
        for (index, step) in self.planned().enumerate() {
            diagnostics.clear();
            session.record(step.label);
            if step.winget_upgrade() && !self.enabled(PlanOption::Verbose) {
                super::winget::run(
                    &mut step.command(),
                    color,
                    io::stdout().is_terminal(),
                    diagnostics,
                    session,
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
                    let text = String::from_utf8_lossy(&line);
                    session.record(text.trim_end());
                    diagnostics.push_back(text.trim_end().into());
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
            args: {
                let mut values = args.iter().map(OsString::from).collect::<Vec<_>>();
                if tool == "apt-get"
                    && args
                        .first()
                        .is_some_and(|s| matches!(*s, "upgrade" | "update" | "install"))
                {
                    values.extend(
                        ["-o", "Acquire::Retries=3", "-o", "Acquire::Queue-Mode=host"]
                            .map(OsString::from),
                    );
                }
                values
            },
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
            return super::winget::run(
                &mut self.command(),
                color,
                tty,
                &mut VecDeque::new(),
                &mut report::Report::default(),
            );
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
    let refresh = super::self_update::included();
    match system_plan(host, config) {
        Ok(mut plan) => {
            plan.refresh_sayf = refresh;
            Ok(plan)
        }
        Err(e) if refresh => Ok(UpdatePlan {
            refresh_sayf: true,
            unavailable: Some(format!("{e:#}")),
            steps: vec![],
            parallel_tail: false,
            options: vec![],
        }),
        Err(e) => Err(e),
    }
}
fn system_plan(host: &Host, config: &Packages) -> Result<UpdatePlan> {
    let step = |label, tool, args: &[&str]| Step::new(host, label, tool, args);
    let mut steps = Vec::new();
    match host.platform {
        Platform::Debian => {
            let tool = debian::backend(host)?;
            let apt = tool == "apt-get";
            steps.push(
                step(
                    if apt {
                        "Actualiser les index APT"
                    } else {
                        "Actualiser les index Nala"
                    },
                    tool,
                    &["update"],
                )?
                .privileged(host),
            );
            let args: &[&str] = if apt {
                &["upgrade", "--with-new-pkgs", "--no-remove", "-V"]
            } else {
                &["upgrade"]
            };
            steps.push(step("Mettre à jour les paquets système", tool, args)?.privileged(host));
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
        refresh_sayf: false,
        unavailable: None,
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
            let tool = debian::backend(host)?;
            let args = if tool == "apt-get" {
                ensure!(
                    packages.iter().all(|p| p
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b".+:-".contains(&b))
                        && !p.ends_with('-')),
                    "Utilisez un nom de paquet Debian, sans chemin ni option."
                );
                change.choose(
                    vec![verb, "--no-remove", "-V"],
                    vec![verb, "--autoremove", "-V"],
                )
            } else {
                change.choose(vec![verb], vec![verb, "--autoremove"])
            };
            (tool, args, true)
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
                        "--source",
                        "winget",
                        "--silent",
                        "--disable-interactivity",
                    ],
                )?;
                step.interactive = true;
                steps.push(step);
            }
            return Ok(UpdatePlan {
                refresh_sayf: false,
                unavailable: None,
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
        refresh_sayf: false,
        unavailable: None,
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
    catalog_change(host, selection, Change::Install)
}
pub fn catalog_change(
    host: &Host,
    selection: &super::catalog::Selection,
    change: Change,
) -> Result<UpdatePlan> {
    use super::catalog::{APPS, Source};
    let verb = change.choose("install", "uninstall");
    let removing = matches!(change, Change::Remove);
    if removing {
        ensure!(
            !selection.apps.is_empty()
                && selection
                    .apps
                    .iter()
                    .all(|id| super::catalog::lookup(id).is_some_and(|a| a.source(host).is_ok())),
            "Retrait annulé · sélection incompatible"
        );
    }
    let mut steps = Vec::new();
    let mut native = std::collections::BTreeSet::new();
    let mut flatpaks = std::collections::BTreeSet::new();
    for app in APPS.iter().filter(|a| selection.apps.contains(a.id)) {
        let Ok(source) = app.source(host) else {
            continue;
        };
        let mut step = match source {
            Source::Cask(id) => Step::new(host, app.name, "brew", &[verb, "--cask", id])?,
            Source::Formula(id) => Step::new(host, app.name, "brew", &[verb, "--formula", id])?,
            Source::Winget(id) => Step::new(
                host,
                app.name,
                "winget",
                &[
                    verb,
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
                flatpaks.insert(id);
                continue;
            }
            Source::Native(id) if host.platform == Platform::Debian => {
                native.insert(id.to_string());
                continue;
            }
            Source::Native(id) => {
                let name = if host.platform == Platform::NixOS && !removing {
                    format!("nixpkgs#{id}")
                } else {
                    id.to_owned()
                };
                change_plan(host, change, &[name])?.steps.remove(0)
            }
        };
        step.label = if removing { "Désinstaller" } else { app.name };
        step.interactive = !matches!(source, Source::Winget(_));
        steps.push(step);
    }
    if !native.is_empty() {
        steps.extend(change_plan(host, change, &native.into_iter().collect::<Vec<_>>())?.steps);
    }
    if !flatpaks.is_empty() {
        let mut step = Step::new(
            host,
            "Applications Flatpak",
            "flatpak",
            if removing {
                &["uninstall"]
            } else {
                &["install", "flathub"]
            },
        )?;
        step.args.extend(flatpaks.into_iter().map(OsString::from));
        step.interactive = true;
        steps.push(step);
    }
    ensure!(
        !steps.is_empty(),
        "Aucune application installable dans la sélection."
    );
    Ok(UpdatePlan {
        refresh_sayf: false,
        unavailable: None,
        parallel_tail: false,
        options: if removing {
            vec![PlanOption::Secondary]
        } else if steps.iter().all(|s| s.linux_tool().is_some()) {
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
                        "--source",
                        "winget",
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

#[cfg(test)]
mod maintenance_tests {
    use super::*;
    #[test]
    fn apt_is_optional_for_existing_nala_systems_and_native_requests_are_grouped() -> Result<()> {
        let deb = Host::fixture(Platform::Debian, &["apt-get", "sudo"]);
        let plan = update_plan(&deb, &Packages::default())?;
        assert!(plan.compact_linux());
        assert!(
            plan.preview()
                .contains("sudo -- apt-get upgrade --with-new-pkgs --no-remove")
        );
        assert!(!plan.preview().contains("-y "));
        let mut selection = super::super::catalog::Selection::new();
        selection
            .apps
            .extend(["vlc".to_owned(), "git".into(), "paintnet".into()]);
        let install = catalog_plan(&deb, &selection)?;
        assert_eq!(install.step_count(), 1);
        assert!(install.preview().contains(
            "install --no-remove -V -o Acquire::Retries=3 -o Acquire::Queue-Mode=host -- git vlc"
        ));
        assert!(!install.preview().contains("paintnet"));
        assert!(!install.refresh_sayf);
        let mut remove = change_plan(&deb, Change::Remove, &["vlc".into()])?;
        assert!(remove.preview().contains("--autoremove"));
        remove.toggle(PlanOption::Cleanup);
        assert!(!remove.preview().contains("--autoremove"));
        assert!(change_plan(&deb, Change::Install, &["foo-".into()]).is_err());
        Ok(())
    }
}
