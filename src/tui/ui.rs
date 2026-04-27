use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Cell, Clear, List, ListItem, Paragraph, Row, Table, Wrap},
};

use crate::{
    app::{App, Modal, View},
    bindings::{CONNECTIONS_BINDINGS, DATABASE_BINDINGS, MODAL_BINDINGS, NEW_CONNECTION_BINDINGS},
    connection_form::{
        CONNECTION_COLORS, DB_KINDS, FormFocus, FormOverlay, FormTab, NewConnectionForm,
        SSH_AUTH_KINDS, SshAuthKind,
    },
    connections::Connection,
    database_view::{
        CellEditForm, DatabaseFocus, DatabaseRow, DatabaseViewState, DatabaseVisibilityForm,
        LeftTab, PendingTableEdit, PendingTableEditsForm, TableColumnsForm, TablePropertiesTab,
        TableQueryFocus, TableQueryForm, WorkspaceTab,
    },
    db::DatabaseEntityKind,
    file_picker::FilePickerState,
    notifications::NotificationKind,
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

fn render_connections(frame: &mut Frame, app: &mut App, area: Rect) {
    let area = centered_rect(72, 68, area);
    let block = Block::bordered()
        .title(" Connections ")
        .title_bottom(format!(" Project: {} ", app.project_path.display()));

    if app.connections.is_empty() {
        let empty = Paragraph::new(
            "No connections yet.\n\nPress n to create a connection later. For now this action shows a placeholder notification.",
        )
        .block(block)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
        frame.render_widget(empty, area);
        return;
    }

    let items = app
        .connections
        .iter()
        .map(connection_item)
        .collect::<Vec<_>>();

    let list = List::new(items)
        .block(block)
        .highlight_symbol(">> ")
        .highlight_style(
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .repeat_highlight_symbol(true);

    frame.render_stateful_widget(list, area, &mut app.connection_list_state);
}

fn connection_item(connection: &Connection) -> ListItem<'static> {
    let mut details = Vec::new();
    if let Some(driver) = &connection.driver {
        details.push(format!("driver: {driver}"));
    }
    if let Some(database) = &connection.database {
        details.push(format!("database: {database}"));
    }

    let suffix = if details.is_empty() {
        String::new()
    } else {
        format!(" ({})", details.join(", "))
    };

    let color = connection_color(&connection.color);
    let color_marker = if connection_color_is_background(&connection.color) {
        "■"
    } else {
        "●"
    };

    ListItem::new(Line::from(vec![
        Span::styled(
            connection.name.clone(),
            connection_name_style(&connection.color).add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(color_marker, Style::default().fg(color)),
        Span::raw(suffix),
    ]))
}

fn render_database_left(frame: &mut Frame, state: &DatabaseViewState, area: Rect) {
    let title = if state.focus == DatabaseFocus::Left {
        " Navigation * "
    } else {
        " Navigation "
    };
    let block = Block::bordered()
        .title(title)
        .border_style(focus_border_style(state.focus == DatabaseFocus::Left));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [tabs_area, filter_area, list_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(inner);
    render_database_tabs(frame, state.left_tab, tabs_area);
    render_navigation_filter(frame, state, filter_area);

    match state.left_tab {
        LeftTab::Db => render_database_tree(frame, state, list_area),
        LeftTab::Queries => {
            render_empty_left_tab(frame, "Queries are not implemented yet.", list_area)
        }
        LeftTab::Export => {
            render_empty_left_tab(frame, "Export is not implemented yet.", list_area)
        }
    }
}

fn render_navigation_filter(frame: &mut Frame, state: &DatabaseViewState, area: Rect) {
    if state.left_tab != LeftTab::Db {
        frame.render_widget(Paragraph::new(""), area);
        return;
    }

    let label_style = if state.is_filtering_navigation {
        Style::default()
            .fg(Color::Green)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::DarkGray)
    };
    let value = if state.navigation_filter.is_empty() {
        "<Ctrl+F filter>".to_string()
    } else {
        state.navigation_filter.clone()
    };

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Filter: ", label_style),
            Span::raw(value),
        ])),
        area,
    );

    if state.is_filtering_navigation {
        let cursor_offset = "Filter: ".chars().count() + state.navigation_filter.chars().count();
        frame.set_cursor_position(Position {
            x: area
                .x
                .saturating_add(cursor_offset.min(area.width.saturating_sub(1) as usize) as u16),
            y: area.y,
        });
    }
}

