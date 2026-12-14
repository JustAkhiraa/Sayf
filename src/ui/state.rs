use super::{explorer::Explorer, reader_search::ReaderSearch, widgets::safe_text};
use crate::{
    config::{Config, Lang, Module, Theme, VfMode},
    modules::{assistant, diagnostics, files, pkg, search, sys},
    os::Host,
};
use anyhow::Result;
use crossterm::event::{
    self, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
};
use ratatui::{layout::Rect, text::Line, widgets::ListState};
use std::{
    collections::VecDeque,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub(super) const ITEMS: [&str; 9] = [
    "Mettre à jour",
    "Installer",
    "Supprimer",
    "Lister les fichiers",
    "Lire un fichier",
    "Rechercher",
    "Moniteur système",
    "Paramètres",
    "À propos",
];

pub(super) const HELP: [&str; 9] = [
    "Prévisualiser les mises à jour des paquets avant de les lancer.",
    "Installer un ou plusieurs paquets avec le gestionnaire de cet ordinateur.",
    "Prévisualiser puis supprimer les paquets choisis.",
    "Parcourir les noms, tailles et états Git d’un dossier.",
    "Ouvrir un fichier avec ses numéros de ligne.",
    "Chercher une expression dans les noms et le contenu du dossier courant.",
    "Suivre le CPU, la mémoire, les disques et les interfaces réseau.",
    "Activer les modules, choisir la langue et personnaliser le Cockpit.",
    "Consulter la fiche système et la configuration active.",
];

pub(super) const SETTINGS_KEYS: [char; 10] = ['l', 't', 'v', '1', '2', '3', '4', 'g', ',', 'r'];

pub(super) fn menu_items(lang: Lang) -> [&'static str; 9] {
    let english = [
        "Update",
        "Install",
        "Remove",
        "List files",
        "Read a file",
        "Search",
        "System monitor",
        "Settings",
        "About",
    ];
    std::array::from_fn(|index| lang.text(ITEMS[index], english[index]))
}

pub(super) fn menu_help(lang: Lang) -> [&'static str; 9] {
    let english = [
        "Preview package updates before running them.",
        "Install one or more packages with the system package manager.",
        "Preview and remove the selected packages.",
        "Browse file names, sizes and Git status.",
        "Open a file with line numbers.",
        "Search names and file contents in the current folder.",
        "Monitor CPU, memory, disks and network interfaces.",
        "Enable modules, choose a language and customize the Cockpit.",
        "View system and configuration information.",
    ];
    std::array::from_fn(|index| lang.text(HELP[index], english[index]))
}

#[derive(Clone, Copy)]
pub(super) enum InputKind {
    Assistant,
    Diff,
    Tree,
    Details,
    Install,
    Remove,
    List,
    Read,
    Search,
}

impl InputKind {
    pub(super) fn title(self, lang: Lang) -> &'static str {
        match self {
            Self::Assistant => "Assistant",
            Self::Diff => "Diff Git",
            Self::Tree => lang.text("Arborescence", "Directory tree"),
            Self::Details => lang.text("Détails des fichiers", "File details"),
            Self::Install => lang.text("Installer des paquets", "Install packages"),
            Self::Remove => lang.text("Supprimer des paquets", "Remove packages"),
            Self::List => lang.text("Lister un dossier", "List a directory"),
            Self::Read => lang.text("Lire un fichier", "Read a file"),
            Self::Search => lang.text("Rechercher", "Search"),
        }
    }

    pub(super) fn help(self, lang: Lang) -> &'static str {
        match self {
            Self::Assistant => lang.text(
                "Décrivez une action · exemple : voir la RAM",
                "Describe an action, for example: show RAM",
            ),
            Self::Diff => lang.text(
                "Sélectionnez un fichier suivi par Git.",
                "Select a file tracked by Git.",
            ),
            Self::Install | Self::Remove => lang.text(
                "Noms des paquets, séparés par des espaces · exemple : ripgrep fd",
                "Space-separated package names, for example: ripgrep fd",
            ),
            Self::List | Self::Tree | Self::Details => lang.text(
                "Chemin du dossier · laisser vide pour le dossier courant",
                "Directory path. Leave empty for the current directory.",
            ),
            Self::Read => lang.text(
                "Chemin du fichier · les espaces font partie du chemin",
                "File path. Spaces are part of the path.",
            ),
            Self::Search => lang.text(
                "Expression régulière · recherche dans le dossier courant, hors fichiers masqués",
                "Regular expression. Search the current directory, excluding hidden files.",
            ),
        }
    }

    pub(super) fn field(self, lang: Lang) -> &'static str {
        match self {
            Self::Assistant => lang.text("Que voulez-vous faire ?", "What would you like to do?"),
            Self::Install | Self::Remove => {
                lang.text("Paquets à sélectionner", "Packages to select")
            }
            Self::List | Self::Tree | Self::Details => {
                lang.text("Dossier à ouvrir", "Folder to open")
            }
            Self::Read | Self::Diff => lang.text("Fichier à ouvrir", "File to open"),
            Self::Search => lang.text("Mot ou motif à chercher", "Word or pattern to find"),
        }
    }
}

pub(super) struct LiveSystem {
    pub(super) inspect: super::tools::Inspect,
    monitor: sys::Monitor,
    pub(super) snapshot: Option<sys::Snapshot>,
    next: Instant,
    pub(super) interval: Duration,
    pub(super) section: sys::Section,
    pub(super) paused: bool,
    pub(super) scroll: u16,
    pub(super) horizontal: u16,
    pub(super) cpu_history: VecDeque<u64>,
    pub(super) memory_history: VecDeque<u64>,
}

impl LiveSystem {
    pub(super) fn new(interval: Duration) -> Self {
        Self {
            inspect: Default::default(),
            monitor: sys::Monitor::new(),
            snapshot: None,
            next: Instant::now() + sysinfo::MINIMUM_CPU_UPDATE_INTERVAL,
            interval,
            section: sys::Section::All,
            paused: false,
            scroll: 0,
            horizontal: 0,
            cpu_history: VecDeque::new(),
            memory_history: VecDeque::new(),
        }
    }

    pub(super) fn refresh(&mut self) {
        if !self.paused && Instant::now() >= self.next {
            let snapshot = self.monitor.sample();
            let samples = [
                (&mut self.cpu_history, snapshot.cpu.clamp(0.0, 100.0) as u64),
                (
                    &mut self.memory_history,
                    sys::percent(snapshot.memory_used, snapshot.memory_total),
                ),
            ];
            for (history, value) in samples {
                if history.len() >= 60 {
                    history.pop_front();
                }
                history.push_back(value);
            }
            self.inspect.record(
                [
                    snapshot.cpu as u64,
                    sys::percent(snapshot.memory_used, snapshot.memory_total),
                ],
                Instant::now(),
            );
            self.inspect.cores = self.monitor.cores();
            if self.inspect.zoom == Some('p') {
                self.inspect.processes = self.monitor.top(self.inspect.memory_first);
            }
            self.snapshot = Some(snapshot);
            self.next = Instant::now() + self.interval;
        }
    }
}

