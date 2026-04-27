use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph, Wrap},
};

use crate::{
    database_view::{DatabaseFocus, DatabaseRow, DatabaseViewState, LeftTab},
    db::DatabaseEntityKind,
};

use super::style::{connection_name_style, focus_border_style, tab_style};

pub(super) fn render_database_left(frame: &mut Frame, state: &DatabaseViewState, area: Rect) {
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
