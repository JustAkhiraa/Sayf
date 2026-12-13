use std::{
    collections::BTreeMap,
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Debian,
    NixOS,
    Arch,
    Fedora,
    MacOS,
    Windows,
    Other,
}

#[derive(Debug, thiserror::Error)]
#[error("Lecture de {path}")]
pub struct DetectionError {
    path: &'static str,
    #[source]
    source: io::Error,
}

pub struct Host {
    pub platform: Platform,
    pub label: String,
    managers: BTreeMap<&'static str, PathBuf>,
}

impl Host {
    #[cfg(test)]
    pub(crate) fn fixture(platform: Platform, tools: &[&'static str]) -> Self {
        Self {
            platform,
            label: format!("{platform:?}"),
            managers: tools
                .iter()
                .map(|&name| (name, PathBuf::from(name)))
                .collect(),
        }
    }

    pub fn detect() -> Result<Self, DetectionError> {
        let (platform, label) = match env::consts::OS {
            "linux" => {
                let release = read_linux_release()?;
                // A Nix build sandbox has no os-release. Only pick the profile
                // backend when both the build environment and nix are present.
                let id = if release.is_empty()
                    && env::var_os("NIX_BUILD_TOP").is_some()
                    && which::which("nix").is_ok()
                {
                    "nixos"
                } else {
                    field(&release, "ID")
                };
                let platform = std::iter::once(id)
                    .chain(field(&release, "ID_LIKE").split_whitespace())
                    .find_map(linux_family)
                    .unwrap_or(Platform::Other);
                let name = field(&release, "PRETTY_NAME");
                let label = if name.is_empty() {
                    format!("Linux {id}").trim_end().to_owned()
                } else {
                    name.to_owned()
                };
                (platform, label)
            }
            "macos" => (Platform::MacOS, "macOS".to_owned()),
            "windows" => (Platform::Windows, "Windows".to_owned()),
            other => (Platform::Other, other.to_owned()),
        };

        let names: &[&str] = match platform {
            Platform::Debian => &["apt-get", "nala", "flatpak", "sudo", "dpkg-query"],
            Platform::NixOS => &["nix", "nixos-rebuild", "sudo", "flatpak"],
            Platform::Arch => &["paru", "yay", "pacman", "sudo", "flatpak"],
            Platform::Fedora => &["dnf5", "dnf", "sudo", "flatpak", "rpm"],
            Platform::MacOS => &["brew", "mas"],
            Platform::Windows => &["winget", "scoop", "pwsh", "powershell"],
            Platform::Other => &["flatpak"],
        };

        let managers = names
            .iter()
            .filter_map(|&name| {
                let path = which::which(name).ok()?;
                Some((name, path))
            })
            .collect();

        Ok(Self {
            platform,
            label,
            managers,
        })
    }

    pub fn available_tools(&self) -> impl Iterator<Item = &str> {
        self.managers.keys().copied()
    }

    pub fn tool(&self, name: &str) -> Option<&Path> {
        self.managers.get(name).map(PathBuf::as_path)
    }
}

fn read_linux_release() -> Result<String, DetectionError> {
    match fs::read_to_string("/etc/os-release") {
        Ok(contents) => Ok(contents),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match fs::read_to_string("/usr/lib/os-release") {
                Ok(contents) => Ok(contents),
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
                Err(source) => Err(DetectionError {
                    path: "/usr/lib/os-release",
                    source,
                }),
            }
        }
        Err(source) => Err(DetectionError {
            path: "/etc/os-release",
            source,
        }),
    }
}

fn field<'a>(release: &'a str, key: &str) -> &'a str {
    release
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name == key).then(|| value.trim().trim_matches(['"', '\'']))
        })
        .unwrap_or_default()
}

fn linux_family(id: &str) -> Option<Platform> {
    match id {
        "debian" | "ubuntu" => Some(Platform::Debian),
        "nixos" => Some(Platform::NixOS),
        "arch" | "manjaro" | "endeavouros" => Some(Platform::Arch),
        "fedora" => Some(Platform::Fedora),
        _ => None,
    }
}
