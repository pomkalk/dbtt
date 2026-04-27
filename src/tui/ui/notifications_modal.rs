use ratatui::{
    Frame,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
};

use crate::{app::App, notifications::NotificationKind};

use super::{layout::centered_rect, text::short_notification_text};

pub(super) fn render_notifications_history_modal(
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
