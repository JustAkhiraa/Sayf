use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Write},
    path::PathBuf,
};

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub theme: Theme,
    pub lang: Lang,
    pub vf_mode: VfMode,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub guided: bool,
    #[serde(skip_serializing_if = "Interface::standard")]
    pub interface: Interface,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<String>,
    pub modules: Modules,
    pub packages: Packages,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub aliases: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VfMode {
    #[default]
    Off,
    Mixte,
    Strict,
}

impl VfMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Mixte => "mixte",
            Self::Strict => "strict",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum Lang {
    #[default]
    Fr,
    En,
    Es,
    De,
    It,
    Ar,
    Ru,
    Pt,
    Zh,
    Ja,
}

impl Lang {
    pub const ALL: [Self; 10] = [
        Self::Fr,
        Self::En,
        Self::Es,
        Self::De,
        Self::It,
        Self::Ar,
        Self::Ru,
        Self::Pt,
        Self::Zh,
        Self::Ja,
    ];

    pub fn name(self) -> &'static str {
        ["fr", "en", "es", "de", "it", "ar", "ru", "pt", "zh", "ja"][self as usize]
    }

    pub fn label(self) -> &'static str {
        [
            "Français",
            "English",
            "Español",
            "Deutsch",
            "Italiano",
            "العربية",
            "Русский",
            "Português",
            "简体中文",
            "日本語",
        ][self as usize]
    }

    pub fn text(self, french: &'static str, english: &'static str) -> &'static str {
        if self == Self::Fr {
            french
        } else {
            crate::i18n::translate(self, english)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    Dark,
    Light,
    Accessible,
}

