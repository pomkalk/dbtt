use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
};

use crate::{
    app::{App, Modal, View},
    connection_form::{
        CONNECTION_COLORS, DB_KINDS, FormFocus, FormOverlay, FormTab, NewConnectionForm,
        SSH_AUTH_KINDS, SshAuthKind,
    },
    connections::Connection,
    database_view::{
        CellEditForm, DatabaseVisibilityForm, NewRowField, NewRowForm, PendingTableChange,
        PendingTableDelete, PendingTableEdit, PendingTableEditsForm, PendingTableInsert,
        TableColumnsForm, TableQueryFocus, TableQueryForm,
    },
    file_picker::FilePickerState,
};

mod chrome;
mod connections;
mod database;
mod database_nav;
mod layout;
mod notifications_modal;
mod style;
mod table_data;
mod table_properties;
mod text;

use chrome::{render_footer, render_help};
use connections::render_connections;
use database::render_database;
use layout::{cell_details_area, centered_rect};
use notifications_modal::render_notifications_history_modal;
use style::{connection_color, tab_style};
use text::{
    json_highlighted_lines, masked_value, table_query_suggestions_for_render, text_cursor_position,
    truncate, value_or_placeholder,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let [body_area, footer_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(frame.area());

    if matches!(app.view, View::Connections) {
        render_connections(frame, app, body_area);
    } else if let View::Database(state) = &mut app.view {
        render_database(frame, body_area, state);
    }

    render_footer(frame, app, footer_area);

    if let Some(modal) = &app.modal {
        render_modal(frame, app, modal);
    }

    if app.show_help {
        render_help(frame, app);
    }

    if !matches!(app.modal, Some(Modal::NotificationsHistory { .. })) {
        super::notifications::render(frame, &app.notifications);
    }
}

fn render_modal(frame: &mut Frame, app: &App, modal: &Modal) {
    match modal {
        Modal::ConfirmDelete {
            connection_name, ..
        } => {
            let area = centered_rect(52, 24, frame.area());
            frame.render_widget(Clear, area);
            let text = vec![
                Line::from(format!("Delete connection `{connection_name}`?")),
                Line::from(""),
                Line::from("This action is a placeholder for now."),
                Line::from(""),
                Line::from("y/Enter: confirm | n/Esc/q: cancel"),
            ];
            let paragraph = Paragraph::new(text)
                .block(Block::bordered().title(" Confirm delete "))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true });
            frame.render_widget(paragraph, area);
        }
        Modal::ConnectionInfo { connection } => render_connection_info_modal(frame, connection),
        Modal::NotificationsHistory {
            selected,
            details,
            previous,
        } => {
            if let Some(previous) = previous {
                render_modal(frame, app, previous);
            }
            render_notifications_history_modal(frame, app, *selected, *details);
        }
        Modal::DatabaseVisibility(form) => render_database_visibility_modal(frame, form),
        Modal::TableColumns(form) => render_table_columns_modal(frame, form),
        Modal::TableQuery(form) => render_table_query_modal(frame, form),
        Modal::NewRow(form) => render_new_row_modal(frame, form),
        Modal::CellEdit(form) => render_cell_edit_modal(frame, form),
        Modal::PendingTableEdits(form) => render_pending_table_edits_modal(frame, form),
        Modal::TableLimitInput { value, cursor } => render_table_limit_modal(frame, value, *cursor),
        Modal::CellDetails {
            field_name,
            data_type,
            value,
            scroll_x,
            scroll_y,
            json_mode,
        } => render_cell_details_modal(
            frame, field_name, data_type, value, *scroll_x, *scroll_y, *json_mode,
        ),
        Modal::NewConnection(form) => render_new_connection_modal(frame, form),
    }
}

