use crate::config::{Lang, VfMode};

pub fn suggest(request: &str, lang: Lang, vf: VfMode) -> String {
    let request = request.to_lowercase().replace(['é', 'è', 'ê'], "e");
    let words: Vec<_> = request.split(|ch: char| !ch.is_alphanumeric()).collect();
    let matches = |keywords: &[&str]| keywords.iter().any(|keyword| words.contains(keyword));
    let native = |command| crate::vf::preferred(command, lang, vf);
    let (command, risk, explanation) =
        if matches(&["renommer", "rename"]) {
            return lang
                .text(
                    "Le renommage en lot est hors du catalogue actuel. Aucune commande générée.",
                    "Batch renaming is outside the current catalogue. No command was generated.",
                )
                .into();
        } else if matches(&["supprimer", "remove", "delete", "desinstaller", "uninstall"]) {
            if !matches(&[
                "paquet",
                "paquets",
                "package",
                "packages",
                "application",
                "applications",
            ]) {
                return lang
                    .text(
                        "Précisez s’il s’agit de fichiers ou de paquets. Aucune cible déduite.",
                        "Specify whether you mean files or packages. No target was inferred.",
                    )
                    .into();
            }
            (
                format!("sf {} NOM_DU_PAQUET --dry-run", native("rm")),
                lang.text("Suppression", "Removal"),
                lang.text(
                    "Remplacez NOM_DU_PAQUET pour prévisualiser les paquets ciblés.",
                    "Replace NOM_DU_PAQUET to preview the targeted packages.",
                ),
            )
        } else if matches(&["installer", "install"]) {
            (
                format!("sf {} NOM_DU_PAQUET --dry-run", native("i")),
                lang.text("Modification", "Modification"),
                lang.text(
                    "Remplacez NOM_DU_PAQUET pour prévisualiser l’installation.",
                    "Replace NOM_DU_PAQUET to preview the installation.",
                ),
            )
        } else if matches(&["maj", "update", "upgrade", "jour"]) {
            (
                format!("sf {} --dry-run", native("u")),
                lang.text("Modification", "Modification"),
                lang.text(
                    "Affiche le plan de mise à jour pour votre système.",
                    "Shows the update plan for your system.",
                ),
            )
        } else if matches(&[
            "cpu", "ram", "memoire", "memory", "disques", "disks", "moniteur",
        ]) {
            (
                format!("sf {} --once", native("s")),
                lang.text("Lecture seule", "Read only"),
                lang.text(
                    "Affiche un relevé du système.",
                    "Shows a single system snapshot.",
                ),
            )
        } else if matches(&["chercher", "rechercher", "trouver", "search", "find"]) {
            (
                format!("sf {} 'MOTIF' .", native("f")),
                lang.text("Lecture seule", "Read only"),
                lang.text(
                    "Remplacez MOTIF par une expression régulière.",
                    "Replace MOTIF with a regular expression.",
                ),
            )
        } else if matches(&["lister", "arbre", "arborescence", "list", "tree"]) {
            (
                format!("sf {} -t .", native("l")),
                lang.text("Lecture seule", "Read only"),
                lang.text(
                    "Affiche l’arborescence du dossier courant.",
                    "Shows the current folder as a tree.",
                ),
            )
        } else {
            return lang.text(
            "Aucune recette connue. Essayez « voir la RAM » ou « mettre à jour les paquets ».",
            "No matching recipe. Try “show RAM” or “update packages”.",
        ).into();
        };
    format!(
        "{command}\n\n{} · {risk}\n{explanation}",
        lang.text("Action", "Action")
    )
}

pub fn preview_files(
    request: &str,
    directory: &std::path::Path,
    prefix: Option<&str>,
    selection: Option<&str>,
    lang: Lang,
) -> anyhow::Result<String> {
    use anyhow::{Context, ensure};
    use std::{collections::BTreeSet, ffi::OsString, fs, time::SystemTime};

    let words = request.to_lowercase();
    let words: Vec<_> = words.split(|ch: char| !ch.is_alphanumeric()).collect();
    let rename = words
        .iter()
        .any(|word| matches!(*word, "renommer" | "rename"));
    let delete = words
        .iter()
        .any(|word| matches!(*word, "supprimer" | "remove" | "delete"));
    ensure!(
        rename != delete,
        "Indiquez une seule action : renommer ou supprimer."
    );
    let directory = directory
        .canonicalize()
        .with_context(|| format!("Impossible de lire {}", directory.display()))?;
    let pattern = selection
        .map(regex::bytes::Regex::new)
        .transpose()
        .context("Motif de sélection invalide")?;
    if rename {
        let prefix = prefix.context("Indiquez le préfixe avec --prefix.")?;
        ensure!(
            !prefix.is_empty()
                && prefix
                    .chars()
                    .all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_'),
            "Le préfixe peut contenir des lettres, des chiffres, des tirets et des underscores."
        );
    } else {
        ensure!(
            pattern.is_some(),
            "Indiquez le motif de sélection avec --select."
        );
        ensure!(prefix.is_none(), "--prefix s’utilise avec un renommage.");
    }

    let mut existing = BTreeSet::new();
    let mut candidates = Vec::new();
    for entry in fs::read_dir(&directory)? {
        let entry = entry?;
        let name = entry.file_name();
        existing.insert(name.to_string_lossy().to_lowercase());
        if !entry.file_type()?.is_file()
            || name.as_encoded_bytes().starts_with(b".")
            || pattern
                .as_ref()
                .is_some_and(|pattern| !pattern.is_match(name.as_encoded_bytes()))
        {
            continue;
        }
        let date = if rename {
            entry.metadata()?.modified()?
        } else {
            SystemTime::UNIX_EPOCH
        };
        candidates.push((date, name));
    }
    candidates.sort();
    let escaped = |name: &std::ffi::OsStr| name.to_string_lossy().escape_debug().to_string();
    let mut rows = vec![format!(
        "{} · {} · {}",
        lang.text("Aperçu", "Preview"),
        if rename {
            lang.text("Renommage", "Rename")
        } else {
            lang.text("Suppression", "Removal")
        },
        directory.display().to_string().escape_debug(),
    )];
    for (index, (_, original)) in candidates.iter().enumerate() {
        if let Some(prefix) = prefix {
            let mut destination = OsString::from(format!("{prefix}{}", index + 1));
            if let Some(extension) = std::path::Path::new(original).extension() {
                destination.push(".");
                destination.push(extension);
            }
            if &destination != original {
                ensure!(
                    !existing.contains(&destination.to_string_lossy().to_lowercase()),
                    "La cible « {} » existe déjà.",
                    escaped(&destination)
                );
            }
            rows.push(format!("{} → {}", escaped(original), escaped(&destination)));
        } else {
            rows.push(format!("− {}", escaped(original)));
        }
    }
    if candidates.is_empty() {
        rows.push(
            lang.text("Aucun fichier sélectionné.", "No files selected.")
                .into(),
        );
    }
    Ok(rows.join("\n"))
}
