use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};

use crate::{
    database_view::{DatabaseViewState, TablePropertiesTab},
    db::{TableColumn, TableIndex, TableInfoItem},
};

use super::{style::tab_style, text::truncate};

pub(super) fn render_table_properties(frame: &mut Frame, state: &DatabaseViewState, area: Rect) {
    let [tabs_area, content_area] =
        Layout::vertical([Constraint::Length(2), Constraint::Min(0)]).areas(area);
    render_table_properties_tabs(frame, state.table_properties_tab, tabs_area);

    let Some(properties) = &state.selected_table_properties else {
        frame.render_widget(
            Paragraph::new("No table properties loaded.")
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true }),
            content_area,
        );
        return;
    };

    match state.table_properties_tab {
        TablePropertiesTab::Structure => {
            render_table_structure(frame, &properties.columns, content_area)
        }
        TablePropertiesTab::Indexes => {
            render_table_indexes(frame, &properties.indexes, content_area)
        }
        TablePropertiesTab::Info => render_table_info(frame, &properties.info, content_area),
    }
}

fn render_table_properties_tabs(frame: &mut Frame, active_tab: TablePropertiesTab, area: Rect) {
    let line = Line::from(vec![
        Span::styled(
            " Structure [1] ",
            tab_style(active_tab == TablePropertiesTab::Structure),
        ),
        Span::raw(" "),
        Span::styled(
            " Indexes [2] ",
            tab_style(active_tab == TablePropertiesTab::Indexes),
        ),
        Span::raw(" "),
        Span::styled(
            " Info [3] ",
            tab_style(active_tab == TablePropertiesTab::Info),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

fn render_table_structure(frame: &mut Frame, columns: &[TableColumn], area: Rect) {
    let mut lines = vec![Line::from(Span::styled(
        format!(
            "{:<24} {:<24} {:<8} {:<8} {}",
            "Column", "Type", "Null", "PK", "Default"
        ),
        Style::default()
            .fg(Color::Yellow)
            .add_modifier(Modifier::BOLD),
    ))];

    if columns.is_empty() {
        lines.push(Line::from("No columns found."));
    } else {
        lines.extend(columns.iter().map(|column| {
            Line::from(format!(
                "{:<24} {:<24} {:<8} {:<8} {}",
                truncate(&column.name, 24),
                truncate(&column.data_type, 24),
                if column.nullable { "yes" } else { "no" },
                if column.primary_key { "yes" } else { "no" },
                column.default_value.as_deref().unwrap_or("-")
            ))
        }));
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn render_table_indexes(frame: &mut Frame, indexes: &[TableIndex], area: Rect) {
    let mut lines = Vec::new();
    if indexes.is_empty() {
        lines.push(Line::from("No indexes found."));
    } else {
        for index in indexes {
            lines.push(Line::from(vec![
                Span::styled(
                    index.name.clone(),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(if index.unique { " unique" } else { "" }),
            ]));
            if !index.columns.is_empty() {
                lines.push(Line::from(format!(
                    "  columns: {}",
                    index.columns.join(", ")
                )));
            }
            if let Some(definition) = &index.definition {
                lines.push(Line::from(format!("  {definition}")));
            }
            lines.push(Line::from(""));
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn render_table_info(frame: &mut Frame, info: &[TableInfoItem], area: Rect) {
    let lines = if info.is_empty() {
        vec![Line::from("No table info found.")]
    } else {
        info.iter()
            .map(|item| {
                Line::from(vec![
                    Span::styled(
                        format!("{:<18}", item.label),
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(item.value.clone()),
                ])
            })
            .collect::<Vec<_>>()
    };

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}