impl Family {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Dark => lang.text("Sombre", "Dark"),
            Self::Light => lang.text("Clair", "Light"),
            Self::Accessible => lang.text("Contraste", "Contrast"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Obsidian,
    Aurora,
    Boreal,
    Cobalt,
    Ember,
    Forest,
    Midnight,
    Orchid,
    Plum,
    Parchment,
    Linen,
    Glacier,
    Mint,
    Petal,
    Lavender,
    Sand,
    Contrast,
    Snow,
    Amber,
    Mono,
}

impl Theme {
    pub const ALL: [Self; 20] = [
        Self::Obsidian,
        Self::Aurora,
        Self::Boreal,
        Self::Cobalt,
        Self::Ember,
        Self::Forest,
        Self::Midnight,
        Self::Orchid,
        Self::Plum,
        Self::Parchment,
        Self::Linen,
        Self::Glacier,
        Self::Mint,
        Self::Petal,
        Self::Lavender,
        Self::Sand,
        Self::Contrast,
        Self::Snow,
        Self::Amber,
        Self::Mono,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Obsidian => "obsidian",
            Self::Aurora => "aurora",
            Self::Boreal => "boreal",
            Self::Cobalt => "cobalt",
            Self::Ember => "ember",
            Self::Forest => "forest",
            Self::Midnight => "midnight",
            Self::Orchid => "orchid",
            Self::Plum => "plum",
            Self::Parchment => "parchment",
            Self::Linen => "linen",
            Self::Glacier => "glacier",
            Self::Mint => "mint",
            Self::Petal => "petal",
            Self::Lavender => "lavender",
            Self::Sand => "sand",
            Self::Contrast => "contrast",
            Self::Snow => "snow",
            Self::Amber => "amber",
            Self::Mono => "mono",
        }
    }
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Obsidian => lang.text("Obsidienne", "Obsidian"),
            Self::Aurora => lang.text("Aurore", "Aurora"),
            Self::Boreal => lang.text("Boréal", "Boreal"),
            Self::Cobalt => lang.text("Cobalt", "Cobalt"),
            Self::Ember => lang.text("Braise", "Ember"),
            Self::Forest => lang.text("Forêt", "Forest"),
            Self::Midnight => lang.text("Minuit", "Midnight"),
            Self::Orchid => lang.text("Orchidée", "Orchid"),
            Self::Plum => lang.text("Prune", "Plum"),
            Self::Parchment => lang.text("Papier", "Parchment"),
            Self::Linen => lang.text("Lin", "Linen"),
            Self::Glacier => lang.text("Glacier", "Glacier"),
            Self::Mint => lang.text("Menthe", "Mint"),
            Self::Petal => lang.text("Pétale", "Petal"),
            Self::Lavender => lang.text("Lavande", "Lavender"),
            Self::Sand => lang.text("Sable", "Sand"),
            Self::Contrast => lang.text("Contraste fort", "High contrast"),
            Self::Snow => lang.text("Neige", "Snow"),
            Self::Amber => lang.text("Ambre", "Amber"),
            Self::Mono => lang.text("Monochrome", "Monochrome"),
        }
    }

    pub fn family(self) -> Family {
        match self {
            Self::Obsidian
            | Self::Aurora
            | Self::Boreal
            | Self::Cobalt
            | Self::Ember
            | Self::Forest
            | Self::Midnight
            | Self::Orchid
            | Self::Plum => Family::Dark,
            Self::Parchment
            | Self::Linen
            | Self::Glacier
            | Self::Mint
            | Self::Petal
            | Self::Lavender
            | Self::Sand => Family::Light,
            Self::Contrast | Self::Snow | Self::Amber | Self::Mono => Family::Accessible,
        }
    }

    pub fn is_light(self) -> bool {
        self.family() == Family::Light || self == Self::Snow
    }

    pub fn allows_color(self) -> bool {
        self != Self::Mono
    }

    // Background, text, primary accent and secondary accent.
    pub fn colors(self) -> [u32; 4] {
        match self {
            Self::Obsidian => [0x0f111a, 0xe2e8f0, 0xf9bf5e, 0x38bdf8],
            Self::Aurora => [0x121429, 0xe8eeff, 0xc5a3ff, 0x5debd1],
            Self::Boreal => [0x112324, 0xedfaf5, 0x85edbd, 0x94cafa],
            Self::Cobalt => [0x081c39, 0xe5f3ff, 0x77ceff, 0xffcc77],
            Self::Ember => [0x241615, 0xffeee2, 0xff9874, 0xffd671],
            Self::Forest => [0x102117, 0xe2f5df, 0xc7e881, 0x59ddba],
            Self::Midnight => [0x080e1c, 0xe0ecff, 0x9db3ff, 0x6ae4fb],
            Self::Orchid => [0x241629, 0xffeaff, 0xfda4d7, 0xc1b0ff],
            Self::Plum => [0x261727, 0xffe7ee, 0xffa4b2, 0xffc985],
            Self::Parchment => [0xfdf5e6, 0x1e293b, 0x782343, 0x1d4ed8],
            Self::Linen => [0xf7f2e9, 0x322920, 0x814100, 0x216150],
            Self::Glacier => [0xeff8ff, 0x142945, 0x1d4c96, 0x006365],
            Self::Mint => [0xedfbf3, 0x17392a, 0x14603c, 0x5d377e],
            Self::Petal => [0xfff0f5, 0x421f30, 0x992859, 0x6741a4],
            Self::Lavender => [0xf5f2ff, 0x251848, 0x5933a0, 0x146076],
            Self::Sand => [0xfcf4dc, 0x3b3020, 0x8c390b, 0x355876],
            Self::Contrast => [0x000000, 0xffffff, 0xffff55, 0x66ffff],
            Self::Snow => [0xffffff, 0x000000, 0x000080, 0x790025],
            Self::Amber => [0x000000, 0xfff4ca, 0xffc843, 0xffe498],
            Self::Mono => [0x000000, 0xffffff, 0xffffff, 0xffffff],
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Modules {
    pub pkg: bool,
    pub files: bool,
    pub search: bool,
    pub sys: bool,
}

#[derive(Clone, Copy)]
pub enum Module {
    Packages,
    Files,
    Search,
    System,
}

impl Module {
    pub const ALL: [Self; 4] = [Self::Packages, Self::Files, Self::Search, Self::System];

    pub fn key(self) -> &'static str {
        match self {
            Self::Packages => "pkg",
            Self::Files => "files",
            Self::Search => "search",
            Self::System => "sys",
        }
    }

    pub fn enabled(self, modules: &Modules) -> bool {
        match self {
            Self::Packages => modules.pkg,
            Self::Files => modules.files,
            Self::Search => modules.search,
            Self::System => modules.sys,
        }
    }
}

impl Default for Modules {
    fn default() -> Self {
        Self {
            pkg: true,
            files: true,
            search: true,
            sys: true,
        }
    }
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Packages {
    pub nix_flake: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Dossier de configuration introuvable")]
    NoDirectory,
    #[error("Configuration invalide dans {path}")]
    Invalid {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
}

pub fn path() -> Result<PathBuf, ConfigError> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            let home_key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
            env::var_os(home_key)
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|home| home.join(".config"))
        })
        .ok_or(ConfigError::NoDirectory)?;
    Ok(base.join("sayf").join("config.toml"))
}