fn render_database_right(frame: &mut Frame, state: &mut DatabaseViewState, area: Rect) {
    let right_focused = matches!(
        state.focus,
        DatabaseFocus::WorkspaceTabs | DatabaseFocus::WorkspaceBody
    );
    let title_text = state
        .selected_entity
        .as_ref()
        .map(|entity| format!(" {}.{} ", entity.database, entity.name))
        .unwrap_or_else(|| " Table workspace ".to_string());
    let title = if right_focused {
        format!("{}* ", title_text.trim_end())
    } else {
        title_text
    };
    let block = Block::bordered()
        .title(title.as_str())
        .border_style(focus_border_style(right_focused));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [tabs_area, body_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(inner);
    render_workspace_tabs(
        frame,
        state.workspace_tab,
        state.focus == DatabaseFocus::WorkspaceTabs,
        tabs_area,
    );
    render_workspace_body(frame, state, body_area);
}

fn render_database_tabs(frame: &mut Frame, active_tab: LeftTab, area: Rect) {
    let line = Line::from(vec![
        Span::styled(" db [1] ", tab_style(active_tab == LeftTab::Db)),
        Span::raw(" "),
        Span::styled(" queries [2] ", tab_style(active_tab == LeftTab::Queries)),
        Span::raw(" "),
        Span::styled(" export [3] ", tab_style(active_tab == LeftTab::Export)),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_workspace_tabs(frame: &mut Frame, active_tab: WorkspaceTab, focused: bool, area: Rect) {
    let active_style = if focused {
        Style::default()
            .fg(Color::White)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        tab_style(true)
    };
    let line = Line::from(vec![
        Span::styled(
            " Data [1] ",
            if active_tab == WorkspaceTab::Data {
                active_style
            } else {
                tab_style(false)
            },
        ),
        Span::raw(" "),
        Span::styled(
            " Table properties [2] ",
            if active_tab == WorkspaceTab::TableProperties {
                active_style
            } else {
                tab_style(false)
            },
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_workspace_body(frame: &mut Frame, state: &mut DatabaseViewState, area: Rect) {
    let entity_title = state
        .selected_entity
        .as_ref()
        .map(|entity| format!("{}.{}", entity.database, entity.name))
        .unwrap_or_else(|| "No table selected".to_string());
    let title = workspace_body_title(state);
    match state.workspace_tab {
        WorkspaceTab::Data => {
            render_table_data(frame, state, &entity_title, area);
        }
        WorkspaceTab::TableProperties => {
            let block = Block::bordered()
                .title(title.as_str())
                .border_style(focus_border_style(
                    state.focus == DatabaseFocus::WorkspaceBody,
                ));
            let inner = block.inner(area);
            frame.render_widget(block, area);
            render_table_properties(frame, state, inner);
        }
    }
}

fn workspace_body_title(state: &DatabaseViewState) -> String {
    let title = match state.workspace_tab {
        WorkspaceTab::Data => "Data preview",
        WorkspaceTab::TableProperties => match state.table_properties_tab {
            TablePropertiesTab::Structure => "Table properties: Structure",
            TablePropertiesTab::Indexes => "Table properties: Indexes",
            TablePropertiesTab::Info => "Table properties: Table info",
        },
    };

    if state.focus == DatabaseFocus::WorkspaceBody {
        format!(" {title} * ")
    } else {
        format!(" {title} ")
    }
}

fn render_table_data(
    frame: &mut Frame,
    state: &mut DatabaseViewState,
    entity_title: &str,
    area: Rect,
) {
    let show_query_line = !state.table_filter.is_empty();
    let (table_area, query_area, footer_area) = if show_query_line {
        let [table_area, query_area, footer_area] = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        (table_area, query_area, footer_area)
    } else {
        let [table_area, footer_area] =
            Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);
        (table_area, Rect::default(), footer_area)
    };
    if state.is_loading_table_data {
        let spinner = ["|", "/", "-", "\\"][state.table_loading_frame % 4];
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    entity_title.to_string(),
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    format!("{spinner} Loading table data..."),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from("The query is still running. You can keep using the UI."),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            table_area,
        );
        frame.render_widget(
            Paragraph::new("loading...").alignment(Alignment::Right),
            footer_area,
        );
        return;
    }

    let Some(data) = state.selected_table_data.clone() else {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    entity_title.to_string(),
                    Style::default().add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from("No data loaded."),
            ])
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            table_area,
        );
        frame.render_widget(Paragraph::new("offset: 0 | limit: 100"), footer_area);
        return;
    };

    if data.columns.is_empty() {
        frame.render_widget(
            Paragraph::new("No columns to display.")
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            table_area,
        );
    } else {
        let ordered_columns = ordered_visible_column_indices(state, &data.columns);
        if ordered_columns.is_empty() {
            frame.render_widget(
                Paragraph::new("No columns selected. Press v to choose visible columns.")
                    .alignment(Alignment::Center)
                    .wrap(Wrap { trim: true }),
                table_area,
            );
            frame.render_widget(
                Paragraph::new(format!("offset: {} | limit: {}", data.offset, data.limit))
                    .alignment(Alignment::Right),
                footer_area,
            );
            return;
        }
        if !ordered_columns
            .iter()
            .any(|column_index| *column_index == state.selected_data_column)
        {
            state.selected_data_column = ordered_columns[0];
            state.data_column_offset = 0;
        }
        let visible_row_count = table_area.height.saturating_sub(1).max(1) as usize;
        state.data_visible_row_count = visible_row_count;
        sync_data_row_offset(state, visible_row_count, data.rows.len());
        let row_start = state.data_row_offset;
        let row_end = (row_start + visible_row_count).min(data.rows.len());
        let visible_rows = &data.rows[row_start..row_end];
        let available_column_width = table_area.width.saturating_sub(6).max(1);
        sync_data_column_offset(
            state,
            &data,
            &ordered_columns,
            visible_rows,
            available_column_width,
        );
        let mut visible_columns = visible_data_columns(
            &data,
            &ordered_columns,
            state.data_column_offset,
            visible_rows,
            available_column_width,
        );
        while visible_columns.len() > 1
            && visible_columns
                .iter()
                .map(|(_, width)| *width)
                .sum::<u16>()
                .saturating_add(visible_columns.len() as u16)
                > available_column_width
        {
            visible_columns.pop();
        }

        let mut widths = vec![Constraint::Length(6)];
        for (_, width) in &visible_columns {
            widths.push(Constraint::Length(1));
            widths.push(Constraint::Length(*width));
        }

        let grid_style = Style::default().fg(Color::DarkGray);
        let mut header_cells = vec![
            Cell::from("#").style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        ];
        for (column_index, _) in &visible_columns {
            header_cells.push(Cell::from("│").style(grid_style));
            header_cells.push(
                Cell::from(data.columns[*column_index].clone()).style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
            );
        }
        let header = Row::new(header_cells);
        let rows = visible_rows
            .iter()
            .enumerate()
            .map(|(visible_row_index, row)| {
                let row_index = row_start + visible_row_index;
                let mut cells = vec![Cell::from((data.offset + row_index + 1).to_string())];

                for (column_index, _) in &visible_columns {
                    let value = row.get(*column_index).map(String::as_str).unwrap_or("");
                    let edit = state.pending_edits.iter().find(|edit| {
                        edit.row_index == data.offset + row_index
                            && edit.column_index == *column_index
                            && state.selected_entity.as_ref().is_some_and(|entity| {
                                edit.database == entity.database && edit.entity == entity.name
                            })
                    });
                    let display_value = edit
                        .map(pending_edit_display_value)
                        .unwrap_or_else(|| table_display_value(value));
                    let edited = edit.is_some();
                    let selected = state.focus == DatabaseFocus::WorkspaceBody
                        && state.workspace_tab == WorkspaceTab::Data
                        && state.selected_data_row == row_index
                        && state.selected_data_column == *column_index;
                    let style = if selected {
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Cyan)
                            .add_modifier(Modifier::BOLD)
                    } else if edited {
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Green)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                    };
                    cells.push(Cell::from("│").style(grid_style));
                    cells.push(Cell::from(display_value).style(style));
                }

                Row::new(cells)
            });

        let table = Table::new(rows, widths).header(header).column_spacing(0);
        frame.render_widget(table, table_area);
    }

    let footer = if let Some(count) = state.table_count {
        let pages = count.div_ceil(data.limit.max(1));
        let current_page = if count == 0 {
            0
        } else {
            data.offset / data.limit.max(1) + 1
        };
        format!(
            "offset: {} | limit: {} | count: {} | page: {}/{}",
            data.offset, data.limit, count, current_page, pages
        )
    } else {
        format!("offset: {} | limit: {}", data.offset, data.limit)
    };
    if show_query_line {
        render_table_query_status(frame, state, query_area);
    }
    let [left_footer_area, right_footer_area] =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)])
            .areas(footer_area);
    let mut left_footer_spans = Vec::new();
    if state.table_columns_changed {
        let hidden_count = state.hidden_columns.len();
        let label = if hidden_count > 0 {
            format!("columns changed, hidden: {hidden_count}")
        } else {
            "columns changed".to_string()
        };
        left_footer_spans.push(Span::styled(
            label,
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ));
    }
    if !state.pending_edits.is_empty() {
        if !left_footer_spans.is_empty() {
            left_footer_spans.push(Span::raw("  "));
        }
        left_footer_spans.push(Span::styled(
            format!("changes: {}", state.pending_edits.len()),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ));
    }
    if !state.table_filter.is_empty() || !state.table_sort.is_empty() {
        if !left_footer_spans.is_empty() {
            left_footer_spans.push(Span::raw("  "));
        }
        left_footer_spans.push(Span::styled(
            "filter/sort active",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(left_footer_spans)),
        left_footer_area,
    );

    frame.render_widget(
        Paragraph::new(footer).alignment(Alignment::Right),
        right_footer_area,
    );
}

