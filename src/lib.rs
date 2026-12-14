mod config;
mod i18n;
mod modules;
mod os;
mod terminal;
mod ui;
mod vf;

use anyhow::{Context, Result, ensure};
use clap::{CommandFactory, Parser, Subcommand, ValueEnum, error::ErrorKind};
use std::{
    io::{self, IsTerminal, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

#[derive(Clone, Copy, ValueEnum)]
enum ColorMode {
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, ValueEnum)]
enum VfChoice {
    On,
    Off,
    Mixte,
    Strict,
    Shell,
}

#[derive(Clone, Copy, ValueEnum)]
enum VfShell {
    Bash,
    Zsh,
    #[value(alias = "pwsh")]
    Powershell,
}

#[derive(Parser)]
#[command(
    version,
    about = "Sayf · Les utilitaires du terminal en un seul binaire"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Télécharger des paquets Debian en parallèle sans installation
    Fetch {
        #[arg(required = true)]
        paquets: Vec<String>,
        #[arg(short, long, default_value = "sayf-downloads")]
        directory: PathBuf,
        /// Comparer les temps de réponse de miroirs publics compatibles
        #[arg(long)]
        fast: bool,
        #[arg(long)]
        dry_run: bool,
    },
    /// Consulter les dernières opérations sans données privées
    #[command(visible_alias = "history")]
    H {
        #[arg(long,default_value_t=20,value_parser=clap::value_parser!(u16).range(1..=200))]
        limit: u16,
    },
    /// Sauvegarder les réglages visuels dans un nouveau fichier
    Backup { fichier: PathBuf },
    /// Prévisualiser un profil visuel, puis le restaurer avec --apply
    Restore {
        fichier: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// Rétablir les réglages par défaut (aperçu sans --apply)
    Reset {
        /// Limiter la réinitialisation à l’affichage
        #[arg(long)]
        display_only: bool,
        /// Appliquer les changements présentés
        #[arg(long)]
        apply: bool,
    },
    /// Revenir à la génération précédente du profil Nix
    Undo {
        #[arg(long)]
        apply: bool,
    },
    /// Ouvrir le menu linéaire en texte simple
    Simple,
    /// Modifier un fichier texte UTF-8 dans le terminal
    E { fichier: PathBuf },
    /// Analyser le poids des dossiers et ouvrir la vue interactive
    Du {
        #[arg(default_value = ".")]
        chemin: PathBuf,
        #[arg(long)]
        once: bool,
        /// Compter les blocs alloués une fois par inode sous Unix
        #[arg(long)]
        allocated: bool,
        /// Afficher les N plus grandes entrées et quitter
        #[arg(long)]
        top: Option<usize>,
    },
    /// Classer les dossiers enregistrés et retrouver leur chemin
    Z {
        #[arg(long, conflicts_with = "query")]
        add: Option<PathBuf>,
        #[arg(long,conflicts_with_all=["add","query"])]
        init: Option<String>,
        query: Vec<String>,
    },
    /// Afficher les commandes et simuler le plan APT avec les index actuels
    Plan,
    /// Mettre à jour Sayf depuis la dernière version stable
    SelfUpdate {
        #[arg(long, hide = true)]
        background: bool,
    },
    /// Suggérer une commande Sayf et un aperçu à partir d’une demande
    #[command(visible_alias = "?")]
    Ask {
        request: Vec<String>,
        /// Dossier à examiner pour un aperçu sur fichiers
        #[arg(long)]
        directory: Option<PathBuf>,
        /// Préfixe du renommage chronologique
        #[arg(long, requires = "directory")]
        prefix: Option<String>,
        /// Expression régulière à appliquer aux noms de fichiers
        #[arg(long, requires = "directory")]
        select: Option<String>,
    },

    /// Activer, désactiver ou consulter le mode de commandes en français
    #[command(name = "fr", alias = "vf")]
    Vf {
        #[arg(value_enum)]
        mode: Option<VfChoice>,
        #[arg(long, value_enum)]
        shell: Option<VfShell>,
    },
    /// Afficher une fiche système et la configuration active
    Info {
        /// Une ligne sans chemins privés
        #[arg(long)]
        short: bool,
    },
    /// Vérifier les outils et le plan de mise à jour
    Doctor {
        /// Consulter les mises à jour disponibles sur les gestionnaires compatibles
        #[arg(long)]
        updates: bool,
    },
    /// Générer un script d’autocomplétion pour le shell indiqué
    Completions { shell: clap_complete::Shell },

    /// Afficher ou enregistrer la langue
    Lang {
        #[arg(value_enum)]
        lang: Option<config::Lang>,
    },
    /// Afficher ou enregistrer le thème
    Theme {
        #[arg(value_enum)]
        theme: Option<config::Theme>,
    },
    /// Mettre à jour les paquets de la plateforme
    U {
        /// Afficher le plan sans exécuter de commande
        #[arg(long)]
        dry_run: bool,
        /// Afficher la sortie du gestionnaire
        #[arg(long, short)]
        verbose: bool,
    },
    /// Ouvrir le catalogue ou installer des paquets
    I {
        #[arg(num_args = 1..)]
        paquets: Vec<String>,
        /// Afficher le plan sans exécuter de commande
        #[arg(long, requires = "paquets")]
        dry_run: bool,
        /// Afficher la sortie du gestionnaire
        #[arg(long, short, requires = "paquets")]
        verbose: bool,
    },
    /// Supprimer un paquet
    Rm {
        #[arg(required = true, num_args = 1..)]
        paquets: Vec<String>,
        /// Afficher le plan sans exécuter de commande
        #[arg(long)]
        dry_run: bool,
        /// Afficher la sortie du gestionnaire
        #[arg(long, short)]
        verbose: bool,
    },
    /// Lister les fichiers
    L {
        chemin: Option<PathBuf>,
        /// Inclure les entrées masquées
        #[arg(short, long)]
        all: bool,
        /// Afficher les tailles, les types et le statut Git, même dans un pipe
        #[arg(short, long)]
        long: bool,
        /// Afficher les fichiers et sous-dossiers en arbre
        #[arg(short, long)]
        tree: bool,
    },
    /// Lire un fichier
    C {
        fichier: PathBuf,
        /// Numéroter les lignes, même si la sortie est redirigée
        #[arg(short, long)]
        number: bool,
        /// Copier les octets du fichier tels quels
        #[arg(long, conflicts_with_all = ["number", "git"])]
        plain: bool,
        /// Afficher les changements par rapport au dernier commit Git
        #[arg(long)]
        git: bool,
        /// Coloration syntaxique (NO_COLOR reste prioritaire)
        #[arg(long, value_enum, default_value = "auto")]
        color: ColorMode,
    },
    /// Chercher par nom et contenu
    F {
        motif: String,
        chemin: Option<PathBuf>,
        /// Inclure les entrées masquées
        #[arg(long)]
        hidden: bool,
        /// Ignorer la casse des lettres
        #[arg(short = 'i', long)]
        ignore_case: bool,
        /// Rechercher le texte tel qu’il est saisi
        #[arg(long)]
        literal: bool,
        /// Limiter la recherche aux fichiers d’une extension, par exemple txt
        #[arg(long = "ext", value_name = "EXTENSION")]
        extension: Option<String>,
        /// Chercher uniquement dans les noms
        #[arg(long, conflicts_with = "content")]
        names: bool,
        /// Chercher uniquement dans les lignes
        #[arg(long)]
        content: bool,
        /// Compter les résultats sans imprimer leur contenu
        #[arg(long, short)]
        count: bool,
        /// Exclure un motif de chemin (répétable)
        #[arg(long, short = 'x')]
        exclude: Vec<String>,
        /// Profondeur maximale
        #[arg(long)]
        depth: Option<usize>,
        /// Arrêter après ce nombre de résultats
        #[arg(long, short = 'm')]
        limit: Option<usize>,
    },
    /// Afficher le moniteur système
    S {
        /// Afficher les cinq processus en tête
        #[arg(long, conflicts_with = "disks")]
        top: bool,
        /// Classer les processus par mémoire
        #[arg(long, requires = "top")]
        memory: bool,
        /// Classer les volumes par espace disponible
        #[arg(long)]
        disks: bool,
        /// Afficher un seul relevé, adapté aux redirections
        #[arg(long)]
        once: bool,
        /// Intervalle de rafraîchissement, en millisecondes
        #[arg(long, default_value_t = 1000, value_parser = clap::value_parser!(u64).range(250..=60000))]
        interval: u64,
    },
}

pub fn main() -> ExitCode {
    match parse_cli().and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if error
                .downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
            {
                return ExitCode::SUCCESS;
            }
            let lang = config::load(false).map_or(config::Lang::Fr, |c| c.lang);
            eprintln!("✗ {}", i18n::diagnostic(lang, &format!("{error:#}")));
            ExitCode::FAILURE
        }
    }
}

