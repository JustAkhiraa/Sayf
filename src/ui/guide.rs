use super::{
    state::View,
    theme::Palette,
    widgets::{render_footer, rounded_block},
};
use crate::config::Lang;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::Line,
    widgets::{Padding, Paragraph, Wrap},
};

pub(super) const PAGES: usize = 4;

pub(super) fn hint(view: &View, lang: Lang) -> &'static str {
    match view {
        View::Menu => lang.text(
            "↑ ↓ Choisir · Entrée ouvrir · F1 Guide",
            "↑ ↓ Choose · Enter open · F1 Guide",
        ),
        View::Favorites(_) => lang.text(
            "Entrée ouvre le favori sélectionné.",
            "Enter opens the selected favorite.",
        ),
        View::SearchResults(_) => lang.text(
            "Choisissez un résultat avec ↑ ou ↓.",
            "Choose a result with ↑ or ↓.",
        ),
        View::Explorer(_) => lang.text(
            "Entrée ouvre le fichier ou le dossier.",
            "Enter opens the file or folder.",
        ),
        View::Input { .. } => lang.text(
            "Saisissez une valeur, puis appuyez sur Entrée.",
            "Enter a value, then press Enter.",
        ),
        View::Confirm { .. } => lang.text(
            "Activez 3 pour simuler avant d’exécuter.",
            "Press 3 to preview before running.",
        ),
        View::Settings => lang.text(
            "Entrée change le réglage sélectionné.",
            "Enter changes the selected setting.",
        ),
        _ => lang.text(
            "F1 ouvre le guide du Cockpit.",
            "F1 opens the Cockpit guide.",
        ),
    }
}

pub(super) fn draw(
    frame: &mut Frame,
    area: Rect,
    page: usize,
    lang: Lang,
    palette: &Palette,
) -> (Rect, Rect) {
    let [body, footer] = Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).areas(area);
    let pages = [
        (
            lang.text("Se déplacer", "Moving around"),
            lang.text("Utilisez ↑ et ↓ pour choisir une action.\nEntrée ouvre l’action.\nÉchap revient à l’écran précédent.", "Use ↑ and ↓ to choose an action.\nEnter opens it.\nEsc goes back."),
        ),
        (
            lang.text("Trouver et lire un fichier", "Finding and reading a file"),
            lang.text("Depuis l’accueil, appuyez sur 6 pour chercher un mot.\nChoisissez un résultat et appuyez sur Entrée.\nDans le lecteur, / cherche dans l’aperçu.", "From Home, press 6 to find a word.\nChoose a result and press Enter.\nIn the reader, / searches the preview."),
        ),
        (
            lang.text("Retrouver un dossier", "Finding a folder again"),
            lang.text("Dans la liste de fichiers, B met la sélection en favori.\nMaj+B met le dossier courant en favori.\nDepuis l’accueil, F2 ouvre le carnet de favoris.", "In the file list, B bookmarks the selection.\nShift+B bookmarks the current folder.\nFrom Home, F2 opens favorites."),
        ),
        (
            lang.text("Prévisualiser une opération", "Previewing an operation"),
            lang.text("Ouvrez une action de la section Paquets.\nAppuyez sur 3 pour activer la simulation.\nO affiche les étapes sans modifier les paquets.", "Open an action in Packages.\nPress 3 to enable the dry run.\nO shows the steps without changing packages."),
        ),
    ];
    let (title, instructions) = pages[page];
    let accent = Style::default()
        .fg(palette.accent)
        .add_modifier(Modifier::BOLD);
    let block = rounded_block(palette)
        .padding(Padding::horizontal(1))
        .title(format!(
            " {} {}/{} ",
            lang.text("Guide", "Guide"),
            page + 1,
            PAGES
        ));
    let lines = [Line::styled(title, accent), Line::default()]
        .into_iter()
        .chain(instructions.lines().map(Line::raw))
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(lines).block(block).wrap(Wrap { trim: true }),
        body,
    );
    render_footer(
        frame,
        footer,
        lang.text("[Échap] Fermer\n[←] Précédent", "[Esc] Close\n[←] Previous"),
        if page + 1 == PAGES {
            lang.text("[Entrée] Terminer", "[Enter] Finish")
        } else {
            lang.text("[Entrée] Suivant", "[Enter] Next")
        },
        palette,
    )
}
