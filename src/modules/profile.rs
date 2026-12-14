//! Portable visual settings, with no executable aliases, local paths or host state.
use crate::config::{self, Config, Interface, Lang, ResetScope, Theme};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    version: u8,
    theme: Theme,
    lang: Lang,
    guided: bool,
    interface: Interface,
}
fn safe(mut p: Interface) -> Interface {
    p.manager.clear();
    p.reboot = None;
    p.validate();
    p
}
pub fn save(conf: &Config, path: &Path) -> Result<()> {
    let p = Profile {
        version: 1,
        theme: conf.theme,
        lang: conf.lang,
        guided: conf.guided,
        interface: safe(conf.interface.clone()),
    };
    let mut f = tempfile::NamedTempFile::new_in(
        path.parent()
            .filter(|x| !x.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    f.write_all(toml::to_string_pretty(&p)?.as_bytes())?;
    f.as_file().sync_all()?;
    f.persist_noclobber(path)?;
    Ok(())
}
pub fn restore(path: &Path, apply: bool) -> Result<()> {
    let m = fs::symlink_metadata(path)?;
    ensure!(m.is_file() && m.len() <= 32768, "Profil invalide");
    let p: Profile = toml::from_str(&fs::read_to_string(path)?)?;
    ensure!(p.version == 1, "Version de profil inconnue");
    let interface = safe(p.interface);
    println!(
        "{} · {} · {} · {}",
        p.theme.name(),
        p.lang.label(),
        if interface.simple {
            "Accueil simplifié"
        } else {
            "Accueil complet"
        },
        if interface.calm {
            "Mouvements réduits"
        } else {
            "Mouvements standard"
        }
    );
    if !apply {
        println!("Aucun changement · ajoutez --apply pour restaurer");
        return Ok(());
    }
    config::edit_config(|doc| {
        let mut settings = interface;
        let previous: Config = toml::from_str(&doc.to_string())?;
        settings.manager = previous.interface.manager;
        settings.reboot = previous.interface.reboot;
        doc["theme"] = toml_edit::value(p.theme.name());
        doc["lang"] = toml_edit::value(p.lang.name());
        doc["guided"] = toml_edit::value(p.guided);
        doc["interface"] = toml_edit::Item::Table(
            toml::to_string(&settings)?
                .parse::<toml_edit::DocumentMut>()?
                .into_table(),
        );
        Ok(())
    })
}

impl ResetScope {
    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Display => lang.text("Affichage seul", "Display only"),
            Self::Cockpit => lang.text("Tous les réglages du Cockpit", "All Cockpit settings"),
        }
    }

    pub fn description(self, lang: Lang) -> &'static str {
        match self {
            Self::Display => lang.text(
                "Thème Obsidienne, menu complet et affichage standard. Langue et modules conservés.",
                "Obsidian theme, full menu and standard display. Keep language and modules.",
            ),
            Self::Cockpit => lang.text(
                "Affichage par défaut, français, mode FR désactivé et quatre modules actifs.",
                "Default display, French language, French command mode off and all four modules on.",
            ),
        }
    }
}

pub fn reset(lang: Lang, scope: ResetScope, apply: bool) -> Result<()> {
    println!("{}\n{}", scope.label(lang), scope.description(lang));
    println!(
        "{}",
        lang.text(
            "Favoris, listes et alias conservés.",
            "Favorites, lists and aliases are kept.",
        )
    );
    if !apply {
        let options = if scope == ResetScope::Display {
            " --display-only"
        } else {
            ""
        };
        println!(
            "{} · sf reset{options} --apply",
            lang.text("Aperçu sans modification", "Preview only",)
        );
        return Ok(());
    }
    config::reset_defaults(scope)?;
    println!(
        "{}",
        lang.text("✓ Réglages par défaut rétablis", "✓ Defaults restored")
    );
    Ok(())
}