fn parse_cli() -> Result<Cli> {
    let mut args: Vec<_> = std::env::args_os().collect();
    #[cfg(windows)]
    if let Some(program) = args.first_mut()
        && let Some(name) = std::path::Path::new(&*program).file_stem()
    {
        *program = name.to_owned();
    }
    normalize_help(&mut args);
    let name = args.get(1).and_then(|arg| arg.to_str()).unwrap_or_default();
    let error = match Cli::try_parse_from(&args) {
        Ok(cli) => {
            if let Some(french) = vf::required_french(name, config::VfMode::Strict)
                && config::load(false)?.vf_mode == config::VfMode::Strict
            {
                anyhow::bail!("Mode FR strict actif. Utilisez `sf {french}`.");
            }
            return Ok(cli);
        }
        Err(error) if error.kind() == ErrorKind::DisplayHelp => exit_help(error, &args),
        Err(error) if error.kind() == ErrorKind::InvalidSubcommand => error,
        Err(error) => error.exit(),
    };
    if name == "help" {
        exit_help(error, &args);
    }
    if Cli::command().find_subcommand(name).is_some() {
        error.exit();
    }
    let config = config::load(false)?;
    let localized = vf::resolve(name, config.lang, config.vf_mode).map(|name| [name.to_owned()]);
    let expansion = localized
        .as_ref()
        .map(|name| name.as_slice())
        .or_else(|| config.aliases.get(name).map(Vec::as_slice))
        .unwrap_or_else(|| error.exit());
    ensure!(
        expansion
            .first()
            .is_some_and(|command| !command.is_empty() && !command.starts_with('-')),
        "L’alias « {name} » doit commencer par une commande Sayf"
    );
    let expanded: Vec<_> = args[..1]
        .iter()
        .cloned()
        .chain(expansion.iter().map(std::ffi::OsString::from))
        .chain(args[2..].iter().cloned())
        .collect();
    match Cli::try_parse_from(&expanded) {
        Ok(cli) => Ok(cli),
        Err(error) if error.kind() == ErrorKind::InvalidSubcommand => {
            anyhow::bail!("L’alias « {name} » doit cibler une commande intégrée de Sayf : {error}")
        }
        Err(error) if error.kind() == ErrorKind::DisplayHelp => exit_help(
            error,
            if localized.is_some() {
                &args
            } else {
                &expanded
            },
        ),
        Err(error) => error.exit(),
    }
}

