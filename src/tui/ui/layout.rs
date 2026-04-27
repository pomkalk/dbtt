use ratatui::layout::{Constraint, Direction, Layout, Rect};

pub(super) fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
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

pub(super) fn cell_details_area(
    area: Rect,
    field_name: &str,
    data_type: &str,
    value: &str,
) -> Rect {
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

pub(super) fn fixed_centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}