fn render_cell_details_modal(
    frame: &mut Frame,
    field_name: &str,
    data_type: &str,
    value: &str,
    scroll_x: usize,
    scroll_y: usize,
    json_mode: bool,
) {
    let area = cell_details_area(frame.area(), field_name, data_type, value);
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Cell details ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [meta_area, value_area, help_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(inner);
    let meta = vec![
        Line::from(vec![
            Span::styled("Field: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(field_name.to_string()),
        ]),
        Line::from(vec![
            Span::styled("Type:  ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(data_type.to_string()),
        ]),
        Line::from(if json_mode {
            Span::styled("Mode:  pretty JSON", Style::default().fg(Color::Cyan))
        } else {
            Span::raw("Mode:  raw")
        }),
    ];
    frame.render_widget(Paragraph::new(meta), meta_area);

    let value_lines = if json_mode {
        json_highlighted_lines(value)
    } else {
        value
            .lines()
            .map(|line| Line::from(line.to_string()))
            .collect()
    };
    let paragraph = Paragraph::new(value_lines)
        .block(Block::bordered().title(" Value "))
        .wrap(Wrap { trim: false })
        .scroll((
            scroll_y.min(u16::MAX as usize) as u16,
            scroll_x.min(u16::MAX as usize) as u16,
        ));
    frame.render_widget(paragraph, value_area);

    frame.render_widget(
        Paragraph::new("h/j/k/l or arrows: scroll | J: pretty JSON | Esc/q/Enter: close"),
        help_area,
    );
}

fn render_cell_edit_modal(frame: &mut Frame, form: &CellEditForm) {
    let area = cell_details_area(frame.area(), &form.field_name, &form.data_type, &form.value);
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Edit cell ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [meta_area, value_area, help_area] = Layout::vertical([
        Constraint::Length(4),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(inner);
    let new_value = if form.null_value {
        Span::styled("NULL", Style::default().fg(Color::Red))
    } else if form.value.is_empty() {
        Span::styled("[EMPTY]", Style::default().fg(Color::DarkGray))
    } else {
        Span::raw(form.value.clone())
    };
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled("Table: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(format!("{}.{}", form.database, form.entity)),
            ]),
            Line::from(vec![
                Span::styled("Field: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(form.field_name.clone()),
            ]),
            Line::from(vec![
                Span::styled("Type:  ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(form.data_type.clone()),
            ]),
            Line::from(vec![
                Span::styled("Value: ", Style::default().add_modifier(Modifier::BOLD)),
                new_value,
            ]),
        ]),
        meta_area,
    );
    frame.render_widget(
        Paragraph::new(form.value.clone())
            .block(Block::bordered().title(if form.null_value {
                " New value: NULL "
            } else {
                " New value * "
            }))
            .wrap(Wrap { trim: false }),
        value_area,
    );
    frame.render_widget(
        Paragraph::new(
            "Enter: queue edit | Ctrl+U: NULL | Left/Right/Home/End: cursor | Esc/q: cancel",
        ),
        help_area,
    );

    if !form.null_value {
        let cursor = form.cursor.min(form.value.len());
        let cursor_width = form.value[..cursor].chars().count();
        frame.set_cursor_position(Position::new(
            value_area.x + 1 + cursor_width.min(value_area.width.saturating_sub(2) as usize) as u16,
            value_area.y + 1,
        ));
    }
}

fn render_new_row_modal(frame: &mut Frame, form: &NewRowForm) {
    let area = centered_rect(78, 76, frame.area());
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" New row ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [list_area, help_area] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(1)]).areas(inner);
    let visible_rows = list_area.height.max(1) as usize;
    let start = modal_scroll_start(form.selected, visible_rows);
    let end = (start + visible_rows).min(form.fields.len());
    let lines = form.fields[start..end]
        .iter()
        .enumerate()
        .map(|(offset, field)| {
            let index = start + offset;
            new_row_field_line(field, index == form.selected)
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), list_area);
    frame.render_widget(
        Paragraph::new(
            "Up/Down or Tab: field | Left/Right: cursor | Ctrl+U: NULL | Ctrl+N: actions | Ctrl+S: queue insert | Esc/q: cancel",
        ),
        help_area,
    );

    if let Some(field) = form.fields.get(form.selected) {
        if !field.null_value {
            let visible_index = form.selected.saturating_sub(start);
            if visible_index < visible_rows {
                let label_width = 30usize;
                let cursor_width = field.value[..field.cursor.min(field.value.len())]
                    .chars()
                    .count();
                frame.set_cursor_position(Position::new(
                    list_area.x
                        + 2
                        + (label_width + cursor_width)
                            .min(list_area.width.saturating_sub(2) as usize)
                            as u16,
                    list_area.y + visible_index as u16,
                ));
            }
        }
    }

    if form.action_menu_open {
        render_new_row_action_menu(frame, area);
    }
}

fn new_row_field_line(field: &NewRowField, selected: bool) -> Line<'static> {
    let label_style = if selected {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    let value = if field.null_value {
        "NULL".to_string()
    } else if field.value.is_empty() {
        "[EMPTY]".to_string()
    } else {
        field.value.clone()
    };
    Line::from(vec![
        Span::styled(if selected { "> " } else { "  " }, label_style),
        Span::styled(
            format!(
                "{:<18} {:<10} ",
                truncate(&field.name, 18),
                truncate(&field.data_type, 10)
            ),
            label_style,
        ),
        Span::raw(value),
    ])
}

fn render_new_row_action_menu(frame: &mut Frame, parent: Rect) {
    let area = Rect {
        x: parent.x + parent.width.saturating_sub(34) / 2,
        y: parent.y + parent.height.saturating_sub(7) / 2,
        width: 34.min(parent.width),
        height: 7.min(parent.height),
    };
    frame.render_widget(Clear, area);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from("Actions"),
            Line::from(""),
            Line::from(vec![
                Span::styled("> ", Style::default().fg(Color::Cyan)),
                Span::styled(
                    "Generate UUIDv4",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(""),
            Line::from("Enter: apply | Esc/q: close"),
        ])
        .block(Block::bordered().title(" Field actions "))
        .wrap(Wrap { trim: true }),
        area,
    );
}

fn render_pending_table_edits_modal(frame: &mut Frame, form: &PendingTableEditsForm) {
    let area = centered_rect(82, 70, frame.area());
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Pending table changes ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [list_area, sql_area, help_area] = Layout::vertical([
        Constraint::Percentage(45),
        Constraint::Min(4),
        Constraint::Length(1),
    ])
    .areas(inner);

    if form.changes.is_empty() {
        frame.render_widget(
            Paragraph::new("No pending changes.").alignment(Alignment::Center),
            list_area,
        );
    } else {
        let visible_rows = list_area.height.max(1) as usize;
        let start = modal_scroll_start(form.selected, visible_rows);
        let end = (start + visible_rows).min(form.changes.len());
        let lines = form.changes[start..end]
            .iter()
            .enumerate()
            .map(|(offset, change)| {
                let index = start + offset;
                pending_change_line(index, change, index == form.selected)
            })
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(lines), list_area);
    }

    let sql = form
        .changes
        .get(form.selected)
        .map(|change| change.sql().to_string())
        .unwrap_or_else(|| "-".to_string());
    frame.render_widget(
        Paragraph::new(sql)
            .block(Block::bordered().title(" SQL "))
            .wrap(Wrap { trim: false }),
        sql_area,
    );
    frame.render_widget(
        Paragraph::new("j/k or arrows: select | d: remove | Ctrl+S: execute all | Esc/q: cancel"),
        help_area,
    );
}

fn pending_change_line(index: usize, change: &PendingTableChange, selected: bool) -> Line<'static> {
    match change {
        PendingTableChange::Edit(edit) => pending_edit_line(index, edit, selected),
        PendingTableChange::Delete(delete) => pending_delete_line(index, delete, selected),
        PendingTableChange::Insert(insert) => pending_insert_line(index, insert, selected),
    }
}

fn pending_edit_line(index: usize, edit: &PendingTableEdit, selected: bool) -> Line<'static> {
    let style = if selected {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    let value = edit
        .new_value
        .as_deref()
        .map(display_pending_value)
        .unwrap_or_else(|| "NULL".to_string());
    Line::from(vec![
        Span::styled(
            if selected { "> " } else { "  " },
            Style::default().fg(Color::Cyan),
        ),
        Span::styled(format!("{:>2}. ", index + 1), style),
        Span::styled(format!("{}.{}.", edit.database, edit.entity), style),
        Span::styled(edit.field_name.clone(), style.add_modifier(Modifier::BOLD)),
        Span::styled(format!(" ({})", edit.data_type), style.fg(Color::DarkGray)),
        Span::styled(" = ", style),
        Span::styled(value, style),
    ])
}

fn pending_delete_line(index: usize, delete: &PendingTableDelete, selected: bool) -> Line<'static> {
    let style = if selected {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Red)
    };
    Line::from(vec![
        Span::styled(
            if selected { "> " } else { "  " },
            Style::default().fg(Color::Cyan),
        ),
        Span::styled(format!("{:>2}. ", index + 1), style),
        Span::styled("DELETE ", style.add_modifier(Modifier::BOLD)),
        Span::styled(format!("{}.{}", delete.database, delete.entity), style),
        Span::styled(
            format!(" row #{}", delete.row_index + 1),
            style.fg(Color::DarkGray),
        ),
    ])
}

