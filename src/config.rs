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

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Obsidian,
    Parchment,
    Contrast,
    Mono,
}

impl Theme {
    pub const ALL: [Self; 4] = [Self::Obsidian, Self::Parchment, Self::Contrast, Self::Mono];

    pub fn name(self) -> &'static str {
        match self {
            Self::Obsidian => "obsidian",
            Self::Parchment => "parchment",
            Self::Contrast => "contrast",
            Self::Mono => "mono",
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Obsidian => lang.text("Obsidienne", "Obsidian"),
            Self::Parchment => lang.text("Papier", "Parchment"),
            Self::Contrast => lang.text("Contraste fort", "High contrast"),
            Self::Mono => lang.text("Monochrome", "Monochrome"),
        }
    }

    pub fn allows_color(self) -> bool {
        !matches!(self, Self::Mono)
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

fn edit_config(edit: impl FnOnce(&mut toml_edit::DocumentMut) -> Result<()>) -> Result<()> {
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
