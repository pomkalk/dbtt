use ratatui::{
    Frame,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
};

use crate::{
    app::{App, Modal, View},
    bindings::{
        Binding, CELL_DETAILS_BINDINGS, CELL_EDIT_BINDINGS, CONNECTION_INFO_BINDINGS,
        CONNECTIONS_BINDINGS, DATABASE_BINDINGS, DATABASE_VISIBILITY_BINDINGS,
        FILE_PICKER_BINDINGS, MODAL_BINDINGS, NEW_CONNECTION_BINDINGS, NEW_ROW_BINDINGS,
        NOTIFICATION_HISTORY_BINDINGS, PENDING_TABLE_CHANGES_BINDINGS, TABLE_COLUMNS_BINDINGS,
        TABLE_LIMIT_BINDINGS, TABLE_QUERY_BINDINGS, TEXT_INPUT_BINDINGS,
    },
    connection_form::FormOverlay,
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
    let area = centered_rect(82, 90, frame.area());
    frame.render_widget(Clear, area);

    let bindings = match app.view {
        View::Connections => CONNECTIONS_BINDINGS,
        View::Database(_) => DATABASE_BINDINGS,
    };

    let mut lines = vec![Line::from("Key bindings"), Line::from("")];
    append_bindings(&mut lines, bindings);

    append_modal_bindings(&mut lines, app);

    if matches!(app.modal, Some(Modal::NewConnection(_))) {
        lines.push(Line::from(""));
        lines.push(Line::from("New connection"));
        append_bindings(&mut lines, NEW_CONNECTION_BINDINGS);
    }

    lines.push(Line::from(""));
    lines.push(Line::from("Press ?, q, Enter, or Esc to close this help."));

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Help "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn append_modal_bindings(lines: &mut Vec<Line<'static>>, app: &App) {
    let Some(modal) = &app.modal else {
        return;
    };

    let section = match modal {
        Modal::ConfirmDelete { .. } => Some(("Modal", MODAL_BINDINGS)),
        Modal::ConnectionInfo { .. } => Some(("Connection info", CONNECTION_INFO_BINDINGS)),
        Modal::NotificationsHistory { details, .. } => {
            if details.is_some() {
                Some(("Notification details", CONNECTION_INFO_BINDINGS))
            } else {
                Some(("Notifications", NOTIFICATION_HISTORY_BINDINGS))
            }
        }
        Modal::DatabaseVisibility(_) => Some(("Visible databases", DATABASE_VISIBILITY_BINDINGS)),
        Modal::TableColumns(_) => Some(("Table columns", TABLE_COLUMNS_BINDINGS)),
        Modal::TableQuery(_) => Some(("Filter and sort", TABLE_QUERY_BINDINGS)),
        Modal::NewRow(_) => Some(("New row", NEW_ROW_BINDINGS)),
        Modal::CellEdit(_) => Some(("Edit cell", CELL_EDIT_BINDINGS)),
        Modal::PendingTableEdits(_) => {
            Some(("Pending table changes", PENDING_TABLE_CHANGES_BINDINGS))
        }
        Modal::TableLimitInput { .. } => Some(("Data limit", TABLE_LIMIT_BINDINGS)),
        Modal::CellDetails { .. } => Some(("Cell details", CELL_DETAILS_BINDINGS)),
        Modal::NewConnection(form) => match &form.overlay {
            Some(FormOverlay::FilePicker { .. }) => Some(("File picker", FILE_PICKER_BINDINGS)),
            Some(FormOverlay::TextInput { .. }) => Some(("Text input", TEXT_INPUT_BINDINGS)),
            Some(
                FormOverlay::DbKindDropdown
                | FormOverlay::ColorDropdown
                | FormOverlay::SshAuthDropdown,
            ) => Some(("Dropdown", NEW_CONNECTION_BINDINGS)),
            None => None,
        },
    };

    if let Some((title, bindings)) = section {
        lines.push(Line::from(""));
        lines.push(Line::from(title));
        append_bindings(lines, bindings);
    }
}

fn append_bindings(lines: &mut Vec<Line<'static>>, bindings: &[Binding]) {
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
}