fn pending_insert_line(index: usize, insert: &PendingTableInsert, selected: bool) -> Line<'static> {
    let style = if selected {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Green)
    };
    Line::from(vec![
        Span::styled(
            if selected { "> " } else { "  " },
            Style::default().fg(Color::Cyan),
        ),
        Span::styled(format!("{:>2}. ", index + 1), style),
        Span::styled("INSERT ", style.add_modifier(Modifier::BOLD)),
        Span::styled(format!("{}.{}", insert.database, insert.entity), style),
        Span::styled(
            format!(" fields: {}", insert.values.len()),
            style.fg(Color::DarkGray),
        ),
    ])
}

fn display_pending_value(value: &str) -> String {
    if value.is_empty() {
        "[EMPTY]".to_string()
    } else {
        truncate(value, 42)
    }
}

fn modal_scroll_start(selected: usize, visible_rows: usize) -> usize {
    if visible_rows == 0 || selected < visible_rows {
        0
    } else {
        selected + 1 - visible_rows
    }
}

fn render_table_columns_modal(frame: &mut Frame, form: &TableColumnsForm) {
    let area = centered_rect(48, 62, frame.area());
    frame.render_widget(Clear, area);

    let mut lines = if form.columns.is_empty() {
        vec![Line::from("No columns found.")]
    } else {
        form.columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let focused = index == form.selected;
                let style = if focused {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                Line::from(vec![
                    Span::styled(
                        if focused { "> " } else { "  " },
                        Style::default().fg(Color::Cyan),
                    ),
                    Span::styled(if column.visible { "[x] " } else { "[ ] " }, style),
                    Span::styled(column.name.clone(), style),
                ])
            })
            .collect::<Vec<_>>()
    };
    lines.push(Line::from(""));
    lines.push(Line::from(
        "j/k or arrows: move | J/K: reorder | Space: toggle | Enter: save | Esc/q: cancel",
    ));

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Table columns "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_table_query_modal(frame: &mut Frame, form: &TableQueryForm) {
    let area = centered_rect(72, 64, frame.area());
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Filter and sort ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [filter_area, sort_area, suggestions_area, help_area] = Layout::vertical([
        Constraint::Percentage(48),
        Constraint::Length(3),
        Constraint::Length(4),
        Constraint::Length(1),
    ])
    .areas(inner);

    let filter_focused = form.focus == TableQueryFocus::Filter;
    let sort_focused = form.focus == TableQueryFocus::Sort;
    frame.render_widget(
        Paragraph::new(form.filter.clone())
            .block(Block::bordered().title(if filter_focused {
                " Filter WHERE * "
            } else {
                " Filter WHERE "
            }))
            .wrap(Wrap { trim: false }),
        filter_area,
    );
    frame.render_widget(
        Paragraph::new(form.sort.clone())
            .block(Block::bordered().title(if sort_focused {
                " Sort ORDER BY * "
            } else {
                " Sort ORDER BY "
            }))
            .wrap(Wrap { trim: false }),
        sort_area,
    );

    render_table_query_completion(frame, form, suggestions_area);

    frame.render_widget(
        Paragraph::new(
            "Tab/Shift+Tab: field | Ctrl+N/P: completion | Ctrl+S: apply | Enter: newline/accept | Esc/q: cancel",
        ),
        help_area,
    );

    let (cursor_area, cursor) = if filter_focused {
        (filter_area, form.filter_cursor.min(form.filter.len()))
    } else {
        (sort_area, form.sort_cursor.min(form.sort.len()))
    };
    let (cursor_x, cursor_y) = text_cursor_position(
        if filter_focused {
            &form.filter
        } else {
            &form.sort
        },
        cursor,
    );
    frame.set_cursor_position(Position::new(
        cursor_area.x + 1 + cursor_x,
        cursor_area.y + 1 + cursor_y,
    ));
}

