use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph},
};

use crate::database_view::{DatabaseFocus, DatabaseViewState, TablePropertiesTab, WorkspaceTab};

use super::{
    database_nav::render_database_left,
    style::{active_connection_name_style, focus_border_style, tab_style},
    table_data::render_table_data,
    table_properties::render_table_properties,
};

pub(super) fn render_database(frame: &mut Frame, area: Rect, state: &mut DatabaseViewState) {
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
