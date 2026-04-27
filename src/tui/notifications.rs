use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Wrap},
};

use crate::notifications::{NotificationKind, Notifications};

const NOTIFICATION_WIDTH: u16 = 42;
const NOTIFICATION_HEIGHT: u16 = 3;
const NOTIFICATION_GAP: u16 = 1;
const NOTIFICATION_TOP_MARGIN: u16 = 1;
const NOTIFICATION_RIGHT_MARGIN: u16 = 2;

pub fn render(frame: &mut Frame, notifications: &Notifications) {
    if notifications.is_empty() {
        return;
    }

    for (index, notification) in notifications.items().iter().rev().enumerate() {
        let area = notification_area(frame.area(), index as u16);
        frame.render_widget(Clear, area);
        let (label, color) = notification_label(notification.kind);
        let paragraph = Paragraph::new(Line::from(vec![
            Span::styled(label, Style::default().fg(color)),
            Span::raw(notification.message.clone()),
        ]))
        .block(Block::bordered())
        .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, area);
    }
}

fn notification_label(kind: NotificationKind) -> (&'static str, Color) {
    match kind {
        NotificationKind::Info => ("Info: ", Color::Cyan),
        NotificationKind::Error => ("Error: ", Color::Red),
    }
}

fn notification_area(area: Rect, index: u16) -> Rect {
    let width = NOTIFICATION_WIDTH.min(area.width.saturating_sub(NOTIFICATION_RIGHT_MARGIN));
    let x = area
        .x
        .saturating_add(area.width.saturating_sub(width + NOTIFICATION_RIGHT_MARGIN));
    let y = area.y.saturating_add(
        NOTIFICATION_TOP_MARGIN + index.saturating_mul(NOTIFICATION_HEIGHT + NOTIFICATION_GAP),
    );
    let height = NOTIFICATION_HEIGHT.min(area.height.saturating_sub(y.saturating_sub(area.y)));

    let [notification_area] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(width)])
        .areas(Rect {
            x,
            y,
            width,
            height,
        });

    notification_area
}