fn render_table_query_status(frame: &mut Frame, state: &DatabaseViewState, area: Rect) {
    let mut spans = vec![
        Span::styled(
            "filter: ",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            state.table_filter.replace('\n', " "),
            Style::default().fg(Color::Green),
        ),
    ];

    if !state.table_sort.is_empty() {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            "sort: ",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            state.table_sort.clone(),
            Style::default().fg(Color::Yellow),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_table_properties(frame: &mut Frame, state: &DatabaseViewState, area: Rect) {
    let [tabs_area, content_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);
    render_table_properties_tabs(frame, state.table_properties_tab, tabs_area);

    let Some(properties) = &state.selected_table_properties else {
        frame.render_widget(
            Paragraph::new("No table properties loaded.")
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            content_area,
        );
        return;
    };

    match state.table_properties_tab {
        TablePropertiesTab::Structure => {
            render_table_structure(frame, &properties.columns, content_area)
        }
        TablePropertiesTab::Indexes => {
            render_table_indexes(frame, &properties.indexes, content_area)
        }
        TablePropertiesTab::Info => render_table_info(frame, &properties.info, content_area),
    }
}

fn render_table_properties_tabs(frame: &mut Frame, active_tab: TablePropertiesTab, area: Rect) {
    let line = Line::from(vec![
        Span::styled(
            " Structure [1] ",
            tab_style(active_tab == TablePropertiesTab::Structure),
        ),
        Span::raw(" "),
        Span::styled(
            " Indexes [2] ",
            tab_style(active_tab == TablePropertiesTab::Indexes),
        ),
        Span::raw(" "),
        Span::styled(
            " Info [3] ",
            tab_style(active_tab == TablePropertiesTab::Info),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_table_structure(frame: &mut Frame, columns: &[crate::db::TableColumn], area: Rect) {
    let mut lines = vec![Line::from(Span::styled(
        format!(
            "{:<24} {:<24} {:<8} {:<8} {}",
            "Column", "Type", "Null", "PK", "Default"
        ),
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    ))];

    if columns.is_empty() {
        lines.push(Line::from("No columns found."));
    } else {
        lines.extend(columns.iter().map(|column| {
            Line::from(format!(
                "{:<24} {:<24} {:<8} {:<8} {}",
                truncate(&column.name, 24),
                truncate(&column.data_type, 24),
                if column.nullable { "yes" } else { "no" },
                if column.primary_key { "yes" } else { "no" },
                column.default_value.as_deref().unwrap_or("-")
            ))
        }));
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn render_table_indexes(frame: &mut Frame, indexes: &[crate::db::TableIndex], area: Rect) {
    let mut lines = Vec::new();
    if indexes.is_empty() {
        lines.push(Line::from("No indexes found."));
    } else {
        for index in indexes {
            lines.push(Line::from(vec![
                Span::styled(
                    index.name.clone(),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(if index.unique { " unique" } else { "" }),
            ]));
            if !index.columns.is_empty() {
                lines.push(Line::from(format!(
                    "  columns: {}",
                    index.columns.join(", ")
                )));
            }
            if let Some(definition) = &index.definition {
                lines.push(Line::from(format!("  {definition}")));
            }
            lines.push(Line::from(""));
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn render_table_info(frame: &mut Frame, info: &[crate::db::TableInfoItem], area: Rect) {
    let lines = if info.is_empty() {
        vec![Line::from("No table info found.")]
    } else {
        info.iter()
            .map(|item| {
                Line::from(vec![
                    Span::styled(
                        format!("{:<18}", item.label),
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(item.value.clone()),
                ])
            })
            .collect::<Vec<_>>()
    };

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn render_database_tree(frame: &mut Frame, state: &DatabaseViewState, area: Rect) {
    let rows = state.rows();
    let lines = if rows.is_empty() {
        vec![Line::from(
            "No databases selected. Press v to choose databases.",
        )]
    } else {
        rows.iter()
            .enumerate()
            .map(|(row_index, row)| {
                let focused = row_index == state.selected_row;
                database_tree_line(state, *row, focused)
            })
            .collect::<Vec<_>>()
    };
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn database_tree_line(state: &DatabaseViewState, row: DatabaseRow, focused: bool) -> Line<'static> {
    let style = if focused && state.focus == DatabaseFocus::Left {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
    };
    match row {
        DatabaseRow::Database(index) => {
            let database = &state.databases[index];
            let icon = if database.expanded || !state.navigation_filter.is_empty() {
                "▾"
            } else {
                "▸"
            };
            let database_style = if focused && state.focus == DatabaseFocus::Left {
                style
            } else if state
                .selected_entity
                .as_ref()
                .is_some_and(|entity| entity.database == database.name)
            {
                connection_name_style(&state.connection.color).add_modifier(Modifier::BOLD)
            } else {
                style
            };
            Line::from(Span::styled(
                format!("{icon} {}", database.name),
                database_style,
            ))
        }
        DatabaseRow::TablesGroup(database_index) => {
            let database = &state.databases[database_index];
            let icon = if database.tables_expanded || !state.navigation_filter.is_empty() {
                "▾"
            } else {
                "▸"
            };
            let count = database
                .entities
                .as_ref()
                .map(|entities| {
                    entities
                        .iter()
                        .filter(|entity| entity.kind == DatabaseEntityKind::Table)
                        .count()
                })
                .unwrap_or(0);
            Line::from(vec![
                Span::raw("  ├─ "),
                Span::styled(format!("{icon} tables ({count})"), style.fg(Color::Yellow)),
            ])
        }
        DatabaseRow::ViewsGroup(database_index) => {
            let database = &state.databases[database_index];
            let icon = if database.views_expanded || !state.navigation_filter.is_empty() {
                "▾"
            } else {
                "▸"
            };
            let count = database
                .entities
                .as_ref()
                .map(|entities| {
                    entities
                        .iter()
                        .filter(|entity| entity.kind == DatabaseEntityKind::View)
                        .count()
                })
                .unwrap_or(0);
            Line::from(vec![
                Span::raw("  └─ "),
                Span::styled(format!("{icon} views ({count})"), style.fg(Color::Yellow)),
            ])
        }
        DatabaseRow::Table(database_index, entity_index)
        | DatabaseRow::View(database_index, entity_index) => {
            let entity = state.databases[database_index]
                .entities
                .as_ref()
                .and_then(|entities| entities.get(entity_index));
            let name = entity
                .map(|entity| entity.name.clone())
                .unwrap_or_else(|| "<missing>".to_string());
            let is_active_entity = entity.is_some_and(|entity| {
                state.selected_entity.as_ref().is_some_and(|selected| {
                    selected.database == state.databases[database_index].name
                        && selected.name == entity.name
                        && selected.kind == entity.kind
                })
            });
            let entity_style = if focused && state.focus == DatabaseFocus::Left {
                style
            } else if is_active_entity {
                connection_name_style(&state.connection.color).add_modifier(Modifier::BOLD)
            } else {
                let color = entity
                    .map(|entity| match entity.kind {
                        DatabaseEntityKind::Table => Color::White,
                        DatabaseEntityKind::View => Color::Magenta,
                    })
                    .unwrap_or(Color::DarkGray);
                style.fg(color)
            };
            Line::from(vec![
                Span::raw("     ├─ "),
                Span::styled(name, entity_style),
            ])
        }
    }
}

fn render_empty_left_tab(frame: &mut Frame, text: &'static str, area: Rect) {
    let paragraph = Paragraph::new(text)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn focus_border_style(focused: bool) -> Style {
    if focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    }
}

fn render_database(frame: &mut Frame, area: Rect, state: &mut DatabaseViewState) {
    let [title_area, content_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(0)]).areas(area);
    let driver = state
        .connection
        .driver
        .as_deref()
        .unwrap_or("unknown")
        .to_string();
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                "Connection ",
                Style::default()
                    .fg(Color::DarkGray)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                state.connection.name.clone(),
                active_connection_name_style(&state.connection.color).add_modifier(Modifier::BOLD),
            ),
            Span::styled("  •  ", Style::default().fg(Color::DarkGray)),
            Span::styled(driver, Style::default().fg(Color::Yellow)),
        ]))
        .block(Block::bordered().title(" Active connection "))
        .alignment(Alignment::Center),
        title_area,
    );

    let [left_area, right_area] =
        Layout::horizontal([Constraint::Percentage(25), Constraint::Percentage(75)])
            .areas(content_area);
    render_database_left(frame, state, left_area);
    render_database_right(frame, state, right_area);
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let bindings = match app.view {
        View::Connections => {
            "j/k: select | c/Enter: connect | R: refresh | n: new | e: edit | i: info | I: notifications | t: test | d: delete | ?: help | q/Q: quit"
        }
        View::Database(_) => {
            "R: refresh | i/e: inspect/edit cell | u/U: undo cell/row | Ctrl+A: pending edits | v/V: columns/reset | n/p: data pages | Ctrl+d/u: half page | M: limit | c: count | Ctrl+O: table list | q: connections"
        }
    };

    let footer = Paragraph::new(Line::from(Span::styled(
        format!("{bindings} | press ? for help"),
        Style::default().fg(Color::Yellow),
    )));
    frame.render_widget(footer, area);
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
        Paragraph::new("Enter: queue edit | Ctrl+U: set NULL | Left/Right: cursor | Esc/q: cancel"),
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

fn render_pending_table_edits_modal(frame: &mut Frame, form: &PendingTableEditsForm) {
    let area = centered_rect(82, 70, frame.area());
    frame.render_widget(Clear, area);
    let block = Block::bordered().title(" Pending table edits ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [list_area, sql_area, help_area] = Layout::vertical([
        Constraint::Percentage(45),
        Constraint::Min(4),
        Constraint::Length(1),
    ])
    .areas(inner);

    if form.edits.is_empty() {
        frame.render_widget(
            Paragraph::new("No pending edits.").alignment(Alignment::Center),
            list_area,
        );
    } else {
        let visible_rows = list_area.height.max(1) as usize;
        let start = modal_scroll_start(form.selected, visible_rows);
        let end = (start + visible_rows).min(form.edits.len());
        let lines = form.edits[start..end]
            .iter()
            .enumerate()
            .map(|(offset, edit)| {
                let index = start + offset;
                pending_edit_line(index, edit, index == form.selected)
            })
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(lines), list_area);
    }

    let sql = form
        .edits
        .get(form.selected)
        .map(|edit| edit.sql.clone())
        .unwrap_or_else(|| "-".to_string());
    frame.render_widget(
        Paragraph::new(sql)
            .block(Block::bordered().title(" SQL "))
            .wrap(Wrap { trim: false }),
        sql_area,
    );
    frame.render_widget(
        Paragraph::new("j/k: select | d: remove | Ctrl+S: execute all | Esc/q: cancel"),
        help_area,
    );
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

fn display_pending_value(value: &str) -> String {
    if value.is_empty() {
        "[EMPTY]".to_string()
    } else {
        truncate(value, 42)
    }
}

fn pending_edit_display_value(edit: &PendingTableEdit) -> String {
    edit.new_value
        .as_deref()
        .map(table_display_value)
        .unwrap_or_else(|| "[NULL]".to_string())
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
        "j/k: move | J/K: reorder | Space: toggle | Enter: save | Esc/q: cancel",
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
            "Tab: field/accept | Ctrl+N/P: completion | Ctrl+S: apply | Enter: newline/accept | Esc/q: cancel",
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
        Line::from("Left/Right: move | Enter: apply | Esc/q: cancel"),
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

    let mut lines = if form.databases.is_empty() {
        vec![Line::from("No databases found.")]
    } else {
        form.databases
            .iter()
            .enumerate()
            .map(|(index, database)| {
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

    lines.push(Line::from(""));
    lines.push(Line::from(
        "j/k: move | Space: toggle | Enter: save | Esc/q: cancel",
    ));

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Visible databases "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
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

fn render_notifications_history_modal(
    frame: &mut Frame,
    app: &App,
    selected: usize,
    details: Option<usize>,
) {
    if let Some(index) = details {
        render_notification_details_modal(frame, app, index);
        return;
    }

    let area = centered_rect(64, 60, frame.area());
    frame.render_widget(Clear, area);

    let history = app.notifications.history();
    let mut lines = Vec::new();
    if history.is_empty() {
        lines.push(Line::from("No notifications in this session."));
    } else {
        lines.extend(
            history
                .iter()
                .enumerate()
                .rev()
                .map(|(index, notification)| {
                    let focused = index == selected.min(history.len() - 1);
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
                        Span::styled(
                            notification_kind_label(notification.kind),
                            Style::default().fg(notification_kind_color(notification.kind)),
                        ),
                        Span::styled(short_notification_text(&notification.message), style),
                    ])
                }),
        );
    }

    lines.push(Line::from(""));
    lines.push(Line::from("j/k: move | Enter: details | Esc/q: close"));

    let paragraph = Paragraph::new(lines)
        .block(Block::bordered().title(" Notifications "))
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_notification_details_modal(frame: &mut Frame, app: &App, index: usize) {
    let area = centered_rect(64, 34, frame.area());
    frame.render_widget(Clear, area);

    let notification = app.notifications.history().get(index).cloned();
    let title = notification
        .as_ref()
        .map(|notification| match notification.kind {
            NotificationKind::Info => " Notification details: info ",
            NotificationKind::Error => " Notification details: error ",
            NotificationKind::Warning => " Notification details: warning ",
            NotificationKind::Success => " Notification details: success ",
        })
        .unwrap_or(" Notification details ");
    let message = notification
        .map(|notification| notification.message)
        .unwrap_or_else(|| "Notification was not found.".to_string());
    let paragraph = Paragraph::new(vec![
        Line::from(message),
        Line::from(""),
        Line::from("Esc/q/Enter: back"),
    ])
    .block(Block::bordered().title(title))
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

fn tab_style(active: bool) -> Style {
    if active {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    }
}

fn value_or_placeholder(value: &str, placeholder: &str) -> String {
    if value.is_empty() {
        format!("<{placeholder}>")
    } else {
        value.to_string()
    }
}

fn masked_value(value: &str) -> String {
    if value.is_empty() {
        "<password>".to_string()
    } else {
        "*".repeat(value.chars().count())
    }
}

fn short_notification_text(message: &str) -> String {
    const MAX_LEN: usize = 56;
    if message.chars().count() <= MAX_LEN {
        return message.to_string();
    }

    let mut value = message
        .chars()
        .take(MAX_LEN.saturating_sub(3))
        .collect::<String>();
    value.push_str("...");
    value
}

fn truncate(value: &str, max_len: usize) -> String {
    if value.chars().count() <= max_len {
        value.to_string()
    } else {
        value
            .chars()
            .take(max_len.saturating_sub(1))
            .chain(std::iter::once('…'))
            .collect()
    }
}

fn visible_data_columns(
    data: &crate::db::TableData,
    ordered_columns: &[usize],
    start_position: usize,
    visible_rows: &[Vec<String>],
    available_width: u16,
) -> Vec<(usize, u16)> {
    let mut columns = Vec::new();
    let mut used_width = 0u16;

    for column_index in ordered_columns.iter().skip(start_position).copied() {
        let width = data_column_width(data, visible_rows, column_index);
        if !columns.is_empty() && used_width.saturating_add(width) > available_width {
            break;
        }

        columns.push((column_index, width.min(available_width.max(1))));
        used_width = used_width.saturating_add(width);
        if used_width >= available_width {
            break;
        }
    }

    if columns.is_empty() {
        if let Some(column_index) = ordered_columns.get(start_position).copied() {
            columns.push((column_index, available_width.clamp(1, 60)));
        }
    }

    columns
}

fn ordered_visible_column_indices(state: &DatabaseViewState, columns: &[String]) -> Vec<usize> {
    let ordered = if state.column_order.is_empty() {
        columns.to_vec()
    } else {
        let mut ordered = state
            .column_order
            .iter()
            .filter(|column| columns.iter().any(|known| known == *column))
            .cloned()
            .collect::<Vec<_>>();
        for column in columns {
            if !ordered.iter().any(|known| known == column) {
                ordered.push(column.clone());
            }
        }
        ordered
    };

    ordered
        .into_iter()
        .filter(|column| !state.hidden_columns.iter().any(|hidden| hidden == column))
        .filter_map(|column| columns.iter().position(|known| known == &column))
        .collect()
}

fn table_display_value(value: &str) -> String {
    if value.is_empty() {
        "[EMPTY]".to_string()
    } else {
        value.to_string()
    }
}

fn data_column_width(
    data: &crate::db::TableData,
    visible_rows: &[Vec<String>],
    column_index: usize,
) -> u16 {
    let header_width = data
        .columns
        .get(column_index)
        .map(|column| column.chars().count())
        .unwrap_or(0);
    let value_width = visible_rows
        .iter()
        .filter_map(|row| row.get(column_index))
        .map(|value| value.chars().count())
        .max()
        .unwrap_or(0);

    (header_width.max(value_width).saturating_add(2)).clamp(4, 60) as u16
}

fn sync_data_row_offset(state: &mut DatabaseViewState, visible_row_count: usize, row_count: usize) {
    if row_count == 0 {
        state.data_row_offset = 0;
        return;
    }

    state.selected_data_row = state.selected_data_row.min(row_count - 1);
    if state.selected_data_row < state.data_row_offset {
        state.data_row_offset = state.selected_data_row;
    } else if state.selected_data_row >= state.data_row_offset + visible_row_count {
        state.data_row_offset = state.selected_data_row + 1 - visible_row_count;
    }

    state.data_row_offset = state.data_row_offset.min(row_count.saturating_sub(1));
}

fn sync_data_column_offset(
    state: &mut DatabaseViewState,
    data: &crate::db::TableData,
    ordered_columns: &[usize],
    visible_rows: &[Vec<String>],
    available_width: u16,
) {
    if ordered_columns.is_empty() {
        state.data_column_offset = 0;
        return;
    }

    state.selected_data_column = state.selected_data_column.min(data.columns.len() - 1);
    let selected_position = ordered_columns
        .iter()
        .position(|column_index| *column_index == state.selected_data_column)
        .unwrap_or(0);
    if selected_position < state.data_column_offset {
        state.data_column_offset = selected_position;
    }

    while state.data_column_offset < selected_position {
        let visible_columns = visible_data_columns(
            data,
            ordered_columns,
            state.data_column_offset,
            visible_rows,
            available_width,
        );
        if visible_columns
            .iter()
            .any(|(column_index, _)| *column_index == state.selected_data_column)
        {
            break;
        }
        state.data_column_offset += 1;
    }

    state.data_column_offset = state.data_column_offset.min(ordered_columns.len() - 1);
}

fn notification_kind_label(kind: NotificationKind) -> &'static str {
    match kind {
        NotificationKind::Info => "Info: ",
        NotificationKind::Error => "Error: ",
        NotificationKind::Warning => "Warning: ",
        NotificationKind::Success => "Success: ",
    }
}

fn notification_kind_color(kind: NotificationKind) -> Color {
    match kind {
        NotificationKind::Info => Color::Cyan,
        NotificationKind::Error => Color::Red,
        NotificationKind::Warning => Color::Yellow,
        NotificationKind::Success => Color::Green,
    }
}

fn connection_color(color: &str) -> Color {
    match color.strip_prefix("bg_").unwrap_or(color) {
        "blue" => Color::Blue,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "magenta" => Color::Magenta,
        "red" => Color::Red,
        "white" => Color::White,
        "cyan" => Color::Cyan,
        _ => Color::Cyan,
    }
}

fn connection_color_is_background(color: &str) -> bool {
    color.starts_with("bg_")
}

fn connection_name_style(color: &str) -> Style {
    if connection_color_is_background(color) {
        Style::default()
            .fg(Color::White)
            .bg(connection_color(color))
    } else {
        Style::default().fg(connection_color(color))
    }
}

fn active_connection_name_style(color: &str) -> Style {
    connection_name_style(color)
}

fn render_help(frame: &mut Frame, app: &App) {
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

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1]);

    horizontal[1]
}

fn cell_details_area(area: Rect, field_name: &str, data_type: &str, value: &str) -> Rect {
    let max_width = ((area.width as f32) * 0.9) as u16;
    let max_height = ((area.height as f32) * 0.82) as u16;
    let content_width = value
        .lines()
        .map(|line| line.chars().count())
        .chain([
            field_name.chars().count() + 8,
            data_type.chars().count() + 8,
        ])
        .max()
        .unwrap_or(56) as u16;
    let content_height = value.lines().count().saturating_add(8) as u16;
    let width = content_width
        .saturating_add(6)
        .max(56)
        .min(max_width)
        .min(area.width);
    let height = content_height.max(14).min(max_height).min(area.height);

    fixed_centered_rect(width, height, area)
}

fn fixed_centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}

fn json_highlighted_lines(value: &str) -> Vec<Line<'static>> {
    value
        .lines()
        .map(|line| Line::from(json_highlighted_spans(line)))
        .collect()
}

fn json_highlighted_spans(line: &str) -> Vec<Span<'static>> {
    let chars = line.chars().collect::<Vec<_>>();
    let mut spans = Vec::new();
    let mut index = 0;

    while index < chars.len() {
        let char = chars[index];
        if char == '"' {
            let start = index;
            index += 1;
            let mut escaped = false;
            while index < chars.len() {
                let current = chars[index];
                index += 1;
                if escaped {
                    escaped = false;
                } else if current == '\\' {
                    escaped = true;
                } else if current == '"' {
                    break;
                }
            }
            let token = chars[start..index].iter().collect::<String>();
            let next_non_space = chars[index..]
                .iter()
                .find(|candidate| !candidate.is_whitespace())
                .copied();
            let color = if next_non_space == Some(':') {
                Color::Cyan
            } else {
                Color::Green
            };
            spans.push(Span::styled(token, Style::default().fg(color)));
        } else if char.is_ascii_digit() || char == '-' {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_digit()
                    || matches!(chars[index], '.' | 'e' | 'E' | '+' | '-'))
            {
                index += 1;
            }
            spans.push(Span::styled(
                chars[start..index].iter().collect::<String>(),
                Style::default().fg(Color::Yellow),
            ));
        } else if starts_with_chars(&chars, index, "true") {
            spans.push(Span::styled("true", Style::default().fg(Color::Magenta)));
            index += 4;
        } else if starts_with_chars(&chars, index, "false") {
            spans.push(Span::styled("false", Style::default().fg(Color::Magenta)));
            index += 5;
        } else if starts_with_chars(&chars, index, "null") {
            spans.push(Span::styled("null", Style::default().fg(Color::DarkGray)));
            index += 4;
        } else if matches!(char, '{' | '}' | '[' | ']' | ':' | ',') {
            spans.push(Span::styled(
                char.to_string(),
                Style::default().fg(Color::DarkGray),
            ));
            index += 1;
        } else {
            spans.push(Span::raw(char.to_string()));
            index += 1;
        }
    }

    spans
}

fn starts_with_chars(chars: &[char], index: usize, needle: &str) -> bool {
    chars
        .get(index..index.saturating_add(needle.chars().count()))
        .is_some_and(|slice| slice.iter().copied().eq(needle.chars()))
}

fn table_query_suggestions_for_render(form: &TableQueryForm) -> Vec<String> {
    let (value, cursor) = match form.focus {
        TableQueryFocus::Filter => (&form.filter, form.filter_cursor),
        TableQueryFocus::Sort => (&form.sort, form.sort_cursor),
    };
    let prefix = current_query_token(value, cursor).to_lowercase();
    form.columns
        .iter()
        .filter(|column| prefix.is_empty() || column.to_lowercase().starts_with(&prefix))
        .take(6)
        .cloned()
        .collect()
}

fn current_query_token(value: &str, cursor: usize) -> String {
    let cursor = cursor.min(value.len());
    value[query_token_start(value, cursor)..cursor].to_string()
}

fn query_token_start(value: &str, cursor: usize) -> usize {
    let mut start = cursor.min(value.len());
    while start > 0 {
        let Some((previous_index, previous)) = value[..start].char_indices().next_back() else {
            break;
        };
        if previous.is_alphanumeric() || previous == '_' {
            start = previous_index;
        } else {
            break;
        }
    }
    start
}

fn text_cursor_position(value: &str, cursor: usize) -> (u16, u16) {
    let cursor = cursor.min(value.len());
    let before_cursor = &value[..cursor];
    let y = before_cursor.chars().filter(|char| *char == '\n').count() as u16;
    let x = before_cursor
        .rsplit('\n')
        .next()
        .map(|line| line.chars().count())
        .unwrap_or(0) as u16;
    (x, y)
}