fn render_table_query_completion(frame: &mut Frame, form: &TableQueryForm, area: Rect) {
    let suggestions = table_query_suggestions_for_render(form);
    if form.completion_open && !suggestions.is_empty() {
        let lines = suggestions
            .iter()
            .enumerate()
            .map(|(index, suggestion)| {
                let selected = index == form.completion_selected.min(suggestions.len() - 1);
                let style = if selected {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                Line::from(vec![
                    Span::styled(
                        if selected { "> " } else { "  " },
                        Style::default().fg(Color::Cyan),
                    ),
                    Span::styled(suggestion.clone(), style),
                ])
            })
            .collect::<Vec<_>>();
        frame.render_widget(Clear, area);
        frame.render_widget(
            Paragraph::new(lines)
                .block(Block::bordered().title(" Completion "))
                .wrap(Wrap { trim: false }),
            area,
        );
        return;
    }

    let suggestion_line = if suggestions.is_empty() {
        Line::from("Type a column prefix to show completion.")
    } else {
        Line::from(vec![
            Span::styled("Columns: ", Style::default().fg(Color::DarkGray)),
            Span::raw(suggestions.join("  ")),
            Span::styled("  Ctrl+N: open", Style::default().fg(Color::DarkGray)),
        ])
    };
    frame.render_widget(
        Paragraph::new(vec![
            suggestion_line,
            Line::from("Examples: status = 'active' AND amount > 10"),
            Line::from("Sort: created_at DESC, id ASC"),
        ])
        .block(Block::bordered().title(" Autocomplete ")),
        area,
    );
}

fn render_table_limit_modal(frame: &mut Frame, value: &str, cursor: usize) {
    let area = centered_rect(36, 20, frame.area());
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Data limit ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let lines = vec![
        Line::from("Enter new limit:"),
        Line::from(""),
        Line::from(value.to_string()),
        Line::from(""),
        Line::from("Left/Right: move | Backspace/Delete: delete | Enter: apply | Esc/q: cancel"),
    ];
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
    frame.set_cursor_position(Position::new(
        inner.x + cursor.min(value.len()) as u16,
        inner.y + 2,
    ));
}

fn render_database_visibility_modal(frame: &mut Frame, form: &DatabaseVisibilityForm) {
    let area = centered_rect(50, 58, frame.area());
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Visible databases ");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [list_area, help_area] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);

    let lines = if form.databases.is_empty() {
        vec![Line::from("No databases found.")]
    } else {
        let visible_rows = list_area.height.max(1) as usize;
        let start = modal_scroll_start(form.selected, visible_rows);
        let end = (start + visible_rows).min(form.databases.len());
        form.databases[start..end]
            .iter()
            .enumerate()
            .map(|(offset, database)| {
                let index = start + offset;
                let focused = index == form.selected;
                let style = if focused {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                };
                Line::from(vec![
                    Span::styled(
                        if focused { "> " } else { "  " },
                        Style::default().fg(Color::Cyan),
                    ),
                    Span::styled(if database.checked { "[x] " } else { "[ ] " }, style),
                    Span::styled(database.name.clone(), style),
                ])
            })
            .collect::<Vec<_>>()
    };

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), list_area);
    frame.render_widget(
        Paragraph::new("j/k or arrows: move | Space: toggle | Enter: save | Esc/q: cancel"),
        help_area,
    );
}