pub fn load(create: bool) -> Result<Config> {
    let path = path()?;
    match fs::read_to_string(&path) {
        Ok(contents) => parse(&path, &contents),
        Err(error) if error.kind() == io::ErrorKind::NotFound && !create => Ok(Config::default()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let directory = path
                .parent()
                .context("Dossier parent de la configuration introuvable")?;
            fs::create_dir_all(directory)
                .with_context(|| format!("Création de {}", directory.display()))?;
            let config = Config::default();
            let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
            temporary.write_all(toml::to_string_pretty(&config)?.as_bytes())?;
            match temporary.persist_noclobber(&path) {
                Ok(_) => Ok(config),
                Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
                    let contents = fs::read_to_string(&path)
                        .with_context(|| format!("Lecture de {}", path.display()))?;
                    parse(&path, &contents)
                }
                Err(error) => {
                    Err(error.error).with_context(|| format!("Création de {}", path.display()))
                }
            }
        }
        Err(error) => Err(error).with_context(|| format!("Lecture de {}", path.display())),
    }
}

pub fn set_theme(theme: Theme) -> Result<()> {
    set_preference("theme", theme.name())
}

pub fn set_lang(lang: Lang) -> Result<()> {
    set_preference("lang", lang.name())
}

pub fn set_vf(mode: VfMode) -> Result<()> {
    set_preference("vf_mode", mode.name())
}

pub fn set_guided(enabled: bool) -> Result<()> {
    edit_config(|document| {
        set_value(document.as_table_mut(), "guided", enabled.into());
        Ok(())
    })
}

pub fn set_favorite(path: &str, enabled: bool) -> Result<()> {
    edit_config(|document| {
        let list = document
            .entry("favorites")
            .or_insert(toml_edit::value(toml_edit::Array::new()));
        let list = list.as_array_mut().context("Liste des favoris invalide")?;
        let index = list.iter().position(|item| item.as_str() == Some(path));
        if let Some(index) = index {
            if !enabled {
                list.remove(index);
            }
        } else if enabled {
            list.push(path);
        }
        Ok(())
    })
}

fn set_preference(key: &str, choice: &str) -> Result<()> {
    edit_config(|document| {
        set_value(document.as_table_mut(), key, toml_edit::Value::from(choice));
        Ok(())
    })
}

pub fn set_module(module: Module, enabled: bool) -> Result<()> {
    edit_config(|document| {
        let modules = document
            .entry("modules")
            .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
        let table = modules
            .as_table_like_mut()
            .context("Section modules invalide")?;
        set_value(table, module.key(), toml_edit::Value::from(enabled));
        Ok(())
    })
}

fn set_value(table: &mut dyn toml_edit::TableLike, key: &str, mut value: toml_edit::Value) {
    if let Some(previous) = table.get_mut(key).and_then(toml_edit::Item::as_value_mut) {
        *value.decor_mut() = previous.decor().clone();
        *previous = value;
    } else {
        table.insert(key, toml_edit::Item::Value(value));
    }
}

pub(crate) fn edit_config(
    edit: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<()>,
) -> Result<()> {
    let path = path()?;
    let directory = path
        .parent()
        .context("Dossier parent de la configuration introuvable")?;
    fs::create_dir_all(directory)
        .with_context(|| format!("Création de {}", directory.display()))?;
    let lock = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(directory.join("config.lock"))?;
    lock.lock()
        .context("Verrouillage de la configuration Sayf")?;
    let contents = match fs::read_to_string(&path) {
        Ok(contents) => {
            // Validate before editing so a malformed configuration stays intact.
            parse(&path, &contents)?;
            Some(contents)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error).with_context(|| format!("Lecture de {}", path.display())),
    };
    let source = match &contents {
        Some(contents) => contents.clone(),
        None => toml::to_string_pretty(&Config::default())?,
    };
    let edited = {
        let mut document = source
            .parse::<toml_edit::DocumentMut>()
            .with_context(|| format!("Configuration invalide dans {}", path.display()))?;
        edit(&mut document)?;
        document.to_string()
    };
    let path = if contents.is_some() {
        fs::canonicalize(&path).with_context(|| format!("Résolution de {}", path.display()))?
    } else {
        path
    };
    let directory = path
        .parent()
        .context("Dossier parent de la configuration introuvable")?;
    fs::create_dir_all(directory)
        .with_context(|| format!("Création de {}", directory.display()))?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory)?;
    temporary.write_all(edited.as_bytes())?;
    let result = if contents.is_some() {
        temporary.persist(&path)
    } else {
        temporary.persist_noclobber(&path)
    };
    result
        .map(|_| ())
        .map_err(|error| error.error)
        .with_context(|| format!("Enregistrement de la configuration dans {}", path.display()))
}