fn normalize_help(args: &mut [std::ffi::OsString]) {
    if args.get(1).is_some_and(|arg| arg == "aide") {
        let target = args.get(2).and_then(|arg| arg.to_str());
        let is_command = target.is_none_or(|name| {
            name.starts_with('-')
                || Cli::command().find_subcommand(name).is_some()
                || vf::known_alias(name)
        });
        args[1] = if is_command { "help" } else { "ask" }.into();
    }
    if let Some(name) = args.get(1).and_then(|arg| arg.to_str())
        && config::Lang::ALL
            .into_iter()
            .any(|lang| vf::help_name(lang) == name)
        && config::load(false).is_ok_and(|config| vf::help_name(config.lang) == name)
    {
        args[1] = "help".into();
    }
    for arg in args.iter_mut().skip(1).take_while(|arg| *arg != "--") {
        if arg == "--aide" {
            *arg = "--help".into();
        }
    }
}

fn exit_help(error: clap::Error, args: &[std::ffi::OsString]) -> ! {
    let config = config::load(false).unwrap_or_default();
    let command = i18n::help(Cli::command(), config.lang);
    let target_index = if args.get(1).is_some_and(|arg| arg == "help") {
        2
    } else {
        1
    };
    let target = args
        .get(target_index)
        .and_then(|arg| arg.to_str())
        .unwrap_or_default();
    if let Err(help) = vf::command_names(command, config.lang, config.vf_mode, Some(target))
        .try_get_matches_from(args)
        && help.kind() == ErrorKind::DisplayHelp
    {
        if config.lang != config::Lang::En {
            let text = i18n::help_text(config.lang, &help.to_string());
            let result = io::stdout().lock().write_all(text.as_bytes());
            std::process::exit(i32::from(
                result.is_err_and(|e| e.kind() != io::ErrorKind::BrokenPipe),
            ));
        }
        help.exit();
    }
    error.exit();
}