fn render_connection_info_modal(frame: &mut Frame, connection: &Connection) {
    let area = centered_rect(64, 58, frame.area());
    frame.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Name: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(connection.name.clone()),
        ]),
        Line::from(vec![
            Span::styled("ID: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(connection.id.clone()),
        ]),
        info_line("Driver", connection.driver.as_deref()),
        info_line("Database", connection.database.as_deref()),
        info_line("Host", connection.host.as_deref()),
        info_line(
            "Port",
            connection.port.map(|port| port.to_string()).as_deref(),
        ),
        info_line("User", connection.user.as_deref()),
        secret_line("Password", connection.password.as_deref()),
        info_line(
            "Connect timeout ms",
            connection
                .connect_timeout_ms
                .map(|timeout| timeout.to_string())
                .as_deref(),
        ),
        Line::from(""),
        Line::from(Span::styled(
            "SSH",
            Style::default().add_modifier(Modifier::BOLD),
        )),
        info_line(
            "Enabled",
            Some(if connection.use_ssh { "yes" } else { "no" }),
        ),
        info_line("Auth", connection.ssh_auth.as_deref()),
        info_line("Host", connection.ssh_host.as_deref()),
        info_line(
            "Port",
            connection.ssh_port.map(|port| port.to_string()).as_deref(),
        ),
        info_line("User", connection.ssh_user.as_deref()),
        secret_line("SSH password", connection.ssh_password.as_deref()),
        info_line("Private key", connection.ssh_private_key_path.as_deref()),
        secret_line(
            "Key passphrase",
            connection.ssh_private_key_passphrase.as_deref(),
        ),
        info_line(
            "Local forward port",
            connection
                .local_forward_port
                .map(|port| port.to_string())
                .as_deref(),
        ),
    ];

    lines.push(Line::from(""));
    lines.push(Line::from("Esc/q/Enter: close | ?: help"));

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Connection info "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_new_connection_modal(frame: &mut Frame, form: &NewConnectionForm) {
    let area = centered_rect(76, 84, frame.area());
    frame.render_widget(Clear, area);

    let title = if form.is_editing() {
        " Edit connection "
    } else {
        " New connection "
    };
    let block = Block::bordered().title(title);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [tabs_area, content_area, buttons_area, help_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(12),
        Constraint::Length(2),
        Constraint::Length(1),
    ])
    .areas(inner);

    render_form_tabs(frame, form, tabs_area);
    render_form_content(frame, form, content_area);
    render_form_buttons(frame, form, buttons_area);
    render_form_hint(frame, form, help_area);

    if let Some(overlay) = &form.overlay {
        render_connection_form_overlay(frame, form, overlay);
    }
}

