use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, List, ListItem, Paragraph, Wrap},
};

use crate::{
    app::{App, Modal, View},
    bindings::{CONNECTIONS_BINDINGS, DATABASE_BINDINGS, MODAL_BINDINGS},
    connections::Connection,
};

pub fn render(frame: &mut Frame, app: &mut App) {
    let [body_area, footer_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(frame.area());

    match app.view.clone() {
        View::Connections => render_connections(frame, app, body_area),
        View::Database { connection_name } => {
            render_database(frame, app, body_area, &connection_name)
        }
    }

    render_footer(frame, app, footer_area);

    if let Some(modal) = &app.modal {
        render_modal(frame, modal);
    }

    if app.show_help {
        render_help(frame, app);
    }
}

fn render_connections(frame: &mut Frame, app: &mut App, area: Rect) {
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

    ListItem::new(Line::from(vec![
        Span::styled(
            connection.name.clone(),
            Style::default().add_modifier(Modifier::BOLD),
        ),
        Span::raw(suffix),
    ]))
}

fn render_database(frame: &mut Frame, app: &App, area: Rect, connection_name: &str) {
    let text = vec![
        Line::from("Database view placeholder"),
        Line::from(""),
        Line::from(format!("Connected to: {connection_name}")),
        Line::from(""),
        Line::from("This view will be configured in the next steps."),
    ];

    let paragraph = Paragraph::new(text)
        .block(
            Block::bordered()
                .title(" Database ")
                .title_bottom(format!(" Project: {} ", app.project_path.display())),
        )
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let bindings = match app.view {
        View::Connections => {
            "j/k: select | c/Enter: connect | n: new | e: edit | d: delete | h: help | Q: quit"
        }
        View::Database { .. } => "Esc: connections | h: help | Q: quit",
    };

    let status = app
        .notification
        .as_ref()
        .map(|message| format!("{bindings} | notification: {message}"))
        .unwrap_or_else(|| format!("{bindings} | press h for help"));

    let footer = Paragraph::new(Line::from(Span::styled(
        status,
        Style::default().fg(Color::Yellow),
    )));
    frame.render_widget(footer, area);
}

fn render_modal(frame: &mut Frame, modal: &Modal) {
    let area = centered_rect(52, 24, frame.area());
    frame.render_widget(Clear, area);

    let text = match modal {
        Modal::ConfirmDelete { connection_name } => vec![
            Line::from(format!("Delete connection `{connection_name}`?")),
            Line::from(""),
            Line::from("This action is a placeholder for now."),
            Line::from(""),
            Line::from("y/Enter: confirm | n/Esc: cancel"),
        ],
    };

    let paragraph = Paragraph::new(text)
        .block(Block::bordered().title(" Confirm delete "))
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_help(frame: &mut Frame, app: &App) {
    let area = centered_rect(62, 62, frame.area());
    frame.render_widget(Clear, area);

    let bindings = match app.view {
        View::Connections => CONNECTIONS_BINDINGS,
        View::Database { .. } => DATABASE_BINDINGS,
    };

    let mut lines = vec![Line::from("Key bindings"), Line::from("")];
    lines.extend(bindings.iter().map(|binding| {
        Line::from(vec![
            Span::styled(
                format!("{:<10}", binding.keys),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(binding.description),
        ])
    }));

    if app.modal.is_some() {
        lines.push(Line::from(""));
        lines.push(Line::from("Modal"));
        lines.extend(MODAL_BINDINGS.iter().map(|binding| {
            Line::from(vec![
                Span::styled(
                    format!("{:<10}", binding.keys),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(binding.description),
            ])
        }));
    }

    lines.push(Line::from(""));
    lines.push(Line::from("Press h, Enter, or Esc to close this help."));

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
