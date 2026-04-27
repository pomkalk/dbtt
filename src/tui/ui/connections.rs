use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, List, ListItem, Paragraph, Wrap},
};

use crate::{app::App, connections::Connection};

use super::{
    layout::centered_rect,
    style::{connection_color, connection_color_is_background, connection_name_style},
};

pub(super) fn render_connections(frame: &mut Frame, app: &mut App, area: Rect) {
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