fn parse(path: &std::path::Path, contents: &str) -> Result<Config> {
    Ok(
        toml::from_str(contents).map_err(|source| ConfigError::Invalid {
            path: path.to_path_buf(),
            source,
        })?,
    )
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Interface {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dashboard: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reading: bool,
    pub simple: bool,
    pub calm: bool,
    pub density: usize,
    pub guide: bool,
    pub ansi: bool,
    pub ascii: bool,
    pub celebrate: bool,
    pub pinned: Option<usize>,
    pub layout: String,
    pub custom: String,
    pub threshold: u8,
    pub reboot: Option<u64>,
    pub manager: String,
}

impl Interface {
    fn standard(&self) -> bool {
        self == &Self::default()
    }
    pub fn validate(&mut self) {
        self.density = self.density.min(2);
        self.pinned = self.pinned.filter(|i| *i < 9);
        self.threshold = self.threshold.min(100);
        for layout in [&mut self.layout, &mut self.custom] {
            let mut seen = String::new();
            for c in layout.chars() {
                if "cdn".contains(c) && !seen.contains(c) {
                    seen.push(c);
                }
            }
            *layout = seen;
        }
        if self
            .reboot
            .is_some_and(|boot| boot.abs_diff(sysinfo::System::boot_time()) > 2)
        {
            self.reboot = None;
        }
    }
}

pub fn save_interface(settings: &Interface) -> Result<()> {
    edit_config(|doc| {
        let table = toml::to_string(settings)?.parse::<toml_edit::DocumentMut>()?;
        doc["interface"] = toml_edit::Item::Table(table.into_table());
        Ok(())
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResetScope {
    Display,
    Cockpit,
}

/// Update existing keys in place to keep comments and extensions. Missing keys already
/// use the installed defaults. The package manager and reboot reminder are host state.
fn reset_document(doc: &mut toml_edit::DocumentMut, scope: ResetScope) -> Result<()> {
    let defaults = Config::default();
    let reset = |table: &mut dyn toml_edit::TableLike, key: &str, value: toml_edit::Value| {
        if table.contains_key(key) {
            set_value(table, key, value);
        }
    };
    reset(doc.as_table_mut(), "theme", defaults.theme.name().into());
    reset(doc.as_table_mut(), "guided", defaults.guided.into());
    if let Some(section) = doc.get_mut("interface") {
        let interface = section
            .as_table_like_mut()
            .context("Section interface invalide")?;
        let visual = &defaults.interface;
        let values = toml::to_string(visual)?.parse::<toml_edit::DocumentMut>()?;
        for (key, item) in values.iter() {
            if !matches!(key, "manager" | "reboot")
                && let Some(value) = item.as_value()
            {
                reset(interface, key, value.clone());
            }
        }
        // These defaults are omitted by the interface serializer.
        reset(interface, "reading", visual.reading.into());
        reset(interface, "dashboard", visual.dashboard.into());
        interface.remove("pinned");
    }
    if scope == ResetScope::Cockpit {
        reset(doc.as_table_mut(), "lang", defaults.lang.name().into());
        reset(
            doc.as_table_mut(),
            "vf_mode",
            defaults.vf_mode.name().into(),
        );
        if let Some(section) = doc.get_mut("modules") {
            let modules = section
                .as_table_like_mut()
                .context("Section modules invalide")?;
            for module in Module::ALL {
                reset(
                    modules,
                    module.key(),
                    module.enabled(&defaults.modules).into(),
                );
            }
        }
    }
    Ok(())
}

pub fn reset_defaults(scope: ResetScope) -> Result<()> {
    edit_config(|doc| reset_document(doc, scope))
}
