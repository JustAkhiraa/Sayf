use super::{theme::Palette, widgets::rounded_block};
use crate::{
    modules::catalog::{APPS, App, Source, normalize},
    os::Host,
};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn alternatives(a: &App, host: &Host) -> String {
    let ids: &[&str] = match a.id {
        "paintnet" | "photoshop" | "photocraft" => &["krita", "gimp"],
        "7zip" | "nanozip" | "keka" | "bandizip" | "peazip" => &["7zip", "peazip", "keka"],
        "onlyoffice" | "collabora" | "libreoffice" => &["libreoffice", "onlyoffice"],
        "chrome" | "brave" | "edge" | "firefox" | "safari" => &["firefox", "brave"],
        "vscode" | "sublime" => &["vscodium", "neovim"],
        "lmstudio" | "ollama" | "jan" => &["ollama", "jan"],
        _ => &[],
    };
    ids.iter()
        .filter_map(|id| {
            APPS.iter()
                .find(|b| b.id == *id && b.id != a.id && b.source(host).is_ok())
        })
        .map(|b| {
            format!(
                "{} · {}",
                b.name,
                b.tags.split_whitespace().next().unwrap_or(b.category)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn match_field<'a>(app: &'a App, query: &str) -> Option<(&'a str, usize, usize)> {
    for term in query.split_whitespace() {
        let word = normalize(term);
        if word.is_empty() {
            continue;
        }
        for field in [
            app.name,
            app.category,
            app.tags,
            app.id,
            if app.libre { "libre open source" } else { "" },
        ] {
            let mut offsets = vec![];
            let mut clean = String::new();
            for (i, g) in field.grapheme_indices(true) {
                let norm = normalize(g);
                offsets.extend(std::iter::repeat_n((i, i + g.len()), norm.len()));
                clean += &norm;
            }
            if let Some(i) = clean.find(&word) {
                return Some((field, offsets[i].0, offsets[i + word.len() - 1].1));
            }
        }
    }
    None
}
pub(super) fn reason(app: &App, query: &str, p: &Palette) -> Line<'static> {
    if let Some((field, start, end)) = match_field(app, query) {
        return Line::from(vec![
            Span::raw("Trouvé · "),
            Span::raw(field[..start].to_owned()),
            Span::styled(
                field[start..end].to_owned(),
                Style::default()
                    .fg(p.accent)
                    .add_modifier(Modifier::REVERSED | Modifier::BOLD),
            ),
            Span::raw(field[end..].to_owned()),
        ]);
    }
    Line::raw(app.tags)
}
fn source(s: Source) -> String {
    let (manager, id) = match s {
        Source::Cask(id) => ("Homebrew Cask", id),
        Source::Formula(id) => ("Homebrew", id),
        Source::Flatpak(id) => ("Flatpak", id),
        Source::Native(id) => ("Paquet système", id),
        Source::Winget(id) => ("WinGet", id),
    };
    format!("{manager} · {id}")
}
pub(super) fn draw(frame: &mut Frame, r: Rect, a: &App, host: &Host, query: &str, p: &Palette) {
    let title = Style::default()
        .fg(p.secondary)
        .add_modifier(Modifier::BOLD);
    let mut lines = vec![
        Line::styled(a.name, title),
        Line::raw(format!(
            "{} · {}",
            a.category,
            if a.libre {
                "Libre"
            } else {
                "Licence à vérifier"
            }
        )),
        reason(a, query, p),
    ];
    if !query.is_empty() && r.height >= 11 {
        lines.push(Line::raw(a.tags));
    }
    let install = a.source(host);
    lines.push(Line::styled(
        install.map_or_else(str::to_string, source),
        Style::default().fg(p.accent),
    ));
    if install.is_err() {
        let options = alternatives(a, host);
        if !options.is_empty() {
            lines.push(Line::styled("Autres choix", title));
            lines.extend(options.lines().map(|l| Line::raw(l.to_owned())));
        }
    }
    if r.height >= 13 {
        let systems = a.compatible_systems();
        if !systems.is_empty() {
            lines.push(Line::styled("Sources du catalogue", title));
            lines.push(Line::raw(systems));
        }
        if install.is_ok() {
            let peers = APPS
                .iter()
                .filter(|b| {
                    b.id != a.id
                        && b.category == a.category
                        && b.source(host).is_ok()
                        && b.tags
                            .split_whitespace()
                            .any(|word| a.tags.split_whitespace().any(|w| w == word))
                })
                .take(3)
                .map(|b| b.name)
                .collect::<Vec<_>>();
            if !peers.is_empty() {
                lines.push(Line::styled("Dans le même domaine", title));
                lines.push(Line::raw(peers.join(" · ")));
            }
        }
    }
    if !a.site.is_empty() {
        lines.push(Line::raw("F7  Site officiel"));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .block(rounded_block(p).title(" ╱ F8 Fiche "))
            .wrap(Wrap { trim: true }),
        r,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_accents_and_alternatives() -> anyhow::Result<()> {
        use anyhow::Context;
        let a = APPS
            .iter()
            .find(|a| a.id == "paintnet")
            .context("paint.net")?;
        let (field, i, j) = match_field(a, "creation").context("catégorie")?;
        assert_eq!(&field[i..j], "Création");
        let host = Host::fixture(crate::os::Platform::MacOS, &["brew"]);
        assert!(a.source(&host).is_err());
        assert!(alternatives(a, &host).contains("Krita"));
        assert!(alternatives(a, &host).contains("GIMP"));
        Ok(())
    }
}
