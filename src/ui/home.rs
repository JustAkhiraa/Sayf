use super::{
    state::{App, ITEMS, menu_help, menu_items},
    theme::Palette,
    widgets::rounded_block,
};
use crate::config::Config;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Padding, Paragraph, Wrap},
};

pub(super) fn draw(
    frame: &mut Frame,
    body: Rect,
    app: &mut App,
    config: &Config,
    palette: &Palette,
) {
    let lang = config.lang;
    let groups = [
        lang.text("Paquets", "Packages"),
        lang.text("Fichiers", "Files"),
        lang.text("Système et réglages", "System and settings"),
    ];
    let labels = menu_items(lang);
    let selected = app.selection.selected().unwrap_or_default();
    let wide = body.width >= 76;
    let rows = (ITEMS.len() + groups.len()) as u16;
    let [menu, details] = if wide {
        Layout::horizontal([Constraint::Length(34), Constraint::Min(1)])
            .spacing(2)
            .areas(body)
    } else {
        Layout::vertical([Constraint::Length(rows), Constraint::Min(0)]).areas(body)
    };
    let accent = Style::default().fg(palette.accent);
    let section = Style::default()
        .fg(palette.secondary)
        .add_modifier(Modifier::BOLD);

    for (group, heading) in groups.into_iter().enumerate() {
        let top = menu.y + group as u16 * 4;
        frame.render_widget(
            Paragraph::new(format!("  {heading}")).style(section),
            Rect::new(menu.x, top, menu.width, 1),
        );
        for offset in 0..3 {
            let index = group * 3 + offset;
            let row = Rect::new(menu.x, top + 1 + offset as u16, menu.width, 1);
            app.menu_rows[index] = row;
            let disabled = !App::enabled(index, config);
            let focused = selected == index;
            let key = if focused { "›" } else { " " };
            let suffix = if disabled {
                lang.text(" · désactivé", " · disabled")
            } else {
                ""
            };
            let style = if focused {
                accent.add_modifier(Modifier::BOLD | Modifier::REVERSED)
            } else {
                Style::default()
            };
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(format!(" {key} {}  ", index + 1), accent),
                    Span::raw(format!("{}{suffix}", labels[index])),
                ]))
                .style(style),
                row,
            );
        }
    }

    let help = if App::enabled(selected, config) {
        menu_help(lang)[selected]
    } else {
        lang.text(
            "Activez cette fonction dans les paramètres.",
            "Enable this feature in settings.",
        )
    };
    if wide {
        let card = rounded_block(palette)
            .padding(Padding::horizontal(2))
            .title(format!(
                " {} ",
                lang.text("Action sélectionnée", "Selected action")
            ));
        let lines = vec![
            Line::styled(labels[selected], accent.add_modifier(Modifier::BOLD)),
            Line::default(),
            Line::raw(help),
        ];
        let area = Rect::new(details.x, details.y, details.width, details.height.min(7));
        frame.render_widget(
            Paragraph::new(lines).block(card).wrap(Wrap { trim: true }),
            area,
        );
    } else if details.height >= 2 {
        frame.render_widget(Paragraph::new(help).wrap(Wrap { trim: true }), details);
    }
}