fn render_form_tabs(frame: &mut Frame, form: &NewConnectionForm, area: Rect) {
    let connection_style = tab_style(form.tab == FormTab::Connection);
    let ssh_style = tab_style(form.tab == FormTab::Ssh);
    let line = Line::from(vec![
        Span::styled(" Connection [1] ", connection_style),
        Span::raw(" "),
        Span::styled(" SSH [2] ", ssh_style),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_form_content(frame: &mut Frame, form: &NewConnectionForm, area: Rect) {
    let lines = match form.tab {
        FormTab::Connection => connection_form_lines(form),
        FormTab::Ssh => ssh_form_lines(form),
    };
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), area);
}

fn connection_form_lines(form: &NewConnectionForm) -> Vec<Line<'static>> {
    let mut lines = vec![field_line(
        FormFocus::DbKind.label(),
        format!(
            "{} {}",
            form.db_kind.label(),
            if matches!(form.overlay, Some(FormOverlay::DbKindDropdown)) {
                "▲"
            } else {
                "▼"
            }
        ),
        form.focus == FormFocus::DbKind,
    )];

    lines.push(field_line(
        FormFocus::Name.label(),
        value_or_placeholder(&form.name, "analytics-prod"),
        form.focus == FormFocus::Name,
    ));

    lines.push(color_field_line(
        FormFocus::Color.label(),
        form.color.label(),
        form.color.config_value(),
        form.color.is_background(),
        form.focus == FormFocus::Color,
    ));

    match form.db_kind {
        crate::connection_form::DbKind::Sqlite => {
            lines.push(field_line(
                FormFocus::SqlitePath.label(),
                value_or_placeholder(&form.sqlite_path, "/path/to/database.sqlite"),
                form.focus == FormFocus::SqlitePath,
            ));
        }
        _ => {
            lines.extend([
                field_line(
                    FormFocus::Host.label(),
                    value_or_placeholder(&form.host, "localhost"),
                    form.focus == FormFocus::Host,
                ),
                field_line(
                    FormFocus::Port.label(),
                    form.port.clone(),
                    form.focus == FormFocus::Port,
                ),
                field_line(
                    FormFocus::Database.label(),
                    value_or_placeholder(&form.database, "database"),
                    form.focus == FormFocus::Database,
                ),
                field_line(
                    FormFocus::User.label(),
                    value_or_placeholder(&form.user, "user"),
                    form.focus == FormFocus::User,
                ),
                field_line(
                    FormFocus::Password.label(),
                    masked_value(&form.password),
                    form.focus == FormFocus::Password,
                ),
                field_line(
                    FormFocus::ConnectTimeoutMs.label(),
                    form.connect_timeout_ms.clone(),
                    form.focus == FormFocus::ConnectTimeoutMs,
                ),
            ]);
        }
    }

    lines
}

fn ssh_form_lines(form: &NewConnectionForm) -> Vec<Line<'static>> {
    let mut lines = vec![
        field_line(
            FormFocus::SshEnabled.label(),
            if form.ssh_enabled { "[x]" } else { "[ ]" },
            form.focus == FormFocus::SshEnabled,
        ),
        field_line(
            FormFocus::SshAuthKind.label(),
            format!("{} ▼", form.ssh_auth_kind.label()),
            form.focus == FormFocus::SshAuthKind,
        ),
        field_line(
            FormFocus::SshHost.label(),
            value_or_placeholder(&form.ssh_host, "bastion.example.com"),
            form.focus == FormFocus::SshHost,
        ),
        field_line(
            FormFocus::SshPort.label(),
            form.ssh_port.clone(),
            form.focus == FormFocus::SshPort,
        ),
        field_line(
            FormFocus::SshUser.label(),
            value_or_placeholder(&form.ssh_user, "ssh-user"),
            form.focus == FormFocus::SshUser,
        ),
        field_line(
            FormFocus::LocalForwardPort.label(),
            value_or_placeholder(&form.local_forward_port, "3307"),
            form.focus == FormFocus::LocalForwardPort,
        ),
    ];

    match form.ssh_auth_kind {
        SshAuthKind::PrivateKey => lines.push(field_line(
            FormFocus::SshPrivateKeyPath.label(),
            value_or_placeholder(&form.ssh_private_key_path, "~/.ssh/id_rsa"),
            form.focus == FormFocus::SshPrivateKeyPath,
        )),
        SshAuthKind::Password => lines.push(field_line(
            FormFocus::SshPassword.label(),
            masked_value(&form.ssh_password),
            form.focus == FormFocus::SshPassword,
        )),
    }

    if form.ssh_auth_kind == SshAuthKind::PrivateKey {
        lines.push(field_line(
            FormFocus::SshPrivateKeyPassphrase.label(),
            masked_value(&form.ssh_private_key_passphrase),
            form.focus == FormFocus::SshPrivateKeyPassphrase,
        ));
    }

    lines
}

fn render_form_buttons(frame: &mut Frame, form: &NewConnectionForm, area: Rect) {
    let line = Line::from(vec![
        button_span("Cancel Esc", form.focus == FormFocus::CancelButton),
        Span::raw("  "),
        button_span("Test Ctrl+T", form.focus == FormFocus::TestButton),
        Span::raw("  "),
        button_span("Save Ctrl+S", form.focus == FormFocus::SaveButton),
    ]);
    frame.render_widget(Paragraph::new(line).alignment(Alignment::Center), area);
}

