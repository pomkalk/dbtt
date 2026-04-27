use ratatui::style::{Color, Modifier, Style};

pub(super) fn focus_border_style(focused: bool) -> Style {
    if focused {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    }
}

pub(super) fn tab_style(active: bool) -> Style {
    if active {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    }
}

pub(super) fn connection_color(color: &str) -> Color {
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

pub(super) fn connection_color_is_background(color: &str) -> bool {
    color.starts_with("bg_")
}

pub(super) fn connection_name_style(color: &str) -> Style {
    if connection_color_is_background(color) {
        Style::default()
            .fg(Color::White)
            .bg(connection_color(color))
    } else {
        Style::default().fg(connection_color(color))
    }
}

pub(super) fn active_connection_name_style(color: &str) -> Style {
    connection_name_style(color)
}