pub(super) fn palette_matches(
    query: &str,
    lang: Lang,
) -> impl Iterator<Item = (usize, &'static str)> + '_ {
    let query = query.to_lowercase();
    menu_items(lang)
        .into_iter()
        .enumerate()
        .filter(move |(_, title)| title.to_lowercase().contains(&query))
}

pub(super) struct SearchResults {
    pub(super) hits: Vec<search::Hit>,
    pub(super) selection: ListState,
    pub(super) limited: bool,
    pub(super) recent: bool,
    query: Option<String>,
}

impl SearchResults {
    fn new(hits: Vec<search::Hit>, limited: bool, recent: bool) -> Self {
        let selection = ListState::default().with_selected((!hits.is_empty()).then_some(0));
        Self {
            hits,
            selection,
            limited,
            recent,
            query: None,
        }
    }
}

pub(super) enum WorkerOutput {
    Text(String),
    Code(String),
    SearchExcerpt { text: String, line: Option<usize> },
    Matches(SearchResults),
}

pub(super) enum View {
    Catalog,
    Menu,
    Settings,
    Themes(super::theme::Picker),
    Languages(ListState),
    Favorites(ListState),
    Explorer(Explorer),
    SearchResults(SearchResults),
    Palette {
        query: String,
        cursor: usize,
    },
    Input {
        kind: InputKind,
        value: String,
        error: Option<String>,
    },
    Output {
        title: String,
        lines: Vec<String>,
        scroll: u16,
        horizontal: u16,
        wrap: bool,
        reader: bool,
        last_top: u16,
        matched_line: Option<usize>,
        locate_match: bool,
        narrow: bool,
        numbered: bool,
        search: ReaderSearch,
    },
    Confirm {
        plan: pkg::UpdatePlan,
        scroll: u16,
        horizontal: u16,
    },
    Loading {
        kind: InputKind,
        value: String,
        receiver: mpsc::Receiver<std::result::Result<WorkerOutput, String>>,
        cancel: Arc<AtomicBool>,
    },
    System(Box<LiveSystem>),
}

pub(super) enum Decision {
    Continue,
    Quit,
    Execute(pkg::UpdatePlan),
    Space(PathBuf),
    Edit(PathBuf, Option<usize>),
    SetLang(Lang),
    SetTheme(Theme),
    SetGuided(bool),
    SetFavorite(String, bool),
    SetVf(VfMode),
    SetModule(Module, bool),
    Reset(crate::config::ResetScope),
    Copy(String),
}

#[derive(Clone, Copy)]
pub(super) struct ReadOptions {
    pub(super) numbered: bool,
    pub(super) color: bool,
    pub(super) git: bool,
}

impl Default for ReadOptions {
    fn default() -> Self {
        Self {
            numbered: true,
            color: false,
            git: true,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct SearchOptions {
    pub(super) root: String,
    pub(super) edit_root: bool,
    pub(super) extension: String,
    pub(super) edit_extension: bool,
    pub(super) hidden: bool,
    pub(super) ignore_case: bool,
    pub(super) regex: bool,
}

impl SearchOptions {
    fn field<'a>(&'a mut self, query: &'a mut String) -> &'a mut String {
        if self.edit_root {
            &mut self.root
        } else if self.edit_extension {
            &mut self.extension
        } else {
            query
        }
    }

    fn directory(&self) -> &Path {
        if self.root.is_empty() {
            Path::new(".")
        } else {
            Path::new(&self.root)
        }
    }
}

pub(super) struct App {
    pub(super) history: Vec<String>,
    pub(super) prefs: crate::config::Interface,
    pub(super) prefs_dirty: bool,
    pub(super) panel: Option<super::panels::Panel>,
    pub(super) reset: Option<super::reset::Dialog>,
    pub(super) crumbs: Vec<(Rect, usize)>,
    pub(super) shortcuts: String,
    pub(super) report: pkg::report::Report,
    pub(super) document: Option<PathBuf>,
    pub(super) focus: bool,
    pub(super) catalog: super::catalog::Catalog,
    pub(super) from_catalog: bool,
    pub(super) selection: ListState,
    pub(super) view: View,
    pub(super) menu_rows: [Rect; ITEMS.len()],
    pub(super) menu_shortcuts: Vec<(Rect, KeyCode)>,
    pub(super) full_menu_area: Rect,
    pub(super) back_area: Rect,
    pub(super) action_area: Rect,
    pub(super) reader_find_area: Rect,
    pub(super) settings_area: Rect,
    pub(super) settings_cursor: usize,
    pub(super) languages_area: Rect,
    pub(super) themes_area: Rect,
    pub(super) favorites_area: Rect,
    pub(super) guide_page: Option<usize>,
    pub(super) notice: Option<&'static str>,
    pub(super) explorer_area: Rect,
    previous_explorer: Option<Explorer>,
    previous_search: Option<SearchResults>,
    previous_favorites: Option<ListState>,
    previous_plan: Option<(pkg::UpdatePlan, u16, u16)>,
    recent: VecDeque<(PathBuf, Option<usize>)>,
    pub(super) results_area: Rect,
    pub(super) system_controls: Rect,
    pub(super) plan_options: [Rect; 4],
    pub(super) search_options: SearchOptions,
    pub(super) search_controls: [Rect; 5],
    pub(super) read_controls: [Rect; 3],
    pub(super) reader: ReadOptions,
    pub(super) code: Option<Vec<Line<'static>>>,
    pub(super) standalone: bool,
    pub(super) usable: bool,
}

impl App {
    pub(super) fn new(standalone: bool, interval: Duration) -> Self {
        Self {
            history: vec![],
            prefs: Default::default(),
            prefs_dirty: false,
            panel: None,
            reset: None,
            crumbs: vec![],
            shortcuts: String::new(),
            report: Default::default(),
            document: None,
            focus: false,
            catalog: Default::default(),
            from_catalog: false,
            selection: ListState::default().with_selected(Some(0)),
            view: if standalone {
                View::System(Box::new(LiveSystem::new(interval)))
            } else {
                View::Menu
            },
            menu_rows: [Rect::default(); ITEMS.len()],
            menu_shortcuts: Vec::new(),
            full_menu_area: Rect::default(),
            back_area: Rect::default(),
            action_area: Rect::default(),
            reader_find_area: Rect::default(),
            settings_area: Rect::default(),
            settings_cursor: 0,
            languages_area: Rect::default(),
            themes_area: Rect::default(),
            favorites_area: Rect::default(),
            guide_page: None,
            notice: None,
            explorer_area: Rect::default(),
            previous_explorer: None,
            previous_search: None,
            previous_favorites: None,
            previous_plan: None,
            recent: VecDeque::new(),
            results_area: Rect::default(),
            system_controls: Rect::default(),
            plan_options: [Rect::default(); 4],
            search_options: SearchOptions::default(),
            search_controls: [Rect::default(); 5],
            read_controls: [Rect::default(); 3],
            reader: ReadOptions::default(),
            code: None,
            standalone,
            usable: true,
        }
    }

    pub(super) fn disabled_module(index: usize, config: &Config) -> Option<Module> {
        let module = match index {
            0..=2 => Module::Packages,
            3..=4 => Module::Files,
            5 => Module::Search,
            6 => Module::System,
            _ => return None,
        };
        (!module.enabled(&config.modules)).then_some(module)
    }

    pub(super) fn open(&mut self, index: usize, host: &Host, config: &Config) {
        if let Some(module) = Self::disabled_module(index, config) {
            // The module rows follow language, theme and French commands.
            self.settings_cursor = 3 + module as usize;
            self.view = View::Settings;
            self.notice = Some(config.lang.text(
                "Entrée pour activer ce module · Échap pour revenir",
                "Enter to enable this module · Esc to return",
            ));
            return;
        }
        if index == 0 {
            match pkg::update_plan(host, &config.packages) {
                Ok(plan) => {
                    self.view = View::Confirm {
                        plan,
                        scroll: 0,
                        horizontal: 0,
                    }
                }
                Err(error) => self.output("Mise à jour indisponible", &format!("{error:#}")),
            }
        } else if index == 1 {
            self.view = View::Catalog;
        } else if index == 7 {
            self.view = View::Settings;
        } else if index == 8 {
            self.output(
                config.lang.text("À propos", "About"),
                &diagnostics::info(host, config, false, false),
            );
        } else if index == 6 {
            self.view = View::System(Box::new(LiveSystem::new(Duration::from_secs(1))));
        } else {
            let kind = match index {
                1 => InputKind::Install,
                2 => InputKind::Remove,
                3 => InputKind::List,
                4 => InputKind::Read,
                _ => InputKind::Search,
            };
            self.view = View::Input {
                kind,
                value: String::new(),
                error: None,
            };
        }
    }

    pub(super) fn output(&mut self, title: &str, text: &str) {
        self.code = None;
        self.document = None;
        self.view = View::Output {
            title: title.into(),
            lines: safe_text(text).lines().map(str::to_owned).collect(),
            scroll: 0,
            horizontal: 0,
            wrap: false,
            reader: false,
            last_top: 0,
            matched_line: None,
            locate_match: false,
            narrow: false,
            numbered: false,
            search: ReaderSearch::default(),
        };
    }

    pub(super) fn open_assistant(&mut self) {
        self.view = View::Input {
            kind: InputKind::Assistant,
            value: String::new(),
            error: None,
        };
    }

    fn submit(&mut self, host: &Host, config: &Config) {
        let View::Input { kind, value, .. } = &self.view else {
            return;
        };
        let (kind, value) = (*kind, value.clone());
        if !matches!(kind, InputKind::List) && value.trim().is_empty() {
            if let View::Input { error, .. } = &mut self.view {
                *error = Some(
                    config
                        .lang
                        .text(
                            "Saisissez une valeur pour continuer.",
                            "Enter a value to continue.",
                        )
                        .into(),
                );
            }
            return;
        }
        let result: Result<()> = match kind {
            InputKind::List if value.is_empty() || Path::new(&value).is_dir() => {
                let root = Path::new(if value.is_empty() { "." } else { &value });
                match root
                    .canonicalize()
                    .map_err(anyhow::Error::from)
                    .and_then(|path| Explorer::open(path, true))
                {
                    Ok(explorer) => {
                        self.view = View::Explorer(explorer);
                        return;
                    }
                    Err(error) => Err(error),
                }
            }
            InputKind::Assistant => {
                self.output(
                    "Assistant",
                    &assistant::suggest(&value, config.lang, config.vf_mode),
                );
                return;
            }
            InputKind::Install | InputKind::Remove => {
                let packages: Vec<_> = value.split_whitespace().map(str::to_owned).collect();
                let change = if matches!(kind, InputKind::Install) {
                    pkg::Change::Install
                } else {
                    pkg::Change::Remove
                };
                match pkg::change_plan(host, change, &packages) {
                    Ok(plan) => {
                        self.view = View::Confirm {
                            plan,
                            scroll: 0,
                            horizontal: 0,
                        };
                        return;
                    }
                    Err(error) => Err(error),
                }
            }
            _ => {
                let (sender, receiver) = mpsc::channel();
                let cancel = Arc::new(AtomicBool::new(false));
                let worker_cancel = Arc::clone(&cancel);
                let worker_value = value.clone();
                let theme = config.theme;
                let reader = self.reader;
                let styled =
                    matches!(kind, InputKind::Read) && reader.color && !super::theme::no_color();
                let search_options = self.search_options.clone();
                let include_hidden = self
                    .previous_explorer
                    .as_ref()
                    .is_none_or(|explorer| explorer.hidden);
                let recorded = matches!(kind, InputKind::Read).then(|| PathBuf::from(&value));
                match std::thread::Builder::new()
                    .name("sayf-reader".into())
                    .spawn(move || {
                        let result = if matches!(kind, InputKind::Search) {
                            collect_matches(&worker_value, &search_options, &worker_cancel)
                                .map(WorkerOutput::Matches)
                        } else {
                            collect_output(
                                kind,
                                &worker_value,
                                theme,
                                include_hidden,
                                reader,
                                worker_cancel,
                            )
                            .map(|text| {
                                if styled {
                                    WorkerOutput::Code(text)
                                } else {
                                    WorkerOutput::Text(text)
                                }
                            })
                        }
                        .map_err(|error| format!("{error:#}"));
                        let _ = sender.send(result);
                    }) {
                    Ok(_) => {
                        if let Some(path) = recorded.and_then(|path| path.canonicalize().ok()) {
                            self.remember(&path, None);
                        }
                        self.view = View::Loading {
                            kind,
                            value,
                            receiver,
                            cancel,
                        };
                        return;
                    }
                    Err(error) => Err(error.into()),
                }
            }
        };
        if let Err(error) = result
            && let View::Input { error: message, .. } = &mut self.view
        {
            *message = Some(format!("{error:#}"));
        }
    }

    fn cancel(&self) {
        if let View::Loading { cancel, .. } = &self.view {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(super) fn poll(&mut self, lang: Lang) {
        let View::Loading {
            kind,
            value,
            receiver,
            ..
        } = &self.view
        else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(lang
                .text(
                    "La lecture a été interrompue. Réessayez.",
                    "Reading was interrupted. Try again.",
                )
                .into()),
        };
        let (kind, value) = (*kind, value.clone());
        match result {
            Ok(WorkerOutput::Text(text)) => self.output(kind.title(lang), &text),
            Ok(WorkerOutput::Code(text)) => {
                let rich = super::widgets::highlighted_preview(&text);
                let plain = rich
                    .iter()
                    .map(|line| {
                        line.spans
                            .iter()
                            .map(|span| span.content.as_ref())
                            .collect::<String>()
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                self.output(kind.title(lang), &plain);
                self.code = Some(rich);
            }
            Ok(WorkerOutput::SearchExcerpt { text, line }) => {
                self.output(&safe_text(&value), &text);
                if let View::Output {
                    matched_line,
                    locate_match,
                    numbered,
                    ..
                } = &mut self.view
                {
                    *matched_line = line;
                    *locate_match = line.is_some();
                    *numbered = true;
                }
            }
            Ok(WorkerOutput::Matches(mut results)) => {
                results.query = Some(value.clone());
                self.view = View::SearchResults(results);
            }
            Err(error) if self.previous_search.is_some() || self.previous_favorites.is_some() => {
                self.output(
                    lang.text("Lecture impossible", "Could not read the file"),
                    &error,
                );
            }
            Err(error) => {
                self.view = View::Input {
                    kind,
                    value: value.clone(),
                    error: Some(error),
                }
            }
        }
        if matches!(kind, InputKind::Read)
            && let View::Output {
                wrap,
                reader,
                numbered,
                ..
            } = &mut self.view
        {
            self.document = Some(PathBuf::from(&value));
            *reader = true;
            *wrap = true;
            *numbered |= self.reader.numbered;
        }
    }

    pub(super) fn is_reading(&self) -> bool {
        matches!(&self.view, View::Input { .. } | View::Palette { .. })
            || matches!(&self.view,View::Output{search,..} if search.draft.is_some())
            || matches!(&self.view,View::Explorer(e) if e.draft.is_some())
            || matches!(self.view, View::Catalog) && self.catalog.editing()
    }
    pub(super) fn parent_label(&self, lang: Lang) -> Option<&'static str> {
        if self.previous_search.is_some() {
            Some(menu_items(lang)[5])
        } else if self.previous_plan.is_some() {
            Some(lang.text("Plan", "Plan"))
        } else if self.from_catalog {
            Some(if self.catalog.basket() {
                "Installer › Ma liste"
            } else {
                "Installer"
            })
        } else if matches!(self.view, View::Languages(_) | View::Themes(_)) {
            Some(menu_items(lang)[7])
        } else if self.previous_explorer.is_some() {
            Some(menu_items(lang)[3])
        } else if self.previous_favorites.is_some() {
            Some(lang.text("Favoris", "Favorites"))
        } else {
            None
        }
    }

    pub(super) fn back(&mut self) -> bool {
        self.cancel();
        if matches!(self.view, View::Languages(_) | View::Themes(_)) {
            self.view = View::Settings;
            return false;
        }
        if self.standalone || matches!(self.view, View::Menu) {
            return true;
        }
        if let Some(results) = self.previous_search.take() {
            self.view = View::SearchResults(results);
            return false;
        }
        if let Some((plan, scroll, horizontal)) = self.previous_plan.take() {
            self.view = View::Confirm {
                plan,
                scroll,
                horizontal,
            };
            return false;
        }
        if self.from_catalog
            && matches!(
                self.view,
                View::Confirm { .. }
                    | View::Input {
                        kind: InputKind::Install,
                        ..
                    }
            )
        {
            self.from_catalog = false;
            self.view = View::Catalog;
            return false;
        }
        if let View::SearchResults(results) = &mut self.view
            && let Some(value) = results.query.take()
        {
            self.search_options.edit_root = false;
            self.search_options.edit_extension = false;
            self.view = View::Input {
                kind: InputKind::Search,
                value,
                error: None,
            };
            return false;
        }
        self.view = if let Some(explorer) = self.previous_explorer.take() {
            View::Explorer(explorer)
        } else if let Some(favorites) = self.previous_favorites.take() {
            View::Favorites(favorites)
        } else {
            View::Menu
        };
        false
    }

    pub(super) fn paste(&mut self, text: &str) {
        if self.panel.is_some() {
            return;
        }
        if self.guide_page.is_some() {
            return;
        }
        if matches!(self.view, View::Catalog) {
            self.catalog.paste(text);
            return;
        }
        if let View::Explorer(explorer) = &mut self.view
            && explorer.draft.is_some()
        {
            explorer.append_filter(text);
            return;
        }
        if let View::Output { search, .. } = &mut self.view
            && search.draft.is_some()
        {
            search.append(text);
            return;
        }
        if let View::Palette { query, cursor } = &mut self.view {
            query.extend(
                text.chars()
                    .filter(|ch| !ch.is_control())
                    .take(64usize.saturating_sub(query.chars().count())),
            );
            *cursor = 0;
            return;
        }
        if let View::Input { kind, value, error } = &mut self.view {
            let value = if matches!(kind, InputKind::Search) {
                self.search_options.field(value)
            } else {
                value
            };
            for ch in text.chars().filter(|ch| !ch.is_control()) {
                if value.len() + ch.len_utf8() > 4096 {
                    break;
                }
                value.push(ch);
            }
            *error = None;
        }
    }

    pub(super) fn mouse(
        &mut self,
        mouse: event::MouseEvent,
        host: &Host,
        config: &Config,
    ) -> Decision {
        let position = (mouse.column, mouse.row).into();
        if let Some(dialog) = &self.reset {
            if self.usable
                && matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
                && let Some(code) = dialog.click(position)
            {
                return self.key(KeyEvent::new(code, KeyModifiers::NONE), host, config);
            }
            return Decision::Continue;
        }
        if let Some(panel) = &self.panel {
            if self.usable
                && matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
                && let Some(&(_, code)) = panel
                    .controls
                    .iter()
                    .find(|(area, _)| area.contains(position))
            {
                return self.key(KeyEvent::new(code, KeyModifiers::NONE), host, config);
            }
            return Decision::Continue;
        }
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
            && let Some(&(_, levels)) = self.crumbs.iter().find(|(rect, _)| rect.contains(position))
        {
            for _ in 0..levels {
                if matches!(self.view, View::Menu) || self.back() {
                    break;
                }
            }
            return Decision::Continue;
        }
        if self.guide_page.is_some() {
            if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left)) {
                let key = if self.back_area.contains(position) {
                    Some(KeyCode::Esc)
                } else if self.action_area.contains(position) {
                    Some(KeyCode::Enter)
                } else {
                    None
                };
                if let Some(key) = key {
                    return self.key(KeyEvent::new(key, KeyModifiers::NONE), host, config);
                }
            }
            return Decision::Continue;
        }
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
            && let Some(&(_, code)) = self
                .menu_shortcuts
                .iter()
                .find(|(area, _)| area.contains(position))
        {
            return self.key(KeyEvent::new(code, KeyModifiers::NONE), host, config);
        }
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
            && let Some(index) = self
                .read_controls
                .iter()
                .position(|rect| rect.contains(position))
        {
            return self.key(
                KeyEvent::new(KeyCode::Char(['n', 'k', 'g'][index]), KeyModifiers::CONTROL),
                host,
                config,
            );
        }
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
            && let Some(index) = self
                .search_controls
                .iter()
                .position(|rect| rect.contains(position))
        {
            let (code, modifiers) = [
                (KeyCode::Tab, KeyModifiers::NONE),
                (KeyCode::Char('g'), KeyModifiers::CONTROL),
                (KeyCode::Char('r'), KeyModifiers::CONTROL),
                (KeyCode::Char('e'), KeyModifiers::CONTROL),
                (KeyCode::Char('t'), KeyModifiers::CONTROL),
            ][index];
            return self.key(KeyEvent::new(code, modifiers), host, config);
        }
        if matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
            && let Some(index) = self
                .plan_options
                .iter()
                .position(|rect| rect.contains(position))
        {
            return self.key(
                KeyEvent::new(
                    KeyCode::Char(char::from(b'1' + index as u8)),
                    KeyModifiers::NONE,
                ),
                host,
                config,
            );
        }
        if self.usable
            && matches!(self.view, View::Catalog)
            && matches!(mouse.kind, MouseEventKind::Down(MouseButton::Left))
            && let Some(key) = self.catalog.click(mouse.column, mouse.row, host)
        {
            return self.key(KeyEvent::new(key, KeyModifiers::NONE), host, config);
        }
        let code = match mouse.kind {
            MouseEventKind::ScrollDown => Some(KeyCode::Down),
            MouseEventKind::ScrollUp => Some(KeyCode::Up),
            MouseEventKind::Down(MouseButton::Left) if self.system_controls.contains(position) => {
                let left = mouse.column - self.system_controls.x < self.system_controls.width / 2;
                Some(KeyCode::Char(if left { 'i' } else { 'f' }))
            }
            MouseEventKind::Down(MouseButton::Left) if self.results_area.contains(position) => {
                let View::SearchResults(results) = &mut self.view else {
                    return Decision::Continue;
                };
                let idx = results.selection.offset() + usize::from(mouse.row - self.results_area.y);
                if idx >= results.hits.len() {
                    return Decision::Continue;
                }
                results.selection.select(Some(idx));
                Some(KeyCode::Enter)
            }
            MouseEventKind::Down(MouseButton::Left) if self.explorer_area.contains(position) => {
                let View::Explorer(explorer) = &mut self.view else {
                    return Decision::Continue;
                };
                let idx =
                    explorer.selection.offset() + usize::from(mouse.row - self.explorer_area.y);
                if idx >= explorer.entries.len() {
                    return Decision::Continue;
                }
                explorer.selection.select(Some(idx));
                Some(KeyCode::Enter)
            }
            MouseEventKind::Down(MouseButton::Left) if self.languages_area.contains(position) => {
                let View::Languages(selection) = &mut self.view else {
                    return Decision::Continue;
                };
                let index = selection.offset() + usize::from(mouse.row - self.languages_area.y);
                if index >= Lang::ALL.len() {
                    return Decision::Continue;
                }
                selection.select(Some(index));
                Some(KeyCode::Enter)
            }
            MouseEventKind::Down(MouseButton::Left) if self.themes_area.contains(position) => {
                let View::Themes(selection) = &mut self.view else {
                    return Decision::Continue;
                };
                if !selection.click(mouse.row - self.themes_area.y) {
                    return Decision::Continue;
                }
                Some(KeyCode::Enter)
            }
            MouseEventKind::Down(MouseButton::Left) if self.favorites_area.contains(position) => {
                let View::Favorites(selection) = &mut self.view else {
                    return Decision::Continue;
                };
                let index = selection.offset() + usize::from(mouse.row - self.favorites_area.y);
                if index >= config.favorites.len() {
                    return Decision::Continue;
                }
                selection.select(Some(index));
                Some(KeyCode::Enter)
            }
            MouseEventKind::Down(MouseButton::Left) if self.settings_area.contains(position) => {
                let setting = SETTINGS_KEYS[usize::from(mouse.row - self.settings_area.y)];
                Some(KeyCode::Char(setting))
            }
            MouseEventKind::Down(MouseButton::Left) if self.back_area.contains(position) => {
                Some(KeyCode::Esc)
            }
            MouseEventKind::Down(MouseButton::Left) if self.full_menu_area.contains(position) => {
                Some(KeyCode::Char('0'))
            }
            MouseEventKind::Down(MouseButton::Left) if self.reader_find_area.contains(position) => {
                Some(KeyCode::Char('/'))
            }
            MouseEventKind::Down(MouseButton::Left) if self.action_area.contains(position) => {
                Some(match self.view {
                    View::Confirm { .. } => KeyCode::Char('o'),
                    View::System(_) => KeyCode::Char(' '),
                    View::Favorites(_) if !config.modules.files => KeyCode::Char('b'),
                    View::Output { ref search, .. } if search.draft.is_some() => KeyCode::Enter,
                    View::Output { .. } => KeyCode::Char('w'),
                    _ => KeyCode::Enter,
                })
            }
            MouseEventKind::Down(MouseButton::Left) => self
                .menu_rows
                .iter()
                .position(|row| row.contains(position))
                .map(|index| {
                    self.selection.select(Some(index));
                    KeyCode::Enter
                }),
            _ => None,
        };
        code.map_or(Decision::Continue, |code| {
            self.key(KeyEvent::new(code, KeyModifiers::NONE), host, config)
        })
    }

    fn open_explorer_path(&mut self, path: PathBuf, hidden: bool, host: &Host, config: &Config) {
        if path.is_dir() {
            match path
                .canonicalize()
                .map_err(anyhow::Error::from)
                .and_then(|path| Explorer::open(path, hidden))
            {
                Ok(mut explorer) => {
                    if let View::Explorer(previous) = &self.view {
                        if previous.root == explorer.root {
                            explorer.set_filter(previous.filter.clone());
                        }
                        explorer.apply_sort(previous.sort);
                    }
                    self.view = View::Explorer(explorer);
                }
                Err(error) => self.explorer_message(&format!("{error:#}")),
            }
        } else if path.is_file() {
            self.open_explorer_file(&path, InputKind::Read, host, config);
        } else {
            self.explorer_message("Sélectionnez un fichier ordinaire.");
        }
    }

    fn open_explorer_file(&mut self, path: &Path, kind: InputKind, host: &Host, config: &Config) {
        let Some(path) = path.to_str() else {
            self.explorer_message("Le chemin ne peut pas être représenté en UTF-8.");
            return;
        };
        let view = View::Input {
            kind,
            value: path.into(),
            error: None,
        };
        if let View::Explorer(explorer) = std::mem::replace(&mut self.view, view) {
            self.previous_explorer = Some(explorer);
        }
        self.submit(host, config);
    }

    fn explorer_message(&mut self, message: &str) {
        if let View::Explorer(explorer) = std::mem::replace(&mut self.view, View::Menu) {
            self.previous_explorer = Some(explorer);
        }
        self.output("Explorateur", message);
    }

    fn remember(&mut self, path: &Path, line: Option<usize>) {
        self.recent.retain(|(previous, _)| previous != path);
        self.recent.push_front((path.to_owned(), line));
        self.recent.truncate(20);
    }

    fn toggle_favorite(&mut self, path: PathBuf, config: &Config) -> Decision {
        if let Ok(path) = path.canonicalize()
            && let Some(path) = path.to_str()
        {
            return Decision::SetFavorite(
                path.to_owned(),
                !config.favorites.iter().any(|entry| entry == path),
            );
        }
        self.notice = Some(config.lang.text(
            "Impossible d’enregistrer ce chemin.",
            "Could not save this path.",
        ));
        Decision::Continue
    }

    fn replace_result_view(&mut self, next: View) {
        match std::mem::replace(&mut self.view, next) {
            View::SearchResults(results) => self.previous_search = Some(results),
            View::Favorites(selection) => self.previous_favorites = Some(selection),
            _ => {}
        }
    }

    pub(super) fn refresh_document(&mut self, path: PathBuf, line: Option<usize>, lang: Lang) {
        self.code = None;
        self.open_hit(path, line, lang);
    }
    fn open_hit(&mut self, path: PathBuf, line: Option<usize>, lang: Lang) {
        if !path.is_file() {
            self.replace_result_view(View::Menu);
            self.output(
                lang.text("Lecture impossible", "Could not read the file"),
                lang.text(
                    "Ce résultat n’est pas un fichier accessible.",
                    "This result is not an accessible file.",
                ),
            );
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let active = Arc::clone(&cancel);
        let value = path.display().to_string();
        let (sender, receiver) = mpsc::channel();
        let recorded = path.clone();
        let worker = std::thread::Builder::new()
            .name("sayf-reader".into())
            .spawn(move || {
                let mut buffer = Capture {
                    cancel: Arc::clone(&active),
                    ..Capture::default()
                };
                let result =
                    files::read_at(&path, line, &|| active.load(Ordering::Relaxed), &mut buffer);
                let result = finish_capture(buffer, result)
                    .map(|text| WorkerOutput::SearchExcerpt { text, line })
                    .map_err(|error| format!("{error:#}"));
                let _ = sender.send(result);
            });
        if worker.is_ok() {
            let view = View::Loading {
                kind: InputKind::Read,
                value,
                receiver,
                cancel,
            };
            self.replace_result_view(view);
            self.remember(&recorded, line);
        } else if let Err(error) = worker {
            self.replace_result_view(View::Menu);
            self.output("Lecture", &error.to_string());
        }
    }

    pub(super) fn key(&mut self, key: KeyEvent, host: &Host, config: &Config) -> Decision {
        if key.kind == KeyEventKind::Release {
            return Decision::Continue;
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Decision::Quit;
        }
        self.notice = None;
        if self.reset.is_some() {
            return self.reset_key(key);
        }
        if let Some(page) = &mut self.guide_page {
            match key.code {
                KeyCode::F(1) | KeyCode::Esc => self.guide_page = None,
                KeyCode::Enter | KeyCode::Right if *page + 1 == super::guide::PAGES => {
                    self.guide_page = None
                }
                KeyCode::Enter | KeyCode::Right => *page += 1,
                KeyCode::Left => *page = page.saturating_sub(1),
                _ => {}
            }
            return Decision::Continue;
        }
        if let Some(decision) = self.panel_key(key, config) {
            return decision;
        }
        if key.code == KeyCode::F(1) && self.usable && !self.standalone {
            self.guide_page = Some(0);
            return Decision::Continue;
        }
        if let View::Explorer(explorer) = &mut self.view
            && explorer.draft.is_some()
        {
            if self.usable || key.code == KeyCode::Esc {
                explorer.edit_filter(key);
            }
            return Decision::Continue;
        }
        if let View::Output {
            lines,
            numbered,
            search,
            ..
        } = &mut self.view
            && search.draft.is_some()
        {
            if self.usable || key.code == KeyCode::Esc {
                search.edit(key, lines, *numbered);
            }
            return Decision::Continue;
        }
        if matches!(self.view, View::Catalog) {
            use super::catalog::Action;
            if self.usable || key.code == KeyCode::Esc {
                match self.catalog.key(key, host) {
                    Action::Stay => {}
                    Action::Back => self.view = View::Menu,
                    Action::Manual => {
                        self.from_catalog = true;
                        self.view = View::Input {
                            kind: InputKind::Install,
                            value: String::new(),
                            error: None,
                        };
                    }
                    Action::Preview(plan) => {
                        self.from_catalog = true;
                        self.view = View::Confirm {
                            plan,
                            scroll: 0,
                            horizontal: 0,
                        };
                    }
                }
            }
            return Decision::Continue;
        }
        if key.code == KeyCode::Esc {
            return if self.back() {
                Decision::Quit
            } else {
                Decision::Continue
            };
        }
        if !self.usable {
            return Decision::Continue;
        }
        let mut key = key;
        if matches!(self.view, View::Settings) {
            match key.code {
                KeyCode::Up | KeyCode::BackTab => {
                    self.settings_cursor = self.settings_cursor.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Tab => {
                    self.settings_cursor = (self.settings_cursor + 1).min(SETTINGS_KEYS.len() - 1);
                }
                KeyCode::Enter if SETTINGS_KEYS[self.settings_cursor] == ',' => {
                    return self.key(
                        KeyEvent::new(KeyCode::Char(','), KeyModifiers::NONE),
                        host,
                        config,
                    );
                }
                KeyCode::Enter => key.code = KeyCode::Char(SETTINGS_KEYS[self.settings_cursor]),
                _ => {}
            }
            if let KeyCode::Char(ch) = key.code
                && let Some(index) = SETTINGS_KEYS
                    .iter()
                    .position(|&item| item == ch.to_ascii_lowercase())
            {
                self.settings_cursor = index;
            }
        }
        if key.code == KeyCode::Char('p')
            && key.modifiers.contains(KeyModifiers::CONTROL)
            && !self.standalone
            && matches!(self.view, View::Menu)
        {
            self.view = View::Palette {
                query: String::new(),
                cursor: 0,
            };
            return Decision::Continue;
        }
        match &mut self.view {
            View::Catalog => {}
            View::SearchResults(results) => match key.code {
                KeyCode::Up => results.selection.select_previous(),
                KeyCode::Down => results.selection.select_next(),
                KeyCode::Char('q') => {
                    self.back();
                }
                KeyCode::Enter if config.modules.files => {
                    if let Some(hit) = results
                        .selection
                        .selected()
                        .and_then(|index| results.hits.get(index))
                    {
                        let (path, line) = (hit.path.clone(), hit.line);
                        self.open_hit(path, line, config.lang);
                    }
                }
                KeyCode::Char('y' | 'Y') => {
                    if let Some(hit) = results
                        .selection
                        .selected()
                        .and_then(|index| results.hits.get(index))
                    {
                        return Decision::Copy(safe_text(&hit.display()));
                    }
                }
                KeyCode::Char('b' | 'B') => {
                    if let Some(hit) = results
                        .selection
                        .selected()
                        .and_then(|index| results.hits.get(index))
                    {
                        let path = hit.path.clone();
                        return self.toggle_favorite(path, config);
                    }
                }
                _ => {}
            },
            View::Explorer(explorer) => {
                if key.code == KeyCode::Char('B') {
                    let path = explorer.root.clone();
                    return self.toggle_favorite(path, config);
                } else if key.code == KeyCode::Char('b') {
                    if let Some(path) = explorer
                        .selection
                        .selected()
                        .and_then(|index| explorer.entries.get(index))
                        .cloned()
                    {
                        return self.toggle_favorite(path, config);
                    }
                } else if matches!(key.code, KeyCode::Char('t' | 'T' | 'l' | 'L')) {
                    let root = explorer.root.clone();
                    let kind = if matches!(key.code, KeyCode::Char('t' | 'T')) {
                        InputKind::Tree
                    } else {
                        InputKind::Details
                    };
                    self.open_explorer_file(&root, kind, host, config);
                } else if matches!(key.code, KeyCode::Char('d' | 'D')) {
                    if let Some(path) = explorer.active_file() {
                        self.open_explorer_file(&path, InputKind::Diff, host, config);
                    }
                } else if let Some((path, hidden)) = explorer.destination(key.code) {
                    self.open_explorer_path(path, hidden, host, config);
                }
            }
            View::Settings => match key.code {
                KeyCode::Char(index @ '1'..='4') => {
                    let module = Module::ALL[usize::from(index as u8 - b'1')];
                    return Decision::SetModule(module, !module.enabled(&config.modules));
                }
                KeyCode::Char('v' | 'V') => {
                    return Decision::SetVf(match config.vf_mode {
                        VfMode::Off => VfMode::Mixte,
                        VfMode::Mixte => VfMode::Strict,
                        VfMode::Strict => VfMode::Off,
                    });
                }
                KeyCode::Char('l' | 'L') => {
                    self.view = View::Languages(
                        ListState::default().with_selected(Some(config.lang as usize)),
                    );
                }
                KeyCode::Char('t' | 'T') => {
                    self.view = View::Themes(super::theme::Picker::new(config.theme, config.lang));
                }
                KeyCode::Char('g' | 'G') => return Decision::SetGuided(!config.guided),
                KeyCode::Char('r' | 'R') => self.reset = Some(Default::default()),
                _ => {}
            },
            View::Themes(picker) => {
                if key.code == KeyCode::Enter {
                    let theme = picker.preview();
                    self.view = View::Settings;
                    return Decision::SetTheme(theme);
                }
                picker.navigate(key.code, config.lang)
            }
            View::Favorites(selection) => match key.code {
                KeyCode::Up => selection.select_previous(),
                KeyCode::Down => selection.select_next(),
                KeyCode::Char('b' | 'B') | KeyCode::Delete => {
                    if let Some(path) = selection
                        .selected()
                        .and_then(|index| config.favorites.get(index))
                    {
                        return Decision::SetFavorite(path.clone(), false);
                    }
                }
                KeyCode::Enter if config.modules.files => {
                    if let Some(path) = selection
                        .selected()
                        .and_then(|index| config.favorites.get(index))
                        .map(PathBuf::from)
                    {
                        if path.is_dir() {
                            match Explorer::open(path, false) {
                                Ok(explorer) => self.replace_result_view(View::Explorer(explorer)),
                                Err(error) => {
                                    self.replace_result_view(View::Menu);
                                    self.output(
                                        config.lang.text("Favoris", "Favorites"),
                                        &format!("{error:#}"),
                                    );
                                }
                            }
                        } else {
                            self.open_hit(path, None, config.lang);
                        }
                    }
                }
                _ => {}
            },
            View::Languages(selection) => match key.code {
                KeyCode::Up => selection.select_previous(),
                KeyCode::Down => selection.select_next(),
                KeyCode::Enter => {
                    if let Some(lang) = selection.selected().and_then(|index| Lang::ALL.get(index))
                    {
                        let lang = *lang;
                        self.view = View::Settings;
                        return Decision::SetLang(lang);
                    }
                }
                _ => {}
            },
            View::Palette { query, cursor } => match key.code {
                KeyCode::Up => *cursor = cursor.saturating_sub(1),
                KeyCode::Down => {
                    *cursor = (*cursor + 1).min(
                        palette_matches(query, config.lang)
                            .count()
                            .saturating_sub(1),
                    )
                }
                KeyCode::Enter => {
                    let chosen = palette_matches(query, config.lang)
                        .nth(*cursor)
                        .map(|(index, _)| index);
                    if let Some(index) = chosen {
                        self.selection.select(Some(index));
                        self.open(index, host, config);
                    }
                }
                KeyCode::Backspace => {
                    query.pop();
                    *cursor = 0;
                }
                KeyCode::Char(ch)
                    if !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                        && query.len() < 256 =>
                {
                    query.push(ch);
                    *cursor = 0;
                }
                _ => {}
            },
            View::Menu => {
                let selected = self.selection.selected().unwrap_or_default();
                match key.code {
                    KeyCode::F(2) => {
                        self.view = View::Favorites(
                            ListState::default()
                                .with_selected((!config.favorites.is_empty()).then_some(0)),
                        )
                    }
                    KeyCode::Char('q') => return Decision::Quit,
                    KeyCode::Char('0') if self.simplified_home() => {
                        self.prefs.simple = false;
                        self.prefs.reading = false;
                        self.focus = false;
                        self.prefs_dirty = true;
                    }
                    KeyCode::Char('a') => self.open_assistant(),
                    KeyCode::Char('h' | 'H') => {
                        let hits = self
                            .recent
                            .iter()
                            .map(|(path, line)| search::Hit {
                                path: path.clone(),
                                line: *line,
                                text: String::new(),
                            })
                            .collect();
                        self.view = View::SearchResults(SearchResults::new(hits, false, true));
                    }
                    KeyCode::Up | KeyCode::BackTab | KeyCode::Char('k') => self.move_menu(-1),
                    KeyCode::Down | KeyCode::Tab | KeyCode::Char('j') => self.move_menu(1),
                    KeyCode::Home => self.move_menu(-10),
                    KeyCode::End => self.move_menu(10),
                    KeyCode::Enter | KeyCode::Right => self.open(selected, host, config),
                    KeyCode::Char(c @ '1'..='9') => {
                        let index = (c as u8 - b'1') as usize;
                        self.selection.select(Some(index));
                        self.open(index, host, config);
                    }
                    _ => {}
                }
            }
            View::Input { kind, value, error } => {
                if matches!(kind, InputKind::Read) && key.modifiers.contains(KeyModifiers::CONTROL)
                {
                    match key.code {
                        KeyCode::Char('n') => {
                            self.reader.numbered = !self.reader.numbered;
                            if !self.reader.numbered {
                                self.reader.git = false;
                            }
                        }
                        KeyCode::Char('k') => self.reader.color = !self.reader.color,
                        KeyCode::Char('g') => {
                            self.reader.git = !self.reader.git;
                            if self.reader.git {
                                self.reader.numbered = true;
                            }
                        }
                        _ => {}
                    }
                }
                let options = &mut self.search_options;
                if matches!(kind, InputKind::Search) {
                    if key.code == KeyCode::Tab {
                        options.edit_root = !options.edit_root;
                        options.edit_extension = false;
                        return Decision::Continue;
                    }
                    if key.modifiers.contains(KeyModifiers::CONTROL) {
                        match key.code {
                            KeyCode::Char('g') => options.hidden = !options.hidden,
                            KeyCode::Char('r') => options.ignore_case = !options.ignore_case,
                            KeyCode::Char('e') => {
                                options.regex = !options.regex;
                                *error = None;
                            }
                            KeyCode::Char('t') => {
                                options.edit_extension = !options.edit_extension;
                                options.edit_root = false;
                                *error = None;
                            }
                            _ => {}
                        }
                    }
                }
                let value = if matches!(kind, InputKind::Search) {
                    options.field(value)
                } else {
                    value
                };
                match key.code {
                    KeyCode::Enter => self.submit(host, config),
                    KeyCode::Backspace => {
                        value.pop();
                        *error = None;
                    }
                    KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        value.clear();
                        *error = None;
                    }
                    KeyCode::Char(c)
                        if !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                            && value.len() < 4096 =>
                    {
                        value.push(c);
                        *error = None;
                    }
                    _ => {}
                }
            }
            View::Confirm {
                plan,
                scroll,
                horizontal,
            } => match key.code {
                KeyCode::Char(c @ '1'..='4') => {
                    plan.toggle(pkg::PlanOption::ALL[usize::from(c as u8 - b'1')]);
                    *scroll = 0;
                    *horizontal = 0;
                }
                KeyCode::Char('o' | 'O') => {
                    if plan.enabled(pkg::PlanOption::Simulation) {
                        let preview = plan.preview();
                        if let View::Confirm {
                            plan,
                            scroll,
                            horizontal,
                        } = std::mem::replace(&mut self.view, View::Menu)
                        {
                            self.previous_plan = Some((plan, scroll, horizontal));
                        }
                        self.output(
                            config
                                .lang
                                .text("Simulation · aucune modification", "Dry run · no changes"),
                            &preview,
                        );
                        return Decision::Continue;
                    }
                    if let View::Confirm { plan, .. } =
                        std::mem::replace(&mut self.view, View::Menu)
                    {
                        return Decision::Execute(plan);
                    }
                }
                KeyCode::Char('q' | 'n' | 'N') => {
                    self.back();
                }
                _ => {
                    let preview = confirmation(plan, config.lang);
                    scroll_key(key.code, scroll, preview.lines().count());
                    horizontal_key(key.code, horizontal, &preview);
                }
            },
            View::Loading { .. } => {
                if key.code == KeyCode::Char('q') {
                    self.back();
                }
            }
            View::Output {
                lines,
                scroll,
                horizontal,
                wrap,
                last_top,
                narrow,
                reader,
                search,
                ..
            } => match key.code {
                KeyCode::Char('q') => {
                    self.back();
                }
                KeyCode::Char('y' | 'Y') => return Decision::Copy(lines.join("\n")),
                KeyCode::Char('/') if *reader => search.draft = Some(search.query.clone()),
                KeyCode::Char('f') if *reader && key.modifiers.contains(KeyModifiers::CONTROL) => {
                    search.draft = Some(search.query.clone());
                }
                KeyCode::Char('n' | 'N') | KeyCode::F(3) if *reader => {
                    search.step(
                        key.code == KeyCode::Char('N')
                            || key.modifiers.contains(KeyModifiers::SHIFT),
                    );
                }
                KeyCode::Char('w' | 'W') => {
                    *wrap = !*wrap;
                    *scroll = 0;
                    *horizontal = 0;
                    search.reveal = !search.hits.is_empty();
                }
                KeyCode::Char('l' | 'L') if *reader => {
                    *narrow = !*narrow;
                    *scroll = 0;
                    *horizontal = 0;
                    search.reveal = !search.hits.is_empty();
                }
                _ => {
                    scroll_key(key.code, scroll, usize::from(*last_top) + 1);
                    if !*wrap && matches!(key.code, KeyCode::Left | KeyCode::Right) {
                        horizontal_key(key.code, horizontal, &lines.join("\n"));
                    }
                }
            },
            View::System(system) => match key.code {
                KeyCode::Char('q') => {
                    if self.back() {
                        return Decision::Quit;
                    }
                }
                KeyCode::Char('i' | 'I') => {
                    let intervals = [250, 500, 1000, 2000, 5000];
                    let next = intervals
                        .into_iter()
                        .find(|value| u128::from(*value) > system.interval.as_millis())
                        .unwrap_or(250u64);
                    system.interval = Duration::from_millis(next);
                    system.next = Instant::now() + system.interval;
                }
                KeyCode::Char('f' | 'F') => {
                    system.section = system.section.next();
                    system.scroll = 0;
                    system.horizontal = 0;
                }
                KeyCode::Char(' ') => {
                    system.inspect.cursor = 0;
                    system.inspect.since = [None; 2];
                    system.paused = !system.paused;
                    system.next = Instant::now();
                }
                _ => {
                    let lines = system
                        .snapshot
                        .as_ref()
                        .map_or_else(Vec::new, |s| s.lines(system.section, config.lang));
                    scroll_key(key.code, &mut system.scroll, lines.len());
                    horizontal_key(key.code, &mut system.horizontal, &lines.join("\n"));
                }
            },
        }
        Decision::Continue
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub(super) fn confirmation(plan: &pkg::UpdatePlan, lang: Lang) -> String {
    format!(
        "{}\n\n{}\n\n{}",
        lang.text("Vérifier les commandes", "Review the commands"),
        format_args!("{}\n{}", plan.rights_in(lang), plan.preview()),
        if plan.enabled(pkg::PlanOption::Simulation) {
            lang.text(
                "Simulation · Aucun paquet ne sera modifié.",
                "Preview · No packages will change.",
            )
        } else {
            lang.text(
                "Ces commandes modifieront les paquets.\nO exécuter · Échap annuler · ↑ ↓ défiler",
                "These commands will modify packages.\nO: execute · Esc: cancel · arrow keys: scroll",
            )
        },
    )
}

fn collect_output(
    kind: InputKind,
    value: &str,
    theme: Theme,
    include_hidden: bool,
    reader: ReadOptions,
    cancel: Arc<AtomicBool>,
) -> Result<String> {
    let mut buffer = Capture {
        cancel: Arc::clone(&cancel),
        ..Capture::default()
    };
    let result = match kind {
        InputKind::List | InputKind::Tree | InputKind::Details => files::list(
            Path::new(if value.is_empty() { "." } else { value }),
            files::ListOptions {
                all: include_hidden,
                detailed: !matches!(kind, InputKind::Tree),
                tree: matches!(kind, InputKind::Tree),
                color: None,
            },
            &mut buffer,
        ),
        InputKind::Diff => {
            let diff = files::working_diff(Path::new(value), false)?;
            if diff.is_empty() {
                writeln!(buffer, "Aucun changement suivi par Git.")?;
                Ok(())
            } else {
                buffer.write_all(diff.as_bytes()).map_err(Into::into)
            }
        }
        InputKind::Read => files::read(
            Path::new(value),
            reader.numbered,
            reader.color && !super::theme::no_color(),
            reader.git,
            theme,
            &mut buffer,
        ),
        InputKind::Search | InputKind::Assistant | InputKind::Install | InputKind::Remove => {
            anyhow::bail!("Opération invalide pour la lecture")
        }
    };
    finish_capture(buffer, result)
}

fn finish_capture(buffer: Capture, result: Result<()>) -> Result<String> {
    if !buffer.truncated {
        result?;
    }
    let mut text = String::from_utf8_lossy(&buffer.bytes).into_owned();
    if buffer.truncated {
        text.push_str(
            "\n\nAperçu limité à 512 Kio. Utilisez la commande CLI pour la sortie complète.",
        );
    }
    if text.is_empty() {
        text = "Aucun résultat.".into();
    }
    Ok(text)
}

fn collect_matches(
    pattern: &str,
    options: &SearchOptions,
    cancel: &AtomicBool,
) -> Result<SearchResults> {
    use std::sync::Mutex;
    let escaped;
    let pattern = if options.regex {
        pattern
    } else {
        escaped = regex::escape(pattern);
        &escaped
    };
    let hits = Mutex::new(Vec::new());
    let limited = AtomicBool::new(false);
    let bytes = Mutex::new(0usize);
    let result = search::visit(
        pattern,
        options.directory(),
        &search::Filters {
            hidden: options.hidden,
            ignore_case: options.ignore_case,
            extension: Some(&options.extension),
            ..Default::default()
        },
        &|| cancel.load(Ordering::Relaxed) || limited.load(Ordering::Relaxed),
        |hit| {
            let mut used = bytes
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut hits = hits
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let size = hit.path.as_os_str().len() + hit.text.len();
            if hits.len() == 2048 || size > (512 * 1024usize).saturating_sub(*used) {
                limited.store(true, Ordering::Relaxed);
            } else {
                *used += size;
                hits.push(hit);
            }
            Ok(())
        },
    );
    result?;
    let mut hits = hits.into_inner().expect("Verrou de résultats");
    hits.sort_by(|left, right| (&left.path, left.line).cmp(&(&right.path, right.line)));
    Ok(SearchResults::new(
        hits,
        limited.load(Ordering::Relaxed),
        false,
    ))
}

#[derive(Default)]
struct Capture {
    bytes: Vec<u8>,
    truncated: bool,
    cancel: Arc<AtomicBool>,
}

impl Write for Capture {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("Lecture annulée"));
        }
        let available = (512 * 1024usize).saturating_sub(self.bytes.len());
        let take = bytes.len().min(available);
        self.bytes.extend_from_slice(&bytes[..take]);
        if take < bytes.len() {
            self.truncated = true;
            return Err(io::Error::other("Aperçu limité à 512 Kio"));
        }
        Ok(take)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn horizontal_key(key: KeyCode, scroll: &mut u16, text: &str) {
    let max = text
        .lines()
        .map(|line| Line::from(line).width())
        .max()
        .unwrap_or(0)
        .min(u16::MAX as usize) as u16;
    *scroll = match key {
        KeyCode::Right => scroll.saturating_add(4).min(max),
        KeyCode::Left => scroll.saturating_sub(4),
        _ => *scroll,
    };
}

fn scroll_key(key: KeyCode, scroll: &mut u16, count: usize) {
    let max = count.saturating_sub(1).min(u16::MAX as usize) as u16;
    *scroll = match key {
        KeyCode::Down | KeyCode::Char('j') => scroll.saturating_add(1).min(max),
        KeyCode::Up | KeyCode::Char('k') => scroll.saturating_sub(1),
        KeyCode::PageDown => scroll.saturating_add(10).min(max),
        KeyCode::PageUp => scroll.saturating_sub(10),
        KeyCode::Home => 0,
        KeyCode::End => max,
        _ => *scroll,
    };
}
