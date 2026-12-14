use crate::config::Lang;
use clap::Command;
use std::{collections::HashMap, sync::LazyLock};

static TRANSLATIONS: LazyLock<HashMap<String, Vec<String>>> = LazyLock::new(|| {
    include_str!("locales.txt")
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let (key, values) = line.split_once('|')?;
            let expand = |text: &str| text.replace("\\n", "\n");
            Some((expand(key), values.split('|').map(expand).collect()))
        })
        .collect()
});

pub fn translate(lang: Lang, english: &'static str) -> &'static str {
    let Some(index) = (lang as usize).checked_sub(Lang::Es as usize) else {
        return english;
    };
    TRANSLATIONS
        .get(english.trim())
        .and_then(|values| values.get(index))
        .map_or(english, String::as_str)
}

pub fn help(cli: Command, lang: Lang) -> Command {
    if lang == Lang::Fr {
        return french_help(cli);
    }
    let cli = translated_help(cli, lang);
    if lang == Lang::En {
        return cli;
    }
    let names: Vec<_> = cli
        .get_subcommands()
        .map(|command| command.get_name().to_owned())
        .collect();
    let headings =
        |command: Command| {
            let usage = translate(lang, "Usage");
            command.help_template(format!(
            "{{before-help}}{{about-section}}{usage}: {{usage}}\n\n{{all-args}}{{after-help}}"
        )).subcommand_help_heading(translate(lang, "Commands"))
            .subcommand_value_name(translate(lang, "COMMAND"))
        };
    let mut cli = headings(cli);
    for name in names {
        cli = cli.mut_subcommand(name, headings);
    }
    cli
}

pub fn help_text(lang: Lang, text: &str) -> String {
    if lang == Lang::Fr {
        return french_help_text(text);
    }
    let mut text = text.to_owned();
    for phrase in [
        "Print this message or the help of the given subcommand(s)",
        "Print help",
        "Print version",
    ] {
        text = text.replace(phrase, translate(lang, phrase));
    }
    for heading in ["Arguments", "Options"] {
        text = text.replace(
            &format!("\n{heading}:"),
            &format!("\n{}:", translate(lang, heading)),
        );
    }
    for label in ["possible values", "default", "aliases", "alias"] {
        let translated = translate(lang, if label == "alias" { "aliases" } else { label });
        text = text.replace(&format!("[{label}:"), &format!("[{translated}:"));
    }
    text.replace("\n  help ", &format!("\n  {} ", crate::vf::help_name(lang)))
}

pub fn french_help(cli: Command) -> Command {
    let names: Vec<_> = cli
        .get_subcommands()
        .map(|command| command.get_name().to_owned())
        .collect();
    let mut cli = french_headings(cli);
    for name in names {
        cli = cli.mut_subcommand(name, french_headings);
    }
    cli
}

fn french_headings(command: Command) -> Command {
    command
        .help_template(
            "{before-help}{about-section}Utilisation : {usage}\n\n{all-args}{after-help}",
        )
        .subcommand_help_heading("Commandes")
        .subcommand_value_name("COMMANDE")
}

pub fn french_help_text(help: &str) -> String {
    help.replace(
        "Print this message or the help of the given subcommand(s)",
        "Afficher l’aide générale ou celle d’une commande",
    )
    .replace(
        "Print help (see more with '--help')",
        "Afficher un résumé (aide complète avec '--help')",
    )
    .replace(
        "Print help (see a summary with '-h')",
        "Afficher l’aide complète (résumé avec '-h')",
    )
    .replace("Print help", "Afficher l’aide")
    .replace("Print version", "Afficher la version")
    .replace("[possible values:", "[valeurs possibles :")
    .replace("[default:", "[par défaut :")
    .replace("[alias:", "[alias :")
    .replace("[aliases:", "[alias :")
    .replace("\n  help ", "\n  aide ")
    .replace("--help", "--aide")
}

fn translated_help(mut cli: Command, lang: Lang) -> Command {
    cli = cli.about(translate(
        lang,
        "Sayf · Terminal utilities in one executable",
    ));
    let commands = [
        (
            "ask",
            "Suggest a Sayf command or preview a file operation",
            &[
                ("directory", "Directory to inspect for a file preview"),
                ("prefix", "Prefix for chronological renaming"),
                ("select", "Regular expression applied to file names"),
            ][..],
        ),
        (
            "fetch",
            "Download Debian packages",
            &[
                ("fast", "Compare mirror response times"),
                ("dry_run", "Show the plan without executing commands"),
            ],
        ),
        ("h", "Recent operations", &[("limit", "Result limit")]),
        ("backup", "Save display settings", &[]),
        (
            "reset",
            "Restore default settings",
            &[
                ("display_only", "Display only"),
                ("apply", "Apply the previewed change"),
            ],
        ),
        (
            "restore",
            "Preview or restore display settings",
            &[("apply", "Apply the previewed change")],
        ),
        (
            "undo",
            "Roll back the Nix user profile",
            &[("apply", "Apply the previewed change")],
        ),
        ("simple", "Open the simple menu", &[]),
        ("e", "Edit a UTF-8 file", &[]),
        (
            "du",
            "Explore disk usage",
            &[
                ("allocated", "Count allocated blocks on Unix"),
                ("top", "Show the largest entries"),
            ],
        ),
        ("z", "Find saved folders", &[]),
        ("plan", "Show the package plan", &[]),
        ("self-update", "Update Sayf", &[]),
        ("fr", "Configure French command names", &[]),
        (
            "info",
            "Show system and configuration information",
            &[("short", "Show a compact summary")],
        ),
        (
            "doctor",
            "Check tools and the update plan",
            &[("updates", "Check for available package updates")],
        ),
        ("completions", "Generate shell completions", &[]),
        ("lang", "Show or set the interface language", &[]),
        ("theme", "Show or set the color theme", &[]),
        ("u", "Update packages on this platform", PACKAGE),
        ("i", "Install packages", PACKAGE),
        ("rm", "Remove packages", PACKAGE),
        (
            "l",
            "List files",
            &[
                ("all", "Include hidden entries"),
                ("long", "Show sizes, types and Git status"),
                ("tree", "Display files and folders as a tree"),
            ],
        ),
        (
            "c",
            "Read a file",
            &[
                ("number", "Show line numbers"),
                ("plain", "Copy the original bytes"),
                ("git", "Show changes from the last Git commit"),
                ("color", "Syntax colors (NO_COLOR takes precedence)"),
            ],
        ),
        (
            "f",
            "Search file names and contents",
            &[
                ("hidden", "Include hidden entries"),
                ("ignore_case", "Ignore letter case"),
                ("literal", "Search for the exact text entered"),
                ("extension", "Limit results to a file extension"),
                ("names", "Search names only"),
                ("content", "Search contents only"),
                ("count", "Count matches"),
                ("depth", "Maximum depth"),
                ("limit", "Result limit"),
                ("exclude", "Exclude a path pattern"),
            ],
        ),
        (
            "s",
            "Show system activity",
            &[
                ("once", "Print a single snapshot"),
                ("top", "Show the top five processes"),
                ("memory", "Sort by memory usage"),
                ("disks", "Sort disks by free space"),
                ("interval", "Refresh interval in milliseconds"),
            ],
        ),
    ];
    for (name, description, flags) in commands {
        cli = cli.mut_subcommand(name, |command| {
            let mut command = command.about(translate(lang, description));
            for (id, description) in flags {
                command = command.mut_arg(*id, |arg| arg.help(translate(lang, description)));
            }
            command
        });
    }
    cli
}

const PACKAGE: &[(&str, &str)] = &[
    ("dry_run", "Show the plan without executing commands"),
    ("verbose", "Show the package manager output"),
];

/// Translate the application message only. Keep tool output and OS diagnostics intact.
pub fn diagnostic(lang: Lang, message: &str) -> String {
    if lang == Lang::Fr {
        return message.to_owned();
    }
    for (prefix, key) in [
        (
            "Le module pkg est désactivé dans config.toml",
            "Package management disabled",
        ),
        ("Le module pkg est désactivé", "Package management disabled"),
        ("Module paquets désactivé", "Package management disabled"),
        ("Module files désactivé", "File tools disabled"),
        (
            "Le module files est désactivé dans config.toml",
            "File tools disabled",
        ),
        (
            "Le module search est désactivé dans config.toml",
            "Search disabled",
        ),
        (
            "Le module sys est désactivé dans config.toml",
            "System monitor disabled",
        ),
        (
            "Terminal interactif requis",
            "An interactive terminal is required",
        ),
        (
            "Expression régulière invalide",
            "Invalid regular expression",
        ),
        (
            "Aucun dossier correspondant. Enregistrez un dossier avec sf z --add .",
            "No matching folder",
        ),
        (
            "Le Cockpit requiert un terminal interactif. Lancez `sf --help` pour voir les commandes.",
            "An interactive terminal is required",
        ),
    ] {
        if let Some(tail) = message.strip_prefix(prefix) {
            return format!("{}{}", translate(lang, key), tail);
        }
    }
    message.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_one_translation_per_added_language() {
        let mut keys = std::collections::HashSet::new();
        for row in include_str!("locales.txt")
            .lines()
            .filter(|row| !row.is_empty() && !row.starts_with('#'))
        {
            let mut cells = row.split('|');
            let key = cells.next().unwrap();
            assert!(keys.insert(key), "duplicate key: {key}");
            assert_eq!(
                cells.filter(|cell| !cell.trim().is_empty()).count(),
                Lang::ALL.len() - 2,
                "{key}"
            );
        }
    }
}