fn render_form_hint(frame: &mut Frame, form: &NewConnectionForm, area: Rect) {
    let hint = format!(
        "h/l: tabs | j/k or Tab/Shift+Tab: fields | 1/2: tabs | Enter: edit/select | Esc/q: cancel | focus: {}",
        form.focused_label()
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            hint,
            Style::default().fg(Color::Yellow),
        ))),
        area,
    );
}

fn render_connection_form_overlay(
    frame: &mut Frame,
    form: &NewConnectionForm,
    overlay: &FormOverlay,
) {
    match overlay {
        FormOverlay::DbKindDropdown => render_db_kind_dropdown(frame, form),
        FormOverlay::ColorDropdown => render_color_dropdown(frame, form),
        FormOverlay::SshAuthDropdown => render_ssh_auth_dropdown(frame, form),
        FormOverlay::TextInput {
            focus,
            value,
            cursor,
        } => render_text_input_overlay(frame, *focus, value, *cursor),
        FormOverlay::FilePicker { picker, .. } => render_file_picker(frame, picker),
    }
}

fn render_db_kind_dropdown(frame: &mut Frame, form: &NewConnectionForm) {
    let area = centered_rect(34, 28, frame.area());
    frame.render_widget(Clear, area);

    let lines = DB_KINDS
        .iter()
        .map(|kind| {
            let selected = *kind == form.db_kind;
            Line::from(vec![
                Span::styled(
                    if selected { "> " } else { "  " },
                    Style::default().fg(Color::Cyan),
                ),
                Span::styled(
                    kind.label(),
                    if selected {
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Cyan)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                    },
                ),
            ])
        })
        .collect::<Vec<_>>();

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Select database type "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_color_dropdown(frame: &mut Frame, form: &NewConnectionForm) {
    let area = centered_rect(34, 34, frame.area());
    frame.render_widget(Clear, area);

    let lines = CONNECTION_COLORS
        .iter()
        .map(|color| {
            let selected = *color == form.color;
            let color_value = connection_color(color.config_value());
            let preview_style = if color.is_background() {
                Style::default().fg(Color::White).bg(color_value)
            } else {
                Style::default().fg(color_value)
            };
            let preview_style = if selected {
                preview_style.add_modifier(Modifier::BOLD)
            } else {
                preview_style
            };
            let marker = if color.is_background() { "■" } else { "●" };
            Line::from(vec![
                Span::styled(
                    if selected { "> " } else { "  " },
                    Style::default().fg(Color::Cyan),
                ),
                Span::styled(format!("{marker} {} ", color.label()), preview_style),
            ])
        })
        .collect::<Vec<_>>();

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Select connection color "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_ssh_auth_dropdown(frame: &mut Frame, form: &NewConnectionForm) {
    let area = centered_rect(34, 22, frame.area());
    frame.render_widget(Clear, area);

    let lines = SSH_AUTH_KINDS
        .iter()
        .map(|kind| {
            let selected = *kind == form.ssh_auth_kind;
            Line::from(vec![
                Span::styled(
                    if selected { "> " } else { "  " },
                    Style::default().fg(Color::Cyan),
                ),
                Span::styled(
                    kind.label(),
                    if selected {
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Cyan)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                    },
                ),
            ])
        })
        .collect::<Vec<_>>();

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Select SSH auth "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_file_picker(frame: &mut Frame, picker: &FilePickerState) {
    let area = centered_rect(72, 70, frame.area());
    frame.render_widget(Clear, area);

    let mut lines = vec![
        Line::from(format!("Directory: {}", picker.current_dir.display())),
        Line::from(format!(
            "Hidden files: {}",
            if picker.show_hidden {
                "shown"
            } else {
                "hidden"
            }
        )),
        Line::from(vec![
            Span::styled(
                "Filter: ",
                Style::default()
                    .fg(if picker.is_filtering {
                        Color::Green
                    } else {
                        Color::White
                    })
                    .add_modifier(if picker.is_filtering {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::raw(if picker.filter.is_empty() {
                "<none>".to_string()
            } else {
                picker.filter.clone()
            }),
        ]),
        Line::from(""),
    ];

    if let Some(error) = &picker.error {
        lines.push(Line::from(Span::styled(
            error.clone(),
            Style::default().fg(Color::Red),
        )));
    } else if picker.entries.is_empty() {
        lines.push(Line::from("<empty directory>"));
    } else {
        let reserved_rows = 8usize;
        let visible_rows = area.height.saturating_sub(reserved_rows as u16).max(1) as usize;
        let scroll_start = file_picker_scroll_start(picker.selected, visible_rows);
        let scroll_end = (scroll_start + visible_rows).min(picker.entries.len());

        lines.extend(
            picker.entries[scroll_start..scroll_end]
                .iter()
                .enumerate()
                .map(|(offset, entry)| {
                    let index = scroll_start + offset;
                    let focused = index == picker.selected;
                    let marker = if focused { ">" } else { " " };
                    let suffix = if entry.is_dir { "/" } else { "" };
                    let style = if focused {
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Cyan)
                            .add_modifier(Modifier::BOLD)
                    } else if entry.is_dir {
                        Style::default().fg(Color::Cyan)
                    } else {
                        Style::default()
                    };
                    Line::from(vec![
                        Span::styled(format!("{marker} "), Style::default().fg(Color::Cyan)),
                        Span::styled(format!("{}{suffix}", entry.name), style),
                    ])
                }),
        );

        if picker.entries.len() > visible_rows {
            lines.push(Line::from(Span::styled(
                format!(
                    "Showing {}-{} of {}",
                    scroll_start + 1,
                    scroll_end,
                    picker.entries.len()
                ),
                Style::default().fg(Color::DarkGray),
            )));
        }
    }

    lines.push(Line::from(""));
    lines.push(Line::from(
        "j/k: move | ../Left/Backspace: parent | h: hidden | Ctrl+F: filter | l/Enter: open or select | Esc/q: cancel",
    ));

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Select file "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);

    if picker.is_filtering {
        let cursor_offset = "Filter: ".chars().count() + picker.filter.chars().count();
        frame.set_cursor_position(Position {
            x: area
                .x
                .saturating_add(1)
                .saturating_add(cursor_offset.min(area.width.saturating_sub(2) as usize) as u16),
            y: area.y.saturating_add(3),
        });
    }
}

fn file_picker_scroll_start(selected: usize, visible_rows: usize) -> usize {
    if visible_rows == 0 || selected < visible_rows {
        0
    } else {
        selected + 1 - visible_rows
    }
}

fn render_text_input_overlay(frame: &mut Frame, focus: FormFocus, value: &str, cursor: usize) {
    let area = centered_rect(56, 22, frame.area());
    frame.render_widget(Clear, area);

    let value = if matches!(
        focus,
        FormFocus::Password | FormFocus::SshPassword | FormFocus::SshPrivateKeyPassphrase
    ) {
        masked_value(value)
    } else {
        value.to_string()
    };

    let block = Block::bordered().title(format!(" Edit {} ", focus.label()));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [mode_area, input_area, help_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "INSERT",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ))),
        mode_area,
    );
    frame.render_widget(
        Paragraph::new(value.clone()).wrap(Wrap { trim: false }),
        input_area,
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "Left/Right: move cursor | Home/End: edges | Enter: save | Esc: cancel",
            Style::default().fg(Color::Yellow),
        ))),
        help_area,
    );

    let cursor_offset = cursor
        .min(value.chars().count())
        .min(input_area.width as usize) as u16;
    frame.set_cursor_position(Position {
        x: input_area.x.saturating_add(cursor_offset),
        y: input_area.y,
    });
}

