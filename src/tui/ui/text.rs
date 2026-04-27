use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};

use crate::database_view::{TableQueryFocus, TableQueryForm};

pub(super) fn value_or_placeholder(value: &str, placeholder: &str) -> String {
    if value.is_empty() {
        format!("<{placeholder}>")
    } else {
        value.to_string()
    }
}

pub(super) fn masked_value(value: &str) -> String {
    if value.is_empty() {
        "<password>".to_string()
    } else {
        "*".repeat(value.chars().count())
    }
}

pub(super) fn short_notification_text(message: &str) -> String {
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

pub(super) fn truncate(value: &str, max_len: usize) -> String {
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

pub(super) fn table_display_value(value: &str) -> String {
    if value.is_empty() {
        "[EMPTY]".to_string()
    } else {
        value.to_string()
    }
}

pub(super) fn json_highlighted_lines(value: &str) -> Vec<Line<'static>> {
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

pub(super) fn table_query_suggestions_for_render(form: &TableQueryForm) -> Vec<String> {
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

pub(super) fn text_cursor_position(value: &str, cursor: usize) -> (u16, u16) {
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
