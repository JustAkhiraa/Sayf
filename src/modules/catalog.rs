use crate::os::{Host, Platform};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::LazyLock,
};

pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub libre: bool,
    pub tags: &'static str,
    keywords: String,
    windows: &'static str,
    mac: &'static str,
    linux: &'static str,
    debian: &'static str,
    pub site: &'static str,
}

pub(crate) fn normalize(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'ç' => 'c',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' => 'u',
            _ => c,
        })
        .collect()
}

pub static APPS: LazyLock<Vec<App>> = LazyLock::new(|| {
    include_str!("apps.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|line| {
            let fields: Vec<_> = line.split('|').collect();
            let &[
                id,
                name,
                category,
                license,
                tags,
                windows,
                mac,
                linux,
                site,
                debian,
            ] = fields.as_slice()
            else {
                return None;
            };
            let libre = license == "1";
            let license = if libre { "libre opensource" } else { "" };
            Some(App {
                id,
                name,
                category,
                libre,
                windows,
                mac,
                linux,
                debian,
                site,
                tags,
                keywords: normalize(&format!("{name} {id} {category} {tags} {license}")),
            })
        })
        .collect()
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Winget(&'static str),
    Cask(&'static str),
    Formula(&'static str),
    Flatpak(&'static str),
    Native(&'static str),
}

pub fn lookup(id: &str) -> Option<&'static App> {
    static INDEX: LazyLock<std::collections::BTreeMap<&str, &App>> =
        LazyLock::new(|| APPS.iter().map(|a| (a.id, a)).collect());
    INDEX.get(id).copied()
}
impl App {
    pub fn compatible_systems(&self) -> String {
        let mut v = vec![];
        if !self.windows.is_empty() {
            v.push("Windows");
        }
        if !self.mac.is_empty() {
            v.push("macOS");
        }
        if !self.linux.is_empty() {
            v.push("Flatpak");
        }
        if !self.debian.is_empty() {
            v.push("Debian");
        }
        v.join(" · ")
    }

    pub fn matches(&self, query: &str) -> bool {
        query
            .split_whitespace()
            .all(|word| self.keywords.contains(&normalize(word)))
    }

    pub fn source(&self, host: &Host) -> Result<Source, &'static str> {
        let missing = if self.site.is_empty() {
            "Indisponible"
        } else {
            "Site officiel"
        };
        match host.platform {
            Platform::Windows if !self.windows.is_empty() => {
                host.tool("winget").ok_or("WinGet requis")?;
                Ok(Source::Winget(self.windows))
            }
            Platform::MacOS if !self.mac.is_empty() => {
                if cfg!(target_arch = "x86_64")
                    && matches!(self.id, "chatgpt" | "lmstudio" | "gemini-desktop")
                {
                    return Err("Mac Apple Silicon requis");
                }
                host.tool("brew").ok_or("Homebrew requis")?;
                Ok(self
                    .mac
                    .strip_prefix('+')
                    .map_or(Source::Cask(self.mac), Source::Formula))
            }
            Platform::Windows | Platform::MacOS => Err(missing),
            platform => {
                if !self.linux.is_empty() && host.tool("flatpak").is_some() {
                    return Ok(Source::Flatpak(self.linux));
                }
                let native = match self.id {
                    _ if platform == Platform::Debian && !self.debian.is_empty() => {
                        Some(self.debian)
                    }
                    "git" | "ripgrep" | "jq" | "bat" | "neovim" | "vlc" | "gimp" | "blender"
                    | "inkscape" | "krita" | "audacity" | "libreoffice" | "qbittorrent"
                    | "keepassxc" | "kdenlive" | "thunderbird" | "kicad" | "syncthing"
                    | "calibre" | "darktable" | "ffmpeg" => Some(self.id),
                    "fd" => Some(if platform == Platform::Debian {
                        "fd-find"
                    } else {
                        "fd"
                    }),
                    "python" => Some(if platform == Platform::Arch {
                        "python"
                    } else {
                        "python3"
                    }),
                    "firefox" if platform != Platform::Debian => Some("firefox"),
                    _ => None,
                };
                if let Some(name) = native {
                    let tools: &[&str] = match platform {
                        Platform::Debian => &["apt-get", "nala"],
                        Platform::Arch => &["pacman", "paru", "yay"],
                        Platform::Fedora => &["dnf5", "dnf"],
                        Platform::NixOS => &["nix"],
                        _ => &[],
                    };
                    if tools.iter().any(|t| host.tool(t).is_some()) {
                        return Ok(Source::Native(name));
                    }
                    if platform == Platform::Debian && self.linux.is_empty() {
                        return Err("APT ou Nala requis");
                    }
                }
                if self.linux.is_empty() {
                    Err(missing)
                } else {
                    Err("Flatpak requis")
                }
            }
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    version: u8,
    pub apps: BTreeSet<String>,
}

impl Selection {
    pub fn new() -> Self {
        Self {
            version: 1,
            apps: BTreeSet::new(),
        }
    }
    // Only read package identifiers from the WinGetPackage subset of DSC.
    // Never execute resources or accept command lines from a portable list.
    fn from_dsc(text: &str) -> Result<Self> {
        let mut list = Self::new();
        let mut settings = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with("- resource:") {
                ensure!(
                    line == "- resource: Microsoft.WinGet.DSC/WinGetPackage",
                    "Ressource DSC non prise en charge"
                );
                settings = false;
            } else if line == "settings:" {
                settings = true;
            } else if settings && let Some(raw) = line.strip_prefix("id:") {
                settings = false;
                let package = raw.trim().trim_matches('"');
                // Accept previous WinGet IDs on import only. Installation still
                // requires an available source in the current catalogue.
                let id = APPS
                    .iter()
                    .find(|app| {
                        !app.windows.is_empty() && app.windows.eq_ignore_ascii_case(package)
                    })
                    .map(|app| app.id)
                    .or_else(|| match package.to_ascii_lowercase().as_str() {
                        "cisco.packettracer" => Some("packettracer"),
                        "collabora.collaboraoffice" => Some("collabora"),
                        "dbeaver.dbeaver" => Some("dbeaver"),
                        "keepassxc.keepassxc" => Some("keepassxc"),
                        "rustdesk.rustdesk" => Some("rustdesk"),
                        "vivalditechnologies.vivaldi" => Some("vivaldi"),
                        "vmware.workstationplayer" => Some("vmplayer"),
                        _ => None,
                    })
                    .context(format!("Paquet DSC inconnu · {package}"))?;
                list.apps.insert(id.to_owned());
            }
        }
        ensure!(!list.apps.is_empty(), "Aucun paquet WinGet reconnu");
        Ok(list)
    }
    pub fn load(path: &Path) -> Result<Self> {
        let mut contents = String::new();
        let input = File::open(path)?;
        ensure!(input.metadata()?.is_file(), "Fichier ordinaire requis");
        input.take(65537).read_to_string(&mut contents)?;
        ensure!(contents.len() <= 65536, "Liste trop grande");
        if contents.contains("Microsoft.WinGet.DSC/WinGetPackage") {
            return Self::from_dsc(&contents);
        }
        let list: Self = toml::from_str(contents.trim_start_matches('\u{feff}'))
            .context("Liste Sayf invalide")?;
        ensure!(list.version == 1, "Version de liste inconnue");
        ensure!(
            list.apps.iter().all(|id| !id.is_empty()
                && id.len() <= 80
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')),
            "Identifiant invalide"
        );
        Ok(list)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(toml::to_string_pretty(self)?.as_bytes())?;
        file.persist_noclobber(path)
            .context("Export impossible, choisissez un nouveau nom")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::pkg::catalog_plan;
    #[test]
    fn personal_list_round_trip() -> Result<()> {
        assert!(APPS.len() >= 500);
        for app in APPS.iter() {
            assert_eq!(lookup(app.id).map(|a| a.id), Some(app.id));
            assert!(
                app.site.is_empty() || app.site.starts_with("https://"),
                "{}",
                app.id
            );
            for package in [app.windows, app.mac, app.linux, app.debian] {
                assert!(
                    !package.starts_with('-') && !package.contains(char::is_whitespace),
                    "{}",
                    app.id
                );
            }
        }
        assert_eq!(APPS.len(), include_str!("apps.txt").lines().count() - 1);
        assert_eq!(
            APPS.len(),
            APPS.iter().map(|a| a.id).collect::<BTreeSet<_>>().len()
        );
        let mut list = Selection::new();
        assert!(list.apps.is_empty());
        list.apps
            .extend(["firefox", "paintnet", "vlc"].map(String::from));
        let temp = tempfile::tempdir()?;
        let file = temp.path().join("liste.toml");
        list.save(&file)?;
        assert!(list.save(&file).is_err());
        let restored = Selection::load(&file)?;
        assert_eq!(restored.apps, list.apps);
        let win = Host::fixture(Platform::Windows, &["winget"]);
        let mac = Host::fixture(Platform::MacOS, &["brew"]);
        let windows = catalog_plan(&win, &restored)?;
        assert_eq!(windows.step_count(), 3);
        assert!(windows.preview().contains("dotPDN.PaintDotNet"));
        let apple = catalog_plan(&mac, &restored)?.preview();
        assert!(apple.contains("firefox") && !apple.contains("PaintDotNet"));
        assert!(
            catalog_plan(&Host::fixture(Platform::Debian, &["flatpak"]), &list)?
                .preview()
                .contains("org.videolan.VLC")
        );
        Ok(())
    }
    #[test]
    fn aliases_and_dsc() -> Result<()> {
        for (text, id) in [
            ("paint.net", "paintnet"),
            ("qbittorent", "qbittorrent"),
            ("local send", "localsend"),
            ("artcraft", "photocraft"),
            ("cyber", "keepassxc"),
        ] {
            assert!(APPS.iter().any(|a| a.id == id && a.matches(text)));
        }
        let dsc = Selection::from_dsc(
            "- resource: Microsoft.WinGet.DSC/WinGetPackage\n  settings:\n    id: dbeaver.dbeaver",
        )?;
        assert!(dsc.apps.contains("dbeaver"));
        assert!(Selection::from_dsc("settings:\nid: --override").is_err());
        Ok(())
    }
}