fn run(cli: Cli) -> Result<()> {
    use modules::history::{Kind, Session};
    let op = match &cli.command {
        Some(Action::U { dry_run: false, .. }) => Some(Kind::Update),
        Some(Action::I {
            paquets,
            dry_run: false,
            ..
        }) if !paquets.is_empty() => Some(Kind::Install),
        Some(Action::Rm { dry_run: false, .. }) => Some(Kind::Remove),
        Some(Action::Fetch { dry_run: false, .. }) => Some(Kind::Download),
        Some(Action::Undo { apply: true }) => Some(Kind::Rollback),
        _ => None,
    };
    let session = op.and_then(Session::begin);
    let status = dispatch(cli);
    if let Some(record) = session {
        record.finish(status.is_ok());
    }
    status
}
fn dispatch(cli: Cli) -> Result<()> {
    if let Some(Action::SelfUpdate { background }) = cli.command {
        return modules::self_update::update(background);
    }
    if let Some(Action::Completions { shell }) = cli.command {
        let name = std::env::args_os()
            .next()
            .and_then(|path| PathBuf::from(path).file_stem()?.to_str().map(str::to_owned))
            .unwrap_or_else(|| "sf".into());
        let config = config::load(false)?;
        let mut command = vf::command_names(Cli::command(), config.lang, config.vf_mode, None);
        clap_complete::generate(shell, &mut command, name, &mut io::stdout().lock());
        return Ok(());
    }
    let dry_run = matches!(
        &cli.command,
        Some(
            Action::Fetch { dry_run: true, .. }
                | Action::U { dry_run: true, .. }
                | Action::I { dry_run: true, .. }
                | Action::Rm { dry_run: true, .. }
        )
    );
    let config = config::load(
        !dry_run
            && !matches!(
                &cli.command,
                Some(
                    Action::H { .. }
                        | Action::Backup { .. }
                        | Action::Restore { .. }
                        | Action::Reset { .. }
                        | Action::Undo { .. }
                        | Action::Z { .. }
                        | Action::Theme { .. }
                        | Action::Lang { .. }
                        | Action::Info { .. }
                        | Action::Plan
                        | Action::Simple
                        | Action::Doctor { .. }
                        | Action::Vf { .. }
                        | Action::Ask { .. }
                )
            ),
    )?;
    let modules = &config.modules;
    match cli.command {
        Some(Action::Completions { .. } | Action::SelfUpdate { .. }) => unreachable!(),
        Some(Action::Vf { mode, shell }) => {
            ensure!(
                shell.is_none() || matches!(mode, Some(VfChoice::Shell)),
                "--shell s’utilise avec sf fr shell"
            );

            use config::VfMode;
            let active = match mode {
                Some(VfChoice::Shell) => {
                    let shell = shell.unwrap_or(if cfg!(windows) {
                        VfShell::Powershell
                    } else {
                        VfShell::Bash
                    });
                    print!(
                        "{}",
                        match shell {
                            VfShell::Bash | VfShell::Zsh => vf::SHELL,
                            VfShell::Powershell => vf::POWERSHELL,
                        }
                    );
                    return Ok(());
                }
                Some(VfChoice::On | VfChoice::Mixte) => VfMode::Mixte,
                Some(VfChoice::Strict) => VfMode::Strict,
                Some(VfChoice::Off) => VfMode::Off,
                None => config.vf_mode,
            };
            if mode.is_some() {
                config::set_vf(active)?;
            }
            println!("{}", active.name());
            Ok(())
        }
        Some(Action::Ask {
            request,
            directory,
            prefix,
            select,
        }) => {
            if let Some(directory) = directory {
                println!(
                    "{}",
                    modules::assistant::preview_files(
                        &request.join(" "),
                        &directory,
                        prefix.as_deref(),
                        select.as_deref(),
                        config.lang,
                    )?
                );
                return Ok(());
            }
            if request.is_empty() && io::stdin().is_terminal() && io::stdout().is_terminal() {
                ui::assistant(&os::Host::detect()?, &config)
            } else {
                println!(
                    "{}",
                    modules::assistant::suggest(&request.join(" "), config.lang, config.vf_mode)
                );
                Ok(())
            }
        }
        Some(Action::E { fichier }) => {
            ensure!(modules.files, "Module files désactivé");
            ui::edit::run(fichier, None, &config).map(|_| ())
        }
        Some(Action::Fetch {
            paquets,
            directory,
            fast,
            dry_run,
        }) => {
            ensure!(modules.pkg, "Module paquets désactivé");
            modules::pkg::fetch::run(&os::Host::detect()?, &paquets, &directory, fast, dry_run)
        }
        Some(Action::H { limit }) => {
            let lines = modules::history::lines(limit.into(), config.lang)?;
            if lines.is_empty() {
                println!(
                    "{}",
                    config
                        .lang
                        .text("Aucune opération enregistrée", "No operations recorded")
                );
            }
            for line in lines {
                println!("{line}");
            }
            Ok(())
        }
        Some(Action::Backup { fichier }) => modules::profile::save(&config, &fichier),
        Some(Action::Restore { fichier, apply }) => modules::profile::restore(&fichier, apply),
        Some(Action::Reset {
            display_only,
            apply,
        }) => {
            let scope = if display_only {
                config::ResetScope::Display
            } else {
                config::ResetScope::Cockpit
            };
            modules::profile::reset(config.lang, scope, apply)
        }
        Some(Action::Undo { apply }) => {
            ensure!(modules.pkg, "Module paquets désactivé");
            let host = os::Host::detect()?;
            ensure!(
                host.platform == os::Platform::NixOS && config.packages.nix_flake.is_none(),
                "Retour automatique disponible pour un profil utilisateur Nix uniquement. Consultez sf h pour le bilan."
            );
            let nix = host.tool("nix").context("Nix introuvable")?;
            println!("Profil Nix de l’utilisateur · nix profile rollback");
            if apply {
                ensure!(
                    std::process::Command::new(nix)
                        .args(["profile", "rollback"])
                        .status()?
                        .success(),
                    "Retour Nix interrompu"
                );
            } else {
                println!(
                    "Vérifiez la génération avec nix profile history, puis utilisez sf undo --apply"
                );
            }
            Ok(())
        }
        Some(Action::Z { add, query, init }) => {
            ensure!(modules.files, "Module files désactivé");
            if let Some(shell) = init {
                return modules::jump::init(&shell);
            }
            modules::jump::run(add, query)
        }
        Some(Action::Du {
            chemin,
            once,
            allocated,
            top,
        }) => {
            ensure!(modules.files, "Module files désactivé");
            if allocated
                || top.is_some()
                || once
                || !io::stdout().is_terminal()
                || !io::stdin().is_terminal()
            {
                let mut stats = modules::usage::Usage::measure(
                    &chemin,
                    &std::sync::atomic::AtomicBool::new(false),
                    allocated,
                )?;
                if let Some(n) = top {
                    stats.entries.truncate(n);
                }
                stats.write(&mut io::stdout().lock())
            } else {
                ui::space::browse(chemin, &config)
            }
        }
        Some(Action::Plan) => {
            ensure!(modules.pkg, "Le module pkg est désactivé");
            modules::pkg::update_plan(&os::Host::detect()?, &config.packages)?
                .inspect(&mut io::stdout().lock())
        }
        Some(Action::Simple) => ui::linear::run(&os::Host::detect()?, &config),
        Some(Action::Info { short }) => {
            let host = os::Host::detect()?;
            if short {
                println!(
                    "Sayf {} · {} · {} · {} · {}",
                    env!("CARGO_PKG_VERSION"),
                    host.label.escape_debug(),
                    std::env::consts::ARCH,
                    config.theme.name(),
                    config.lang.name()
                );
                return Ok(());
            }
            let tty = io::stdout().is_terminal();
            let wide = tty && crossterm::terminal::size().is_ok_and(|(width, _)| width >= 64);
            let color = tty
                && terminal::truecolor()
                && !ui::theme::no_color()
                && config.theme.allows_color();
            println!(
                "{}",
                modules::diagnostics::info(&host, &config, wide, color)
            );
            Ok(())
        }
        Some(Action::Doctor { updates }) => modules::diagnostics::doctor(
            &os::Host::detect()?,
            &config,
            updates,
            io::stdout().lock(),
        ),
        Some(Action::Lang { lang }) => {
            if let Some(lang) = lang {
                config::set_lang(lang)?;
            }
            println!("{}", lang.unwrap_or(config.lang).name());
            Ok(())
        }
        Some(Action::Theme { theme }) => {
            let active = match theme {
                Some(theme) => {
                    config::set_theme(theme)?;
                    theme
                }
                None => config.theme,
            };
            println!("{}", active.name());
            Ok(())
        }
        None => {
            ensure!(
                io::stdin().is_terminal() && io::stdout().is_terminal(),
                "Le Cockpit requiert un terminal interactif. Lancez `sf --help` pour voir les commandes."
            );
            modules::self_update::check_on_start();
            ui::run(&os::Host::detect()?, &config)
        }
        Some(Action::U { dry_run, verbose }) => {
            ensure!(modules.pkg, "Le module pkg est désactivé dans config.toml");
            let host = os::Host::detect()?;
            let plan = modules::pkg::update_plan(&host, &config.packages)?;
            let refresh = plan.check_sayf(dry_run);
            if let Err(e) = &refresh {
                eprintln!("! {e:#} · la mise à jour des paquets continue.");
            }
            plan.manager_ready()?;
            if !dry_run && !verbose && io::stdout().is_terminal() && plan.mac_tasks().is_some() {
                ui::updates::run(&plan, &config, false)?;
                return refresh.map(|_| ());
            }
            println!(
                "{} · {}",
                if dry_run {
                    "Simulation"
                } else {
                    "Mise à jour"
                },
                host.label
            );
            plan.run(dry_run, verbose, config.theme)?;
            refresh.map(|_| ())
        }
        Some(Action::I {
            ref paquets,
            dry_run,
            verbose,
        }) if paquets.is_empty() => {
            ensure!(modules.pkg, "Module paquets désactivé");
            ensure!(
                !dry_run && !verbose && io::stdin().is_terminal() && io::stdout().is_terminal(),
                "Indiquez un paquet ou ouvrez le catalogue avec sf i dans un terminal."
            );
            ui::catalog(&os::Host::detect()?, &config)
        }
        Some(Action::I {
            paquets,
            dry_run,
            verbose,
        }) => package_change(
            &config,
            modules::pkg::Change::Install,
            &paquets,
            dry_run,
            verbose,
        ),
        Some(Action::Rm {
            paquets,
            dry_run,
            verbose,
        }) => package_change(
            &config,
            modules::pkg::Change::Remove,
            &paquets,
            dry_run,
            verbose,
        ),
        Some(Action::L {
            chemin,
            all,
            long,
            tree,
        }) => {
            ensure!(
                modules.files,
                "Le module files est désactivé dans config.toml"
            );
            let stdout = io::stdout();
            modules::files::list(
                chemin.as_deref().unwrap_or(std::path::Path::new(".")),
                modules::files::ListOptions {
                    all,
                    detailed: long || stdout.is_terminal(),
                    tree,
                    color: terminal::color_enabled(stdout.is_terminal()).then_some(config.theme),
                },
                stdout.lock(),
            )
        }
        Some(Action::C {
            fichier,
            number,
            plain,
            git,
            color,
        }) => {
            ensure!(
                modules.files,
                "Le module files est désactivé dans config.toml"
            );
            let stdout = io::stdout();
            modules::files::read(
                &fichier,
                !plain && (number || git || stdout.is_terminal()),
                !plain
                    && !ui::theme::no_color()
                    && match color {
                        ColorMode::Auto => stdout.is_terminal(),
                        ColorMode::Always => true,
                        ColorMode::Never => false,
                    },
                !plain && (git || stdout.is_terminal()),
                config.theme,
                stdout.lock(),
            )
        }
        Some(Action::F {
            motif,
            chemin,
            hidden,
            ignore_case,
            literal,
            extension,
            names,
            content,
            count,
            exclude,
            depth,
            limit,
        }) => {
            ensure!(
                modules.search,
                "Le module search est désactivé dans config.toml"
            );
            let stdout = io::stdout();
            let pattern = if literal {
                regex::escape(&motif)
            } else {
                motif
            };
            modules::search::find(
                &pattern,
                chemin.as_deref().unwrap_or(std::path::Path::new(".")),
                modules::search::Filters {
                    hidden,
                    ignore_case,
                    extension: extension.as_deref(),
                    names,
                    content,
                    count,
                    exclude,
                    depth,
                    limit,
                },
                terminal::color_enabled(stdout.is_terminal()).then_some(config.theme),
                stdout,
            )
        }
        Some(Action::S {
            once,
            interval,
            top,
            memory,
            disks,
        }) => {
            ensure!(modules.sys, "Le module sys est désactivé dans config.toml");
            let interval = Duration::from_millis(interval);
            if top || disks {
                return modules::sys::summary(top, memory, config.lang, &mut io::stdout().lock());
            }
            if once || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                let mut monitor = modules::sys::Monitor::new();
                std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
                monitor.sample().write(config.lang, io::stdout().lock())
            } else {
                ui::monitor(&config, interval)
            }
        }
    }
}

fn package_change(
    config: &config::Config,
    change: modules::pkg::Change,
    packages: &[String],
    dry_run: bool,
    verbose: bool,
) -> Result<()> {
    ensure!(
        config.modules.pkg,
        "Le module pkg est désactivé dans config.toml"
    );
    let host = os::Host::detect()?;
    let plan = modules::pkg::change_plan(&host, change, packages)?;
    if dry_run {
        println!("Simulation · {}", host.label);
    }
    plan.run(dry_run, verbose, config.theme)
}
