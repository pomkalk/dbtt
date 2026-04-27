use ratatui::{
    Frame,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
};

use crate::{
    app::{App, Modal, View},
    bindings::{CONNECTIONS_BINDINGS, DATABASE_BINDINGS, MODAL_BINDINGS, NEW_CONNECTION_BINDINGS},
};

use super::layout::centered_rect;

pub(super) fn render_footer(frame: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let bindings = match app.view {
        View::Connections => {
            "j/k: select | c/Enter: connect | R: refresh | n: new | e: edit | i: info | I: notifications | t: test | d: delete | ?: help | q/Q: quit"
        }
        View::Database(_) => {
            "R: refresh | i/Enter: inspect | e: edit | A: new row | D: duplicate row | */%: filter | Ctrl+d: delete row | u/U: undo | Ctrl+A: pending | v/V: columns | n/p: pages | Ctrl+u: half up | M: limit | c: count | Ctrl+O: table list | q: connections"
        }
    };

    let footer = Paragraph::new(Line::from(Span::styled(
        format!("{bindings} | press ? for help"),
        Style::default().fg(Color::Yellow),
    )));
    frame.render_widget(footer, area);
}

pub(super) fn render_help(frame: &mut Frame, app: &App) {
    let area = centered_rect(62, 62, frame.area());
    frame.render_widget(Clear, area);

    let bindings = match app.view {
        View::Connections => CONNECTIONS_BINDINGS,
        View::Database(_) => DATABASE_BINDINGS,
    };

    let mut lines = vec![Line::from("Key bindings"), Line::from("")];
    lines.extend(bindings.iter().map(|binding| {
        Line::from(vec![
            Span::styled(
                format!("{:<14}", binding.keys),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(binding.description),
        ])
    }));

    if matches!(app.modal, Some(Modal::ConfirmDelete { .. })) {
        lines.push(Line::from(""));
        lines.push(Line::from("Modal"));
        lines.extend(MODAL_BINDINGS.iter().map(|binding| {
            Line::from(vec![
                Span::styled(
                    format!("{:<14}", binding.keys),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(binding.description),
            ])
        }));
    }

    if matches!(app.modal, Some(Modal::NewConnection(_))) {
        lines.push(Line::from(""));
        lines.push(Line::from("New connection"));
        lines.extend(NEW_CONNECTION_BINDINGS.iter().map(|binding| {
            Line::from(vec![
                Span::styled(
                    format!("{:<14}", binding.keys),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(binding.description),
            ])
        }));
    }

    lines.push(Line::from(""));
    lines.push(Line::from("Press ?, q, Enter, or Esc to close this help."));

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Help "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}