fn field_line(label: impl Into<String>, value: impl Into<String>, focused: bool) -> Line<'static> {
    let focus_marker = if focused { ">" } else { " " };
    let style = if focused {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };

    Line::from(vec![
        Span::styled(format!("{focus_marker} {:<22}", label.into()), style),
        Span::raw(value.into()),
    ])
}

fn color_field_line(
    label: impl Into<String>,
    value: impl Into<String>,
    color: &str,
    is_background: bool,
    focused: bool,
) -> Line<'static> {
    let focus_marker = if focused { ">" } else { " " };
    let label_style = if focused {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };

    let color_marker = if is_background { "■" } else { "●" };
    let preview_style = if is_background {
        Style::default()
            .fg(Color::White)
            .bg(connection_color(color))
    } else {
        Style::default().fg(connection_color(color))
    }
    .add_modifier(Modifier::BOLD);

    Line::from(vec![
        Span::styled(format!("{focus_marker} {:<22}", label.into()), label_style),
        Span::styled(format!("{color_marker} {} ", value.into()), preview_style),
        Span::raw(" ▼"),
    ])
}

fn info_line(label: &'static str, value: Option<&str>) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("{label}: "),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(value.unwrap_or("-").to_string()),
    ])
}

fn secret_line(label: &'static str, value: Option<&str>) -> Line<'static> {
    let value = value
        .filter(|value| !value.is_empty())
        .map(masked_value)
        .unwrap_or_else(|| "-".to_string());

    Line::from(vec![
        Span::styled(
            format!("{label}: "),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(value),
    ])
}

fn button_span(label: &'static str, focused: bool) -> Span<'static> {
    let style = if focused {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    };
    Span::styled(format!("[ {label} ]"), style)
}
