use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Cell, Paragraph, Row, Table, Wrap},
};

use crate::database_view::{
    DatabaseFocus, DatabaseViewState, PendingTableEdit, PendingTableInsert, WorkspaceTab,
};

use super::text::table_display_value;

pub(super) fn render_table_data(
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
        let sort_columns = table_sort_columns(&state.table_sort, &data.columns);
        let default_header_style = Style::default()
            .fg(Color::White)
            .add_modifier(Modifier::BOLD);
        let sorted_header_style = Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD);
        let mut header_cells = vec![Cell::from("#").style(default_header_style)];
        for (column_index, _) in &visible_columns {
            header_cells.push(Cell::from("│").style(grid_style));
            let column_name = &data.columns[*column_index];
            let sort = sort_columns
                .iter()
                .enumerate()
                .find(|(_, sort)| sort.column == *column_name);
            let header = if let Some((sort_index, sort)) = sort {
                let suffix = if sort_columns.len() > 1 {
                    format!("{}[{}]", sort.direction.arrow(), sort_index + 1)
                } else {
                    sort.direction.arrow().to_string()
                };
                format!("{column_name} {suffix}")
            } else {
                column_name.clone()
            };
            let style = if sort.is_some() {
                sorted_header_style
            } else {
                default_header_style
            };
            header_cells.push(Cell::from(header).style(style));
        }
        let header = Row::new(header_cells);
        let pending_inserts = selected_entity_pending_inserts(state);
        let insert_rows = pending_inserts
            .iter()
            .enumerate()
            .map(|(insert_index, insert)| {
                let mut cells = vec![
                    Cell::from(format!("+{}", insert_index + 1)).style(
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Green)
                            .add_modifier(Modifier::BOLD),
                    ),
                ];
                for (column_index, _) in &visible_columns {
                    let column_name = &data.columns[*column_index];
                    cells.push(Cell::from("│").style(grid_style));
                    cells.push(
                        Cell::from(pending_insert_cell_value(insert, column_name)).style(
                            Style::default()
                                .fg(Color::Black)
                                .bg(Color::Green)
                                .add_modifier(Modifier::BOLD),
                        ),
                    );
                }
                Row::new(cells)
            });
        let data_rows = visible_rows
            .iter()
            .enumerate()
            .map(|(visible_row_index, row)| {
                let row_index = row_start + visible_row_index;
                let row_deleted = state.pending_deletes.iter().any(|delete| {
                    delete.row_index == data.offset + row_index
                        && state.selected_entity.as_ref().is_some_and(|entity| {
                            delete.database == entity.database && delete.entity == entity.name
                        })
                });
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
                    } else if row_deleted {
                        Style::default().fg(Color::Red)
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
        let rows = insert_rows.chain(data_rows);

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
    let pending_changes_count =
        state.pending_edits.len() + state.pending_deletes.len() + state.pending_inserts.len();
    if pending_changes_count > 0 {
        if !left_footer_spans.is_empty() {
            left_footer_spans.push(Span::raw("  "));
        }
        left_footer_spans.push(Span::styled(
            format!("changes: {pending_changes_count}"),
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

fn pending_edit_display_value(edit: &PendingTableEdit) -> String {
    edit.new_value
        .as_deref()
        .map(table_display_value)
        .unwrap_or_else(|| "[NULL]".to_string())
}

fn selected_entity_pending_inserts(state: &DatabaseViewState) -> Vec<&PendingTableInsert> {
    let Some(entity) = &state.selected_entity else {
        return Vec::new();
    };
    state
        .pending_inserts
        .iter()
        .filter(|insert| insert.database == entity.database && insert.entity == entity.name)
        .collect()
}

fn pending_insert_cell_value(insert: &PendingTableInsert, column_name: &str) -> String {
    insert
        .values
        .iter()
        .find(|(name, _)| name == column_name)
        .and_then(|(_, value)| value.as_deref())
        .map(table_display_value)
        .unwrap_or_else(|| "[NULL]".to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SortColumn {
    column: String,
    direction: SortDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortDirection {
    Asc,
    Desc,
}

impl SortDirection {
    fn arrow(self) -> &'static str {
        match self {
            Self::Asc => "↑",
            Self::Desc => "↓",
        }
    }
}

fn table_sort_columns(sort: &str, columns: &[String]) -> Vec<SortColumn> {
    let sort = sort.trim().trim_end_matches(';').trim();
    if sort.is_empty() {
        return Vec::new();
    }

    sort.split(',')
        .filter_map(|part| parse_sort_column(part, columns))
        .collect()
}

fn parse_sort_column(part: &str, columns: &[String]) -> Option<SortColumn> {
    let tokens = part
        .split_whitespace()
        .map(|token| token.trim_matches(|char| matches!(char, ',' | ';')))
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>();
    let raw_column = tokens.first()?;
    let normalized = normalize_sort_column(raw_column);
    let column = columns
        .iter()
        .find(|column| normalize_sort_column(column) == normalized)?
        .clone();
    let direction = if tokens
        .iter()
        .skip(1)
        .any(|token| token.eq_ignore_ascii_case("desc"))
    {
        SortDirection::Desc
    } else {
        SortDirection::Asc
    };
    Some(SortColumn { column, direction })
}

fn normalize_sort_column(column: &str) -> String {
    let column = column
        .trim()
        .trim_matches('"')
        .trim_matches('`')
        .trim_matches('[')
        .trim_matches(']');
    let column = column
        .rsplit('.')
        .next()
        .unwrap_or(column)
        .trim_matches('"')
        .trim_matches('`')
        .trim_matches('[')
        .trim_matches(']');
    column.to_lowercase()
}
