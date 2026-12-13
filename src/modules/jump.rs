//! Opt-in directory history. Queries print a path, never a shell command.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Serialize, Deserialize, Default)]
struct Visits {
    #[serde(default)]
    dirs: Vec<(String, u32)>,
}
impl Visits {
    fn add(&mut self, path: &Path) -> Result<()> {
        let p = path.canonicalize()?;
        ensure!(p.is_dir(), "Le chemin doit être un dossier");
        let s = p.to_str().context("Nom de dossier non UTF-8")?;
        ensure!(
            !s.chars().any(char::is_control),
            "Caractère de contrôle dans le chemin"
        );
        let score = self
            .dirs
            .iter()
            .position(|(name, _)| name == s)
            .map(|i| self.dirs.remove(i).1)
            .unwrap_or_default();
        self.dirs.insert(0, (s.into(), score.saturating_add(1)));
        self.dirs.truncate(500);
        Ok(())
    }
    fn find(&self, words: &[String]) -> Option<&str> {
        self.dirs
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| {
                !name.chars().any(char::is_control)
                    && words
                        .iter()
                        .all(|w| name.to_lowercase().contains(&w.to_lowercase()))
                    && Path::new(name).is_dir()
            })
            .max_by_key(|(i, (_, score))| u64::from(*score) * 1000 / (10 + *i as u64))
            .map(|(_, (name, _))| name.as_str())
    }
}
pub fn run(add: Option<PathBuf>, query: Vec<String>) -> Result<()> {
    let file = crate::config::path()?.with_file_name("directories.toml");
    let dir = file
        .parent()
        .context("Chemin de configuration introuvable")?;
    let _lock = if add.is_some() {
        fs::create_dir_all(dir)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("directories.lock"))?;
        lock.lock()?;
        Some(lock)
    } else {
        None
    };
    let mut list: Visits = match fs::read_to_string(&file) {
        Ok(t) => toml::from_str(&t)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Visits::default(),
        Err(e) => return Err(e.into()),
    };
    if let Some(path) = add {
        list.add(&path)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(toml::to_string(&list)?.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(file)?;
    } else {
        println!(
            "{}",
            list.find(&query)
                .context("Aucun dossier correspondant. Enregistrez un dossier avec sf z --add .")?
        );
    }
    Ok(())
}

/// Only the shell integration changes directories. Paths are always data.
pub fn init(shell: &str) -> Result<()> {
    let source = match shell {
        "zsh" => {
            r#"_sayf_visit() { command sf z --add "$PWD" >/dev/null 2>&1 || :; }
autoload -Uz add-zsh-hook
add-zsh-hook chpwd _sayf_visit
function sz() { local dest; dest="$(command sf z -- "$@")" && [[ -n "$dest" ]] && builtin cd -- "$dest"; }
_sayf_visit"#
        }
        "bash" => {
            r#"_sayf_visit() { local status=$?; if [[ "$PWD" != "${_sayf_last-}" ]]; then _sayf_last=$PWD; command sf z --add "$PWD" >/dev/null 2>&1 || :; fi; return "$status"; }
case "$(declare -p PROMPT_COMMAND 2>/dev/null)" in
  'declare -a '*) [[ " ${PROMPT_COMMAND[*]} " == *' _sayf_visit '* ]] || PROMPT_COMMAND+=(_sayf_visit) ;;
  *) case "${PROMPT_COMMAND-}" in *_sayf_visit*) ;; *) PROMPT_COMMAND="${PROMPT_COMMAND:+$PROMPT_COMMAND;}_sayf_visit";; esac ;;
esac
sz() { local dest; dest="$(command sf z -- "$@")" && [[ -n "$dest" ]] && builtin cd -- "$dest"; }
_sayf_visit"#
        }
        "fish" => {
            r#"function __sayf_visit --on-variable PWD
    command sf z --add "$PWD" >/dev/null 2>&1
end
function sz
    set -l dest (command sf z -- $argv)
    and test -n "$dest"
    and cd -- "$dest"
end
__sayf_visit"#
        }
        "powershell" | "pwsh" => {
            r#"function global:sz { $dest = & sf z -- @args; if ($LASTEXITCODE -eq 0 -and $dest) { Set-Location -LiteralPath $dest } }
if (-not $global:SayfPrompt) {
    $global:SayfPrompt = $function:prompt
    function global:prompt {
        $text = & $global:SayfPrompt
        if ($PWD.Provider.Name -eq 'FileSystem' -and $global:SayfLast -ne $PWD.Path) {
            $global:SayfLast = $PWD.Path
            $code = $global:LASTEXITCODE
            & sf z --add $PWD.Path 2>$null | Out-Null
            $global:LASTEXITCODE = $code
        }
        $text
    }
}"#
        }
        _ => anyhow::bail!("Choisissez bash, zsh, fish ou powershell"),
    };
    println!("{source}");
    Ok(())
}
