use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::{
    bindings::{self, Action},
    connection_form::{FormAction, NewConnectionForm},
    connections::{Connection, load_connections, save_connections},
    database_view::{
        CellEditForm, DatabaseFocus, DatabaseRow, DatabaseViewState, DatabaseVisibilityForm,
        LeftTab, NewRowField, NewRowForm, PendingTableChange, PendingTableDelete, PendingTableEdit,
        PendingTableEditsForm, PendingTableInsert, SelectedEntity, TableColumnsForm,
        TablePropertiesTab, TableQueryFocus, TableQueryForm, WorkspaceTab,
    },
    db::{
        TableColumn, TableData, execute_queries, list_databases, list_entities, table_count,
        table_data, table_properties, test_connection,
    },
    notifications::Notifications,
    settings::{ProjectSettings, TableSettings, save_settings},
};

#[derive(Debug)]
pub struct App {
    pub project_path: PathBuf,
    pub connections: Vec<Connection>,
    pub connection_list_state: ListState,
    pub view: View,
    pub modal: Option<Modal>,
    pub notifications: Notifications,
    pub settings: ProjectSettings,
    pub show_help: bool,
    pending_key_sequence: Option<char>,
    yanked_table_row: Option<YankedTableRow>,
    pending_table_data: Option<PendingTableData>,
    should_quit: bool,
}

#[derive(Debug, Clone)]
struct YankedTableRow {
    database: String,
    entity: String,
    fields: Vec<NewRowField>,
}

#[derive(Debug)]
struct PendingTableData {
    target: PendingTableDataTarget,
    handle: JoinHandle<Result<TableData, String>>,
}

#[derive(Debug, Clone)]
struct PendingTableDataTarget {
    connection_id: String,
    database: String,
    entity: String,
    reset_cursor: bool,
}

#[derive(Debug, Clone)]
pub enum View {
    Connections,
    Database(DatabaseViewState),
}

#[derive(Debug, Clone)]
pub enum Modal {
    ConfirmDelete {
        connection_id: String,
        connection_name: String,
    },
    ConnectionInfo {
        connection: Connection,
    },
    NotificationsHistory {
        selected: usize,
        details: Option<usize>,
        previous: Option<Box<Modal>>,
    },
    DatabaseVisibility(DatabaseVisibilityForm),
    TableColumns(TableColumnsForm),
    TableQuery(TableQueryForm),
    NewRow(NewRowForm),
    CellEdit(CellEditForm),
    PendingTableEdits(PendingTableEditsForm),
    TableLimitInput {
        value: String,
        cursor: usize,
    },
    CellDetails {
        field_name: String,
        data_type: String,
        value: String,
        scroll_x: usize,
        scroll_y: usize,
        json_mode: bool,
    },
    NewConnection(NewConnectionForm),
}

#[derive(Debug, Clone, Copy)]
enum PageRequest {
    Next,
    Previous,
    Limit(usize),
}

impl App {
    pub fn new(
        project_path: PathBuf,
        connections: Vec<Connection>,
        settings: ProjectSettings,
    ) -> Self {
        let mut connection_list_state = ListState::default();
        if !connections.is_empty() {
            connection_list_state.select(Some(0));
        }

        Self {
            project_path,
            connections,
            connection_list_state,
            view: View::Connections,
            modal: None,
            notifications: Notifications::default(),
            settings,
            show_help: false,
            pending_key_sequence: None,
            yanked_table_row: None,
            pending_table_data: None,
            should_quit: false,
        }
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub async fn tick(&mut self) {
        if let View::Database(state) = &mut self.view {
            if state.is_loading_table_data {
                state.table_loading_frame = state.table_loading_frame.wrapping_add(1);
            }
        }

        let Some(pending) = self
            .pending_table_data
            .as_ref()
            .filter(|pending| pending.handle.is_finished())
        else {
            return;
        };
        let target = pending.target.clone();
        let Some(pending) = self.pending_table_data.take() else {
            return;
        };

        let result = match pending.handle.await {
            Ok(result) => result,
            Err(error) => Err(error.to_string()),
        };
        self.apply_table_data_result(target, result);
    }

    pub async fn handle_key(&mut self, key: KeyEvent) {
        if self.is_notifications_history_key(key) {
            self.pending_key_sequence = None;
            self.open_notifications_history();
            return;
        }

        if self.show_help {
            self.handle_help_key(key);
            return;
        }

        if key.code == KeyCode::Char('?') {
            self.pending_key_sequence = None;
            self.show_help = true;
            return;
        }

        if let Some(modal) = self.modal.take() {
            self.pending_key_sequence = None;
            self.handle_modal_key(modal, key).await;
            return;
        }

        match self.view {
            View::Connections => {
                self.handle_connections_action(bindings::action_for_key(key))
                    .await
            }
            View::Database(_) => self.handle_database_key(key).await,
        }
    }

    async fn handle_connections_action(&mut self, action: Action) {
        match action {
            Action::MoveDown => self.select_next_connection(),
            Action::MoveUp => self.select_previous_connection(),
            Action::Delete => self.confirm_delete_selected_connection(),
            Action::NewConnection => {
                self.modal = Some(Modal::NewConnection(NewConnectionForm::new()))
            }
            Action::EditConnection => self.edit_selected_connection(),
            Action::ShowInfo => self.show_selected_connection_info(),
            Action::TestConnection => self.test_selected_connection().await,
            Action::Connect => self.open_selected_connection().await,
            Action::ToggleHelp => self.show_help = true,
            Action::Refresh => self.refresh_connections(),
            Action::Quit => self.should_quit = true,
            Action::None | Action::Confirm | Action::Cancel => {}
        }
    }

    async fn handle_database_key(&mut self, key: KeyEvent) {
        let View::Database(mut state) = std::mem::replace(&mut self.view, View::Connections) else {
            return;
        };

        if state.is_filtering_navigation {
            self.handle_navigation_filter_key(state, key).await;
            return;
        }

        if self.handle_database_key_sequence(&mut state, key).await {
            self.view = View::Database(state);
            return;
        }

        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Char('Q') => self.should_quit = true,
            KeyCode::Char('R') => {
                self.refresh_database_view(state).await;
            }
            KeyCode::Char('o') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                state.focus = DatabaseFocus::Left;
                state.left_tab = LeftTab::Db;
                self.view = View::Database(state);
            }
            KeyCode::Char('f')
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && state.focus == DatabaseFocus::Left
                    && state.left_tab == LeftTab::Db =>
            {
                self.start_navigation_filter(state).await;
            }
            KeyCode::Char('/')
                if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
            {
                self.start_navigation_filter(state).await;
            }
            KeyCode::Tab => {
                state.focus = match state.focus {
                    DatabaseFocus::Left => DatabaseFocus::WorkspaceTabs,
                    DatabaseFocus::WorkspaceTabs => DatabaseFocus::WorkspaceBody,
                    DatabaseFocus::WorkspaceBody => DatabaseFocus::Left,
                };
                self.view = View::Database(state);
            }
            KeyCode::BackTab => {
                state.focus = match state.focus {
                    DatabaseFocus::Left => DatabaseFocus::WorkspaceBody,
                    DatabaseFocus::WorkspaceTabs => DatabaseFocus::Left,
                    DatabaseFocus::WorkspaceBody => DatabaseFocus::WorkspaceTabs,
                };
                self.view = View::Database(state);
            }
            KeyCode::Enter
                if state.focus == DatabaseFocus::WorkspaceTabs
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                state.focus = DatabaseFocus::WorkspaceBody;
                self.view = View::Database(state);
            }
            KeyCode::Enter
                if state.focus == DatabaseFocus::WorkspaceTabs
                    && state.workspace_tab == WorkspaceTab::TableProperties =>
            {
                state.focus = DatabaseFocus::WorkspaceBody;
                self.view = View::Database(state);
            }
            KeyCode::Enter
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_selected_cell_details(state);
            }
            KeyCode::Char('K')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_selected_cell_details(state);
            }
            KeyCode::Char('1')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::TableProperties =>
            {
                state.table_properties_tab = TablePropertiesTab::Structure;
                self.view = View::Database(state);
            }
            KeyCode::Char('2')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::TableProperties =>
            {
                state.table_properties_tab = TablePropertiesTab::Indexes;
                self.view = View::Database(state);
            }
            KeyCode::Char('3')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::TableProperties =>
            {
                state.table_properties_tab = TablePropertiesTab::Info;
                self.view = View::Database(state);
            }
            KeyCode::Char('h') | KeyCode::Left
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                if let Some(column) = adjacent_visible_column_index(&state, false) {
                    state.selected_data_column = column;
                }
                self.view = View::Database(state);
            }
            KeyCode::Char('l') | KeyCode::Right
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                if let Some(column) = adjacent_visible_column_index(&state, true) {
                    state.selected_data_column = column;
                }
                self.view = View::Database(state);
            }
            KeyCode::Char('j') | KeyCode::Down
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                if let Some(data) = &state.selected_table_data {
                    state.selected_data_row =
                        (state.selected_data_row + 1).min(data.rows.len().saturating_sub(1));
                }
                self.view = View::Database(state);
            }
            KeyCode::Char('k') | KeyCode::Up
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                state.selected_data_row = state.selected_data_row.saturating_sub(1);
                self.view = View::Database(state);
            }
            KeyCode::Char('d')
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.move_data_cursor_half_page(&mut state, true);
                self.view = View::Database(state);
            }
            KeyCode::Char('u')
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.move_data_cursor_half_page(&mut state, false);
                self.view = View::Database(state);
            }
            KeyCode::Char('f')
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.move_data_cursor_full_page(&mut state, true);
                self.view = View::Database(state);
            }
            KeyCode::Char('b')
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.move_data_cursor_full_page(&mut state, false);
                self.view = View::Database(state);
            }
            KeyCode::Char('G')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                if let Some(data) = &state.selected_table_data {
                    state.selected_data_row = data.rows.len().saturating_sub(1);
                }
                self.view = View::Database(state);
            }
            KeyCode::Char(']')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.load_selected_table_page(state, PageRequest::Next)
                    .await;
            }
            KeyCode::Char('[')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.load_selected_table_page(state, PageRequest::Previous)
                    .await;
            }
            KeyCode::Char('M')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                let value = state
                    .selected_table_data
                    .as_ref()
                    .map(|data| data.limit.to_string())
                    .unwrap_or_else(|| "100".to_string());
                let cursor = value.len();
                self.view = View::Database(state);
                self.modal = Some(Modal::TableLimitInput { value, cursor });
            }
            KeyCode::Char('c')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.count_selected_table(state).await;
            }
            KeyCode::Char('i')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_cell_edit_modal(state);
            }
            KeyCode::Char('e')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_cell_edit_modal(state);
            }
            KeyCode::Char('a')
                if key.modifiers.contains(KeyModifiers::CONTROL)
                    && state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_pending_table_edits_modal(state);
            }
            KeyCode::Char('A')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_new_row_modal(state);
            }
            KeyCode::Char('o') | KeyCode::Char('O')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_new_row_modal(state);
            }
            KeyCode::Char('D')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_duplicate_row_modal(state);
            }
            KeyCode::Char('p')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.paste_yanked_table_row(state);
            }
            KeyCode::Char('u')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.remove_pending_edit_for_selected_cell(&mut state, false);
                self.view = View::Database(state);
            }
            KeyCode::Char('U')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.remove_pending_edit_for_selected_cell(&mut state, true);
                self.view = View::Database(state);
            }
            KeyCode::Char('v')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_table_columns_modal(state);
            }
            KeyCode::Char('V')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.reset_table_columns(state);
            }
            KeyCode::Char('f')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_table_query_modal(state);
            }
            KeyCode::Char('/')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_table_query_modal(state);
            }
            KeyCode::Char('F')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.reset_table_query(state).await;
            }
            KeyCode::Char('*')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_cell_filter_modal(state, false);
            }
            KeyCode::Char('%')
                if state.focus == DatabaseFocus::WorkspaceBody
                    && state.workspace_tab == WorkspaceTab::Data =>
            {
                self.open_cell_filter_modal(state, true);
            }
            KeyCode::Char('1')
                if matches!(
                    state.focus,
                    DatabaseFocus::WorkspaceTabs | DatabaseFocus::WorkspaceBody
                ) =>
            {
                state.workspace_tab = WorkspaceTab::Data;
                self.view = View::Database(state);
            }
            KeyCode::Char('2')
                if matches!(
                    state.focus,
                    DatabaseFocus::WorkspaceTabs | DatabaseFocus::WorkspaceBody
                ) =>
            {
                state.workspace_tab = WorkspaceTab::TableProperties;
                self.view = View::Database(state);
            }
            KeyCode::Char('1') if state.focus == DatabaseFocus::Left => {
                state.left_tab = LeftTab::Db;
                self.view = View::Database(state);
            }
            KeyCode::Char('2') if state.focus == DatabaseFocus::Left => {
                state.left_tab = LeftTab::Queries;
                self.view = View::Database(state);
            }
            KeyCode::Char('3') if state.focus == DatabaseFocus::Left => {
                state.left_tab = LeftTab::Export;
                self.view = View::Database(state);
            }
            KeyCode::Char('v')
                if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
            {
                self.open_database_visibility(state).await;
            }
            KeyCode::Char('j') | KeyCode::Down if state.focus == DatabaseFocus::Left => {
                state.select_next();
                self.persist_database_navigation(&state);
                self.view = View::Database(state);
            }
            KeyCode::Char('k') | KeyCode::Up if state.focus == DatabaseFocus::Left => {
                state.select_previous();
                self.persist_database_navigation(&state);
                self.view = View::Database(state);
            }
            KeyCode::Char('h') | KeyCode::Left
                if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
            {
                state.collapse_selected_directory();
                self.persist_database_navigation(&state);
                self.view = View::Database(state);
            }
            KeyCode::Char('l') | KeyCode::Right
                if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
            {
                self.open_selected_database_node(state, false).await;
            }
            KeyCode::Enter
                if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
            {
                self.open_selected_database_node(state, true).await;
            }
            _ => {
                self.view = View::Database(state);
            }
        }
    }

    async fn handle_database_key_sequence(
        &mut self,
        state: &mut DatabaseViewState,
        key: KeyEvent,
    ) -> bool {
        let KeyCode::Char(char) = key.code else {
            self.pending_key_sequence = None;
            return false;
        };
        if key.modifiers.contains(KeyModifiers::CONTROL)
            || key.modifiers.contains(KeyModifiers::ALT)
        {
            self.pending_key_sequence = None;
            return false;
        }

        if let Some(prefix) = self.pending_key_sequence.take() {
            match (prefix, char) {
                ('d', 'd')
                    if state.focus == DatabaseFocus::WorkspaceBody
                        && state.workspace_tab == WorkspaceTab::Data =>
                {
                    self.mark_selected_row_for_deletion(state);
                    return true;
                }
                ('g', 'g')
                    if state.focus == DatabaseFocus::WorkspaceBody
                        && state.workspace_tab == WorkspaceTab::Data =>
                {
                    state.selected_data_row = 0;
                    return true;
                }
                ('y', 'y')
                    if state.focus == DatabaseFocus::WorkspaceBody
                        && state.workspace_tab == WorkspaceTab::Data =>
                {
                    match self.yanked_row_from_selected(state) {
                        Ok(row) => {
                            self.yanked_table_row = Some(row);
                            self.notify_success("row yanked");
                        }
                        Err(error) => self.notify_error(error),
                    }
                    return true;
                }
                ('z', 'o')
                    if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
                {
                    self.expand_selected_database_node(state).await;
                    return true;
                }
                ('z', 'c')
                    if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
                {
                    state.collapse_selected_directory();
                    self.persist_database_navigation(state);
                    return true;
                }
                ('z', 'a')
                    if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
                {
                    self.toggle_selected_database_node(state).await;
                    return true;
                }
                ('z', 'R')
                    if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
                {
                    self.expand_all_database_nodes(state).await;
                    return true;
                }
                ('z', 'M')
                    if state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db =>
                {
                    collapse_all_database_nodes(state);
                    self.persist_database_navigation(state);
                    return true;
                }
                _ => return true,
            }
        }

        let data_table = state.focus == DatabaseFocus::WorkspaceBody
            && state.workspace_tab == WorkspaceTab::Data;
        let database_tree = state.focus == DatabaseFocus::Left && state.left_tab == LeftTab::Db;
        let starts_sequence =
            (data_table && matches!(char, 'd' | 'g' | 'y')) || (database_tree && char == 'z');
        if starts_sequence {
            self.pending_key_sequence = Some(char);
            return true;
        }

        false
    }

    async fn handle_navigation_filter_key(&mut self, mut state: DatabaseViewState, key: KeyEvent) {
        match key.code {
            KeyCode::Enter | KeyCode::Esc => {
                state.is_filtering_navigation = false;
                state.selected_row = state.selected_row.min(state.rows().len().saturating_sub(1));
            }
            KeyCode::Backspace => {
                state.navigation_filter.pop();
                state.selected_row = 0;
            }
            KeyCode::Char(char)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                state.navigation_filter.push(char);
                state.selected_row = 0;
            }
            _ => {}
        }
        self.view = View::Database(state);
    }

    async fn start_navigation_filter(&mut self, mut state: DatabaseViewState) {
        for index in 0..state.databases.len() {
            if state.databases[index].entities.is_some() {
                continue;
            }

            let database_name = state.databases[index].name.clone();
            match list_entities(&state.connection, &database_name).await {
                Ok(entities) => state.databases[index].entities = Some(entities),
                Err(error) => {
                    self.notify_error(format!("failed to load database entities: {error}"));
                    self.view = View::Database(state);
                    return;
                }
            }
        }

        state.focus = DatabaseFocus::Left;
        state.left_tab = LeftTab::Db;
        state.is_filtering_navigation = true;
        state.selected_row = 0;
        self.view = View::Database(state);
    }

    async fn expand_selected_database_node(&mut self, state: &mut DatabaseViewState) {
        let Some(selected_row) = state.rows().get(state.selected_row).copied() else {
            return;
        };
        match selected_row {
            DatabaseRow::Database(database_index) => {
                self.ensure_database_entities_loaded(state, database_index)
                    .await;
                if let Some(database) = state.databases.get_mut(database_index) {
                    database.expanded = true;
                }
            }
            DatabaseRow::TablesGroup(database_index) | DatabaseRow::Table(database_index, _) => {
                self.ensure_database_entities_loaded(state, database_index)
                    .await;
                if let Some(database) = state.databases.get_mut(database_index) {
                    database.expanded = true;
                    database.tables_expanded = true;
                }
            }
            DatabaseRow::ViewsGroup(database_index) | DatabaseRow::View(database_index, _) => {
                self.ensure_database_entities_loaded(state, database_index)
                    .await;
                if let Some(database) = state.databases.get_mut(database_index) {
                    database.expanded = true;
                    database.views_expanded = true;
                }
            }
        }
        state.clamp_selected_row();
        self.persist_database_navigation(state);
    }

    async fn toggle_selected_database_node(&mut self, state: &mut DatabaseViewState) {
        let Some(selected_row) = state.rows().get(state.selected_row).copied() else {
            return;
        };
        match selected_row {
            DatabaseRow::Database(database_index) => {
                let expanded = state
                    .databases
                    .get(database_index)
                    .is_some_and(|database| database.expanded);
                if expanded {
                    state.collapse_selected_directory();
                } else {
                    self.expand_selected_database_node(state).await;
                }
            }
            DatabaseRow::TablesGroup(database_index) | DatabaseRow::Table(database_index, _) => {
                let expanded = state
                    .databases
                    .get(database_index)
                    .is_some_and(|database| database.tables_expanded);
                if let Some(database) = state.databases.get_mut(database_index) {
                    database.expanded = true;
                    database.tables_expanded = !expanded;
                }
            }
            DatabaseRow::ViewsGroup(database_index) | DatabaseRow::View(database_index, _) => {
                let expanded = state
                    .databases
                    .get(database_index)
                    .is_some_and(|database| database.views_expanded);
                if let Some(database) = state.databases.get_mut(database_index) {
                    database.expanded = true;
                    database.views_expanded = !expanded;
                }
            }
        }
        state.clamp_selected_row();
        self.persist_database_navigation(state);
    }

    async fn expand_all_database_nodes(&mut self, state: &mut DatabaseViewState) {
        for index in 0..state.databases.len() {
            self.ensure_database_entities_loaded(state, index).await;
            if let Some(database) = state.databases.get_mut(index) {
                database.expanded = true;
                database.tables_expanded = true;
                database.views_expanded = true;
            }
        }
        state.clamp_selected_row();
        self.persist_database_navigation(state);
    }

    async fn ensure_database_entities_loaded(
        &mut self,
        state: &mut DatabaseViewState,
        database_index: usize,
    ) {
        let Some(database) = state.databases.get(database_index) else {
            return;
        };
        if database.entities.is_some() {
            return;
        }
        let database_name = database.name.clone();
        match list_entities(&state.connection, &database_name).await {
            Ok(entities) => {
                if let Some(database) = state.databases.get_mut(database_index) {
                    database.entities = Some(entities);
                }
            }
            Err(error) => {
                self.notify_error(format!("failed to load database entities: {error}"));
            }
        }
    }

    async fn handle_modal_key(&mut self, modal: Modal, key: KeyEvent) {
        match modal {
            Modal::ConfirmDelete {
                connection_id,
                connection_name,
            } => {
                self.handle_delete_modal_key(connection_id, connection_name, key);
            }
            Modal::ConnectionInfo { connection } => self.handle_info_modal_key(connection, key),
            Modal::NotificationsHistory {
                selected,
                details,
                previous,
            } => self.handle_notifications_history_key(selected, details, previous, key),
            Modal::DatabaseVisibility(mut form) => {
                self.handle_database_visibility_key(&mut form, key)
            }
            Modal::TableColumns(mut form) => self.handle_table_columns_key(&mut form, key),
            Modal::TableQuery(mut form) => self.handle_table_query_key(&mut form, key).await,
            Modal::NewRow(mut form) => self.handle_new_row_key(&mut form, key),
            Modal::CellEdit(mut form) => self.handle_cell_edit_key(&mut form, key),
            Modal::PendingTableEdits(mut form) => {
                self.handle_pending_table_edits_key(&mut form, key).await
            }
            Modal::TableLimitInput { value, cursor } => {
                self.handle_table_limit_input_key(value, cursor, key).await
            }
            Modal::CellDetails {
                field_name,
                data_type,
                value,
                scroll_x,
                scroll_y,
                json_mode,
            } => self.handle_cell_details_key(
                field_name, data_type, value, scroll_x, scroll_y, json_mode, key,
            ),
            Modal::NewConnection(mut form) => {
                self.handle_new_connection_form_key(&mut form, key).await
            }
        }
    }

    fn handle_info_modal_key(&mut self, connection: Connection, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter => {}
            KeyCode::Char('?') => {
                self.modal = Some(Modal::ConnectionInfo { connection });
                self.show_help = true;
            }
            KeyCode::Char('Q') => self.should_quit = true,
            _ => self.modal = Some(Modal::ConnectionInfo { connection }),
        }
    }

    fn handle_delete_modal_key(
        &mut self,
        connection_id: String,
        connection_name: String,
        key: KeyEvent,
    ) {
        match bindings::modal_action_for_key(key) {
            Action::Confirm => self.delete_connection(&connection_id, &connection_name),
            Action::Cancel => self.notify("delete cancelled"),
            Action::ToggleHelp => {
                self.modal = Some(Modal::ConfirmDelete {
                    connection_id,
                    connection_name,
                });
                self.show_help = true;
            }
            Action::Refresh => {
                self.modal = Some(Modal::ConfirmDelete {
                    connection_id,
                    connection_name,
                });
                self.refresh_connections();
            }
            Action::Quit => self.should_quit = true,
            _ => {
                self.modal = Some(Modal::ConfirmDelete {
                    connection_id,
                    connection_name,
                })
            }
        }
    }

    async fn handle_new_connection_form_key(
        &mut self,
        form: &mut NewConnectionForm,
        key: KeyEvent,
    ) {
        match form.handle_key(key) {
            FormAction::None => self.modal = Some(Modal::NewConnection(form.clone())),
            FormAction::Cancel => self.notify("new connection cancelled"),
            FormAction::Test => {
                let connection = form.to_connection();
                match test_connection(&connection).await {
                    Ok(()) => self
                        .notify_success(format!("connection `{}` test succeeded", connection.name)),
                    Err(error) => self.notify_error(format!(
                        "connection `{}` test failed: {error}",
                        connection.name
                    )),
                }
                self.modal = Some(Modal::NewConnection(form.clone()));
            }
            FormAction::Save => self.save_connection_from_form(form),
        }
    }

    fn handle_notifications_history_key(
        &mut self,
        selected: usize,
        details: Option<usize>,
        previous: Option<Box<Modal>>,
        key: KeyEvent,
    ) {
        if let Some(detail_index) = details {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter => {
                    self.modal = Some(Modal::NotificationsHistory {
                        selected,
                        details: None,
                        previous,
                    });
                }
                KeyCode::Char('Q') => self.should_quit = true,
                _ => {
                    self.modal = Some(Modal::NotificationsHistory {
                        selected,
                        details: Some(detail_index),
                        previous,
                    });
                }
            }
            return;
        }

        let len = self.notifications.history().len();
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.modal = previous.map(|modal| *modal),
            KeyCode::Enter if len > 0 => {
                self.modal = Some(Modal::NotificationsHistory {
                    selected,
                    details: Some(selected.min(len - 1)),
                    previous,
                });
            }
            KeyCode::Char('j') | KeyCode::Down if len > 0 => {
                self.modal = Some(Modal::NotificationsHistory {
                    selected: if selected == 0 { len - 1 } else { selected - 1 },
                    details: None,
                    previous,
                });
            }
            KeyCode::Char('k') | KeyCode::Up if len > 0 => {
                self.modal = Some(Modal::NotificationsHistory {
                    selected: (selected + 1) % len,
                    details: None,
                    previous,
                });
            }
            KeyCode::Char('Q') => self.should_quit = true,
            _ => {
                self.modal = Some(Modal::NotificationsHistory {
                    selected,
                    details: None,
                    previous,
                });
            }
        }
    }

    fn handle_database_visibility_key(&mut self, form: &mut DatabaseVisibilityForm, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Char('j') | KeyCode::Down => {
                form.select_next();
                self.modal = Some(Modal::DatabaseVisibility(form.clone()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                form.select_previous();
                self.modal = Some(Modal::DatabaseVisibility(form.clone()));
            }
            KeyCode::Char(' ') => {
                form.toggle_selected();
                self.modal = Some(Modal::DatabaseVisibility(form.clone()));
            }
            KeyCode::Enter => self.save_database_visibility(form),
            _ => self.modal = Some(Modal::DatabaseVisibility(form.clone())),
        }
    }

    fn handle_table_columns_key(&mut self, form: &mut TableColumnsForm, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Char('j') | KeyCode::Down => {
                form.select_next();
                self.modal = Some(Modal::TableColumns(form.clone()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                form.select_previous();
                self.modal = Some(Modal::TableColumns(form.clone()));
            }
            KeyCode::Char('J') => {
                form.move_selected_down();
                self.modal = Some(Modal::TableColumns(form.clone()));
            }
            KeyCode::Char('K') => {
                form.move_selected_up();
                self.modal = Some(Modal::TableColumns(form.clone()));
            }
            KeyCode::Char(' ') => {
                form.toggle_selected();
                self.modal = Some(Modal::TableColumns(form.clone()));
            }
            KeyCode::Enter => self.save_table_columns(form),
            _ => self.modal = Some(Modal::TableColumns(form.clone())),
        }
    }

    async fn handle_table_query_key(&mut self, form: &mut TableQueryForm, key: KeyEvent) {
        match key.code {
            KeyCode::Esc if form.completion_open => {
                form.completion_open = false;
                self.modal = Some(Modal::TableQuery(form.clone()));
            }
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Tab | KeyCode::BackTab => {
                if form.completion_open {
                    apply_selected_table_query_completion(form);
                    self.modal = Some(Modal::TableQuery(form.clone()));
                    return;
                }
                form.focus = match form.focus {
                    TableQueryFocus::Filter => TableQueryFocus::Sort,
                    TableQueryFocus::Sort => TableQueryFocus::Filter,
                };
                form.completion_open = false;
                form.completion_selected = 0;
                self.modal = Some(Modal::TableQuery(form.clone()));
            }
            KeyCode::Enter if form.completion_open => {
                apply_selected_table_query_completion(form);
                self.modal = Some(Modal::TableQuery(form.clone()));
            }
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                let View::Database(mut state) =
                    std::mem::replace(&mut self.view, View::Connections)
                else {
                    return;
                };
                state.table_filter = form.filter.trim().to_string();
                state.table_sort = form.sort.trim().to_string();
                state.table_count = None;
                self.persist_table_settings(&state);
                let limit = state
                    .selected_table_data
                    .as_ref()
                    .map(|data| data.limit)
                    .unwrap_or(100);
                self.load_selected_table_page(state, PageRequest::Limit(limit))
                    .await;
            }
            KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                select_next_table_query_completion(form);
                self.modal = Some(Modal::TableQuery(form.clone()));
            }
            KeyCode::Char('p') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                select_previous_table_query_completion(form);
                self.modal = Some(Modal::TableQuery(form.clone()));
            }
            _ => {
                edit_table_query_form(form, key);
                update_table_query_completion(form);
                self.modal = Some(Modal::TableQuery(form.clone()));
            }
        }
    }

    fn handle_new_row_key(&mut self, form: &mut NewRowForm, key: KeyEvent) {
        if form.action_menu_open {
            match key.code {
                KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('n')
                    if key.modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    form.action_menu_open = false;
                    self.modal = Some(Modal::NewRow(form.clone()));
                }
                KeyCode::Enter => {
                    if let Some(field) = form.selected_field_mut() {
                        field.value = Uuid::new_v4().to_string();
                        field.cursor = field.value.len();
                        field.null_value = false;
                    }
                    form.action_menu_open = false;
                    self.modal = Some(Modal::NewRow(form.clone()));
                }
                _ => self.modal = Some(Modal::NewRow(form.clone())),
            }
            return;
        }

        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.queue_new_row(form);
            }
            KeyCode::Char('n') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                form.action_menu_open = true;
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                let Some(field) = form.selected_field_mut() else {
                    self.modal = Some(Modal::NewRow(form.clone()));
                    return;
                };
                if field.nullable {
                    field.null_value = true;
                } else {
                    self.notify_error("field does not allow NULL");
                }
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Down | KeyCode::Tab => {
                form.select_next();
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Up | KeyCode::BackTab => {
                form.select_previous();
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Left => {
                if let Some(field) = form.selected_field_mut() {
                    field.cursor = previous_char_boundary(&field.value, field.cursor);
                }
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Right => {
                if let Some(field) = form.selected_field_mut() {
                    field.cursor = next_char_boundary(&field.value, field.cursor);
                }
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Home => {
                if let Some(field) = form.selected_field_mut() {
                    field.cursor = 0;
                }
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::End => {
                if let Some(field) = form.selected_field_mut() {
                    field.cursor = field.value.len();
                }
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Backspace => {
                if let Some(field) = form.selected_field_mut() {
                    field.null_value = false;
                    field.cursor = clamp_char_boundary(&field.value, field.cursor);
                    if field.cursor > 0 {
                        let previous = previous_char_boundary(&field.value, field.cursor);
                        field.value.drain(previous..field.cursor);
                        field.cursor = previous;
                    }
                }
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Delete => {
                if let Some(field) = form.selected_field_mut() {
                    field.null_value = false;
                    field.cursor = clamp_char_boundary(&field.value, field.cursor);
                    if field.cursor < field.value.len() {
                        let next = next_char_boundary(&field.value, field.cursor);
                        field.value.drain(field.cursor..next);
                    }
                }
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            KeyCode::Char(char)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                if let Some(field) = form.selected_field_mut() {
                    field.null_value = false;
                    field.cursor = clamp_char_boundary(&field.value, field.cursor);
                    field.value.insert(field.cursor, char);
                    field.cursor += char.len_utf8();
                }
                self.modal = Some(Modal::NewRow(form.clone()));
            }
            _ => self.modal = Some(Modal::NewRow(form.clone())),
        }
    }

    async fn handle_table_limit_input_key(
        &mut self,
        mut value: String,
        mut cursor: usize,
        key: KeyEvent,
    ) {
        cursor = cursor.min(value.len());
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Enter => {
                let Ok(limit) = value.parse::<usize>() else {
                    self.notify_error("limit must be a positive number");
                    self.modal = Some(Modal::TableLimitInput { value, cursor });
                    return;
                };
                if limit == 0 {
                    self.notify_error("limit must be greater than 0");
                    self.modal = Some(Modal::TableLimitInput { value, cursor });
                    return;
                }

                let View::Database(state) = std::mem::replace(&mut self.view, View::Connections)
                else {
                    return;
                };
                self.load_selected_table_page(state, PageRequest::Limit(limit))
                    .await;
            }
            KeyCode::Left => {
                cursor = cursor.saturating_sub(1);
                self.modal = Some(Modal::TableLimitInput { value, cursor });
            }
            KeyCode::Right => {
                cursor = (cursor + 1).min(value.len());
                self.modal = Some(Modal::TableLimitInput { value, cursor });
            }
            KeyCode::Backspace => {
                if cursor > 0 {
                    value.remove(cursor - 1);
                    cursor -= 1;
                }
                self.modal = Some(Modal::TableLimitInput { value, cursor });
            }
            KeyCode::Delete => {
                if cursor < value.len() {
                    value.remove(cursor);
                }
                self.modal = Some(Modal::TableLimitInput { value, cursor });
            }
            KeyCode::Char(char) if char.is_ascii_digit() => {
                value.insert(cursor, char);
                cursor += 1;
                self.modal = Some(Modal::TableLimitInput { value, cursor });
            }
            _ => self.modal = Some(Modal::TableLimitInput { value, cursor }),
        }
    }

    fn handle_cell_details_key(
        &mut self,
        field_name: String,
        data_type: String,
        mut value: String,
        mut scroll_x: usize,
        mut scroll_y: usize,
        mut json_mode: bool,
        key: KeyEvent,
    ) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter => {}
            KeyCode::Char('j') | KeyCode::Down => {
                scroll_y = scroll_y.saturating_add(1);
                self.modal = Some(Modal::CellDetails {
                    field_name,
                    data_type,
                    value,
                    scroll_x,
                    scroll_y,
                    json_mode,
                });
            }
            KeyCode::Char('k') | KeyCode::Up => {
                scroll_y = scroll_y.saturating_sub(1);
                self.modal = Some(Modal::CellDetails {
                    field_name,
                    data_type,
                    value,
                    scroll_x,
                    scroll_y,
                    json_mode,
                });
            }
            KeyCode::Char('l') | KeyCode::Right => {
                scroll_x = scroll_x.saturating_add(2);
                self.modal = Some(Modal::CellDetails {
                    field_name,
                    data_type,
                    value,
                    scroll_x,
                    scroll_y,
                    json_mode,
                });
            }
            KeyCode::Char('h') | KeyCode::Left => {
                scroll_x = scroll_x.saturating_sub(2);
                self.modal = Some(Modal::CellDetails {
                    field_name,
                    data_type,
                    value,
                    scroll_x,
                    scroll_y,
                    json_mode,
                });
            }
            KeyCode::Char('J') => {
                match serde_json::from_str::<serde_json::Value>(&value)
                    .and_then(|json| serde_json::to_string_pretty(&json))
                {
                    Ok(pretty) => {
                        value = pretty;
                        scroll_x = 0;
                        scroll_y = 0;
                        json_mode = true;
                    }
                    Err(error) => {
                        self.notify_error(format!("failed to parse cell value as JSON: {error}"));
                    }
                }
                self.modal = Some(Modal::CellDetails {
                    field_name,
                    data_type,
                    value,
                    scroll_x,
                    scroll_y,
                    json_mode,
                });
            }
            _ => {
                self.modal = Some(Modal::CellDetails {
                    field_name,
                    data_type,
                    value,
                    scroll_x,
                    scroll_y,
                    json_mode,
                });
            }
        }
    }

    fn handle_cell_edit_key(&mut self, form: &mut CellEditForm, key: KeyEvent) {
        form.cursor = clamp_char_boundary(&form.value, form.cursor);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                form.null_value = true;
                self.modal = Some(Modal::CellEdit(form.clone()));
            }
            KeyCode::Enter => {
                if !cell_edit_changed(form) {
                    if self.remove_pending_edit_for_form(form) {
                        self.notify_success("pending cell edit removed");
                    } else {
                        self.notify("cell value was not changed");
                    }
                    return;
                }
                self.queue_cell_edit(form);
            }
            KeyCode::Left => {
                form.cursor = previous_char_boundary(&form.value, form.cursor);
                self.modal = Some(Modal::CellEdit(form.clone()));
            }
            KeyCode::Right => {
                form.cursor = next_char_boundary(&form.value, form.cursor);
                self.modal = Some(Modal::CellEdit(form.clone()));
            }
            KeyCode::Home => {
                form.cursor = 0;
                self.modal = Some(Modal::CellEdit(form.clone()));
            }
            KeyCode::End => {
                form.cursor = form.value.len();
                self.modal = Some(Modal::CellEdit(form.clone()));
            }
            KeyCode::Backspace => {
                form.null_value = false;
                if form.cursor > 0 {
                    let previous = previous_char_boundary(&form.value, form.cursor);
                    form.value.drain(previous..form.cursor);
                    form.cursor = previous;
                }
                self.modal = Some(Modal::CellEdit(form.clone()));
            }
            KeyCode::Delete => {
                form.null_value = false;
                if form.cursor < form.value.len() {
                    let next = next_char_boundary(&form.value, form.cursor);
                    form.value.drain(form.cursor..next);
                }
                self.modal = Some(Modal::CellEdit(form.clone()));
            }
            KeyCode::Char(char)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && !key.modifiers.contains(KeyModifiers::ALT) =>
            {
                form.null_value = false;
                form.value.insert(form.cursor, char);
                form.cursor += char.len_utf8();
                self.modal = Some(Modal::CellEdit(form.clone()));
            }
            _ => self.modal = Some(Modal::CellEdit(form.clone())),
        }
    }

    async fn handle_pending_table_edits_key(
        &mut self,
        form: &mut PendingTableEditsForm,
        key: KeyEvent,
    ) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Char('j') | KeyCode::Down => {
                form.select_next();
                self.modal = Some(Modal::PendingTableEdits(form.clone()));
            }
            KeyCode::Char('k') | KeyCode::Up => {
                form.select_previous();
                self.modal = Some(Modal::PendingTableEdits(form.clone()));
            }
            KeyCode::Char('d') => {
                form.remove_selected();
                if let View::Database(state) = &mut self.view {
                    apply_pending_table_changes(state, &form.changes);
                }
                if form.changes.is_empty() {
                    self.notify("all pending changes removed");
                } else {
                    self.modal = Some(Modal::PendingTableEdits(form.clone()));
                }
            }
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.apply_pending_table_edits(form).await;
            }
            _ => self.modal = Some(Modal::PendingTableEdits(form.clone())),
        }
    }

    fn queue_cell_edit(&mut self, form: &CellEditForm) {
        let sql = build_update_sql(
            self.current_driver_name(),
            &form.entity,
            &form.field_name,
            if form.null_value {
                None
            } else {
                Some(form.value.as_str())
            },
            &form.pk_values,
        );
        let edit = PendingTableEdit {
            database: form.database.clone(),
            entity: form.entity.clone(),
            field_name: form.field_name.clone(),
            data_type: form.data_type.clone(),
            row_index: form.row_index,
            column_index: form.column_index,
            new_value: (!form.null_value).then(|| form.value.clone()),
            pk_values: form.pk_values.clone(),
            sql,
        };
        if let View::Database(state) = &mut self.view {
            state.pending_edits.retain(|pending| {
                !(pending.database == edit.database
                    && pending.entity == edit.entity
                    && pending.field_name == edit.field_name
                    && pending.pk_values == edit.pk_values)
            });
            state.pending_edits.push(edit);
        }
        self.notify_success("cell edit queued");
    }

    fn remove_pending_edit_for_form(&mut self, form: &CellEditForm) -> bool {
        let View::Database(state) = &mut self.view else {
            return false;
        };
        let before = state.pending_edits.len();
        state.pending_edits.retain(|pending| {
            !(pending.database == form.database
                && pending.entity == form.entity
                && pending.field_name == form.field_name
                && pending.pk_values == form.pk_values)
        });
        before != state.pending_edits.len()
    }

    fn queue_new_row(&mut self, form: &NewRowForm) {
        let values = form
            .fields
            .iter()
            .map(|field| {
                (
                    field.name.clone(),
                    (!field.null_value).then(|| field.value.clone()),
                )
            })
            .collect::<Vec<_>>();
        let sql = build_insert_sql(self.current_driver_name(), &form.entity, &values);
        let insert = PendingTableInsert {
            database: form.database.clone(),
            entity: form.entity.clone(),
            values,
            sql,
        };
        if let View::Database(state) = &mut self.view {
            state.pending_inserts.push(insert);
        }
        self.notify_success("new row insert queued");
    }

    fn mark_selected_row_for_deletion(&mut self, state: &mut DatabaseViewState) {
        let Some(entity) = state.selected_entity.clone() else {
            self.notify_error("no table selected");
            return;
        };
        if entity.kind != crate::db::DatabaseEntityKind::Table {
            self.notify_error("only table rows can be deleted");
            return;
        }
        let Some(data) = &state.selected_table_data else {
            self.notify_error("no table data loaded");
            return;
        };
        let Some(properties) = &state.selected_table_properties else {
            self.notify_error("table properties are not loaded");
            return;
        };
        let Some(row) = data.rows.get(state.selected_data_row) else {
            self.notify_error("selected row is outside loaded data");
            return;
        };
        let pk_columns = properties
            .columns
            .iter()
            .filter(|column| column.primary_key)
            .map(|column| column.name.clone())
            .collect::<Vec<_>>();
        if pk_columns.is_empty() {
            self.notify_error("row delete requires a primary key");
            return;
        }
        let Some(pk_values) = row_pk_values(data, row, &pk_columns) else {
            self.notify_error("primary key columns must be visible in loaded data");
            return;
        };
        if pk_values.iter().any(|(_, value)| value == "[NULL]") {
            self.notify_error("cannot delete rows with NULL primary key values");
            return;
        }
        let row_index = data.offset + state.selected_data_row;
        let sql = build_delete_sql(state.connection.driver.as_deref(), &entity.name, &pk_values);
        state.pending_edits.retain(|edit| {
            !(edit.database == entity.database
                && edit.entity == entity.name
                && edit.row_index == row_index)
        });
        state.pending_deletes.retain(|delete| {
            !(delete.database == entity.database
                && delete.entity == entity.name
                && delete.pk_values == pk_values)
        });
        state.pending_deletes.push(PendingTableDelete {
            database: entity.database,
            entity: entity.name,
            row_index,
            pk_values,
            sql,
        });
        self.notify_success("row delete queued");
    }

    fn remove_pending_edit_for_selected_cell(
        &mut self,
        state: &mut DatabaseViewState,
        whole_row: bool,
    ) {
        let Some(entity) = &state.selected_entity else {
            self.notify_error("no table selected");
            return;
        };
        let Some(data) = &state.selected_table_data else {
            self.notify_error("no table data loaded");
            return;
        };
        let row_index = data.offset + state.selected_data_row;
        let column_index = state.selected_data_column;
        let before_edits = state.pending_edits.len();
        let before_deletes = state.pending_deletes.len();
        state.pending_edits.retain(|edit| {
            if edit.database != entity.database || edit.entity != entity.name {
                return true;
            }
            if whole_row {
                edit.row_index != row_index
            } else {
                edit.row_index != row_index || edit.column_index != column_index
            }
        });
        state.pending_deletes.retain(|delete| {
            if delete.database != entity.database || delete.entity != entity.name {
                return true;
            }
            delete.row_index != row_index
        });

        let removed_edits = before_edits.saturating_sub(state.pending_edits.len());
        let removed_deletes = before_deletes.saturating_sub(state.pending_deletes.len());
        let removed = removed_edits.saturating_add(removed_deletes);
        if removed == 0 {
            self.notify("no pending change selected");
        } else if whole_row {
            self.notify_success(format!("removed {removed} pending row changes"));
        } else if removed_deletes > 0 {
            self.notify_success("pending row delete removed");
        } else {
            self.notify_success("pending cell edit removed");
        }
    }

    async fn apply_pending_table_edits(&mut self, form: &PendingTableEditsForm) {
        if form.changes.is_empty() {
            self.notify("no pending changes to apply");
            return;
        }
        let View::Database(mut state) = std::mem::replace(&mut self.view, View::Connections) else {
            return;
        };
        let mut grouped_queries = Vec::<(String, Vec<String>)>::new();
        for change in &form.changes {
            let database = change.database();
            let sql = change.sql();
            if let Some((_, queries)) = grouped_queries
                .iter_mut()
                .find(|(known_database, _)| known_database == database)
            {
                queries.push(sql.to_string());
            } else {
                grouped_queries.push((database.to_string(), vec![sql.to_string()]));
            }
        }
        let total = grouped_queries
            .iter()
            .map(|(_, queries)| queries.len())
            .sum::<usize>();
        let mut result = Ok(());
        for (database, queries) in &grouped_queries {
            if let Err(error) = execute_queries(&state.connection, database, queries).await {
                result = Err(error);
                break;
            }
        }
        match result {
            Ok(()) => {
                state.pending_edits.clear();
                state.pending_deletes.clear();
                state.pending_inserts.clear();
                self.notify_success(format!("applied {total} table changes"));
                self.refresh_selected_table(state).await;
            }
            Err(error) => {
                self.notify_error(format!("failed to apply table changes: {error}"));
                self.view = View::Database(state);
                self.modal = Some(Modal::PendingTableEdits(form.clone()));
            }
        }
    }

    fn save_database_visibility(&mut self, form: &DatabaseVisibilityForm) {
        let selected = form.selected_databases();
        self.settings
            .set_visible_databases(&form.connection_id, selected.clone());

        if let Err(error) = save_settings(&self.project_path, &self.settings) {
            self.notify_error(format!("failed to save database visibility: {error}"));
            self.modal = Some(Modal::DatabaseVisibility(form.clone()));
            return;
        }

        if let View::Database(state) = &mut self.view {
            if state.connection.id == form.connection_id {
                state.set_visible_databases(selected);
            }
        }
        self.notify_success("database visibility saved");
    }

    fn save_table_columns(&mut self, form: &TableColumnsForm) {
        let View::Database(mut state) = std::mem::replace(&mut self.view, View::Connections) else {
            return;
        };
        if state.selected_entity.is_none() {
            self.notify_error("no table selected");
            self.view = View::Database(state);
            return;
        }

        state.column_order = form.column_order();
        state.hidden_columns = form.hidden_columns();
        state.table_columns_changed = table_columns_changed(&state);
        state.selected_data_column = first_visible_column_index(&state).unwrap_or(0);
        state.data_column_offset = 0;

        self.persist_table_settings(&state);
        self.view = View::Database(state);
    }

    fn save_connection_from_form(&mut self, form: &NewConnectionForm) {
        if form.name.trim().is_empty() {
            self.notify("connection name is required");
            self.modal = Some(Modal::NewConnection(form.clone()));
            return;
        }

        let connection = form.to_connection();
        if form.is_editing() {
            self.update_connection_from_form(form, connection);
        } else {
            self.create_connection_from_form(form, connection);
        }
    }

    fn create_connection_from_form(&mut self, form: &NewConnectionForm, connection: Connection) {
        self.connections.push(connection.clone());
        self.connection_list_state
            .select(Some(self.connections.len() - 1));

        match save_connections(&self.project_path, &self.connections) {
            Ok(()) => {
                self.view = View::Connections;
                self.notify(format!("connection `{}` saved", connection.name));
            }
            Err(error) => {
                self.connections.pop();
                self.normalize_connection_selection();
                self.notify(format!("failed to save connection: {error}"));
                self.modal = Some(Modal::NewConnection(form.clone()));
            }
        }
    }

    fn update_connection_from_form(&mut self, form: &NewConnectionForm, connection: Connection) {
        let Some(index) = self
            .connections
            .iter()
            .position(|existing| existing.id == connection.id)
        else {
            self.notify("connection was not found for editing");
            self.modal = Some(Modal::NewConnection(form.clone()));
            return;
        };

        let previous = std::mem::replace(&mut self.connections[index], connection.clone());
        self.connection_list_state.select(Some(index));

        match save_connections(&self.project_path, &self.connections) {
            Ok(()) => self.notify(format!("connection `{}` updated", connection.name)),
            Err(error) => {
                self.connections[index] = previous;
                self.notify(format!("failed to update connection: {error}"));
                self.modal = Some(Modal::NewConnection(form.clone()));
            }
        }
    }

    fn handle_help_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Esc | KeyCode::Enter => {
                self.show_help = false
            }
            KeyCode::Char('Q') => self.should_quit = true,
            _ => {}
        }
    }

    fn select_next_connection(&mut self) {
        if self.connections.is_empty() {
            self.connection_list_state.select(None);
            return;
        }

        let next = self
            .connection_list_state
            .selected()
            .map(|selected| (selected + 1) % self.connections.len())
            .unwrap_or(0);
        self.connection_list_state.select(Some(next));
    }

    fn select_previous_connection(&mut self) {
        if self.connections.is_empty() {
            self.connection_list_state.select(None);
            return;
        }

        let previous = self
            .connection_list_state
            .selected()
            .map(|selected| {
                if selected == 0 {
                    self.connections.len() - 1
                } else {
                    selected - 1
                }
            })
            .unwrap_or(0);
        self.connection_list_state.select(Some(previous));
    }

    fn refresh_connections(&mut self) {
        let selected_id = self
            .selected_connection()
            .map(|connection| connection.id.clone());
        match load_connections(&self.project_path) {
            Ok(connections) => {
                self.connections = connections;
                let selected = selected_id
                    .and_then(|id| {
                        self.connections
                            .iter()
                            .position(|connection| connection.id == id)
                    })
                    .or_else(|| (!self.connections.is_empty()).then_some(0));
                self.connection_list_state.select(selected);
                self.notify_success("connections refreshed");
            }
            Err(error) => self.notify_error(format!("failed to refresh connections: {error}")),
        }
    }

    fn confirm_delete_selected_connection(&mut self) {
        match self.selected_connection() {
            Some(connection) => {
                self.modal = Some(Modal::ConfirmDelete {
                    connection_id: connection.id.clone(),
                    connection_name: connection.name.clone(),
                });
            }
            None => self.notify("no connection selected to delete"),
        }
    }

    fn edit_selected_connection(&mut self) {
        match self.selected_connection() {
            Some(connection) => {
                self.modal = Some(Modal::NewConnection(NewConnectionForm::from_connection(
                    connection,
                )));
            }
            None => self.notify("no connection selected to edit"),
        }
    }

    fn show_selected_connection_info(&mut self) {
        match self.selected_connection() {
            Some(connection) => {
                self.modal = Some(Modal::ConnectionInfo {
                    connection: connection.clone(),
                });
            }
            None => self.notify("no connection selected to show info"),
        }
    }

    fn delete_connection(&mut self, connection_id: &str, connection_name: &str) {
        let Some(index) = self
            .connections
            .iter()
            .position(|connection| connection.id == connection_id)
        else {
            self.notify(format!("connection `{connection_name}` was not found"));
            self.normalize_connection_selection();
            return;
        };

        let removed = self.connections.remove(index);
        self.normalize_connection_selection();

        match save_connections(&self.project_path, &self.connections) {
            Ok(()) => self.notify(format!("connection `{}` deleted", removed.name)),
            Err(error) => {
                self.connections.insert(index, removed);
                self.connection_list_state.select(Some(index));
                self.notify(format!("failed to delete connection: {error}"));
            }
        }
    }

    async fn open_selected_connection(&mut self) {
        let Some(connection) = self.selected_connection().cloned() else {
            self.notify("no connection selected to connect");
            return;
        };

        match self.initial_visible_databases(&connection).await {
            Ok(databases) => {
                let mut state = DatabaseViewState::new(connection.clone(), databases);
                let navigation = self.settings.navigation(&connection.id);
                state.apply_navigation_settings(&navigation);
                self.load_expanded_database_entities(&mut state).await;
                state.apply_navigation_settings(&navigation);
                state.clamp_selected_row();
                self.view = View::Database(state);
                self.notify_success(format!("connected to `{}`", connection.name));
            }
            Err(error) => self.notify_error(format!(
                "failed to open connection `{}`: {error}",
                connection.name
            )),
        }
    }

    async fn initial_visible_databases(
        &self,
        connection: &Connection,
    ) -> Result<Vec<String>, String> {
        let all_databases = list_databases(connection).await?;
        let configured = self.settings.visible_databases(&connection.id);
        if !configured.is_empty() {
            let visible = configured
                .iter()
                .filter(|database| all_databases.iter().any(|name| name == *database))
                .cloned()
                .collect::<Vec<_>>();
            if !visible.is_empty() {
                return Ok(visible);
            }
        }

        if all_databases.len() == 1 {
            return Ok(all_databases);
        }

        if let Some(database) = connection
            .database
            .as_ref()
            .filter(|database| !database.is_empty())
        {
            return Ok(vec![database.clone()]);
        }

        Ok(all_databases.into_iter().take(1).collect())
    }

    async fn open_database_visibility(&mut self, state: DatabaseViewState) {
        let all_databases = match list_databases(&state.connection).await {
            Ok(databases) => databases,
            Err(error) => {
                self.notify_error(format!("failed to load databases: {error}"));
                self.view = View::Database(state);
                return;
            }
        };
        let visible = state
            .databases
            .iter()
            .map(|database| database.name.clone())
            .collect::<Vec<_>>();

        self.view = View::Database(state.clone());
        self.modal = Some(Modal::DatabaseVisibility(DatabaseVisibilityForm::new(
            state.connection.id,
            all_databases,
            &visible,
        )));
    }

    async fn load_expanded_database_entities(&mut self, state: &mut DatabaseViewState) {
        for index in 0..state.databases.len() {
            if !state.databases[index].expanded || state.databases[index].entities.is_some() {
                continue;
            }

            let database_name = state.databases[index].name.clone();
            match list_entities(&state.connection, &database_name).await {
                Ok(entities) => state.databases[index].entities = Some(entities),
                Err(error) => {
                    self.notify_error(format!("failed to load database entities: {error}"));
                }
            }
        }
    }

    fn persist_database_navigation(&mut self, state: &DatabaseViewState) {
        self.settings
            .set_navigation(&state.connection.id, state.navigation_settings());
        if let Err(error) = save_settings(&self.project_path, &self.settings) {
            self.notify_error(format!("failed to save database navigation: {error}"));
        }
    }

    fn apply_saved_table_columns(&self, state: &mut DatabaseViewState) {
        let Some(entity) = &state.selected_entity else {
            return;
        };
        let Some(data) = &state.selected_table_data else {
            return;
        };
        let settings =
            self.settings
                .table_settings(&state.connection.id, &entity.database, &entity.name);
        state.column_order = normalize_column_order(settings.column_order, &data.columns);
        state.hidden_columns = settings
            .hidden_columns
            .into_iter()
            .filter(|column| data.columns.iter().any(|known| known == column))
            .collect();
        state.table_filter = settings.filter;
        state.table_sort = settings.sort;
        state.table_columns_changed = table_columns_changed(state);
        state.selected_data_column = first_visible_column_index(state).unwrap_or(0);
        state.data_column_offset = 0;
    }

    fn apply_saved_table_query(&self, state: &mut DatabaseViewState) {
        let Some(entity) = &state.selected_entity else {
            return;
        };
        let settings =
            self.settings
                .table_settings(&state.connection.id, &entity.database, &entity.name);
        state.table_filter = settings.filter;
        state.table_sort = settings.sort;
    }

    fn persist_table_settings(&mut self, state: &DatabaseViewState) {
        let Some(entity) = &state.selected_entity else {
            return;
        };
        let settings = if table_settings_changed(state) {
            TableSettings {
                column_order: state.column_order.clone(),
                hidden_columns: state.hidden_columns.clone(),
                filter: state.table_filter.clone(),
                sort: state.table_sort.clone(),
            }
        } else {
            TableSettings::default()
        };
        self.settings.set_table_settings(
            &state.connection.id,
            &entity.database,
            &entity.name,
            settings,
        );
        if let Err(error) = save_settings(&self.project_path, &self.settings) {
            self.notify_error(format!("failed to save table settings: {error}"));
        }
    }

    fn start_table_data_load(
        &mut self,
        state: &mut DatabaseViewState,
        database: String,
        entity: crate::db::DatabaseEntity,
        columns: Vec<TableColumn>,
        limit: usize,
        offset: usize,
        reset_cursor: bool,
    ) {
        let connection = state.connection.clone();
        let filter = state.table_filter.clone();
        let sort = state.table_sort.clone();
        state.is_loading_table_data = true;
        state.table_loading_frame = 0;
        state.selected_table_data = None;
        if reset_cursor {
            state.selected_data_row = 0;
            state.selected_data_column = 0;
            state.data_row_offset = 0;
            state.data_column_offset = 0;
        }

        let target = PendingTableDataTarget {
            connection_id: connection.id.clone(),
            database: database.clone(),
            entity: entity.name.clone(),
            reset_cursor,
        };
        let handle = tokio::spawn(async move {
            table_data(
                &connection,
                &database,
                &entity,
                &columns,
                limit,
                offset,
                &filter,
                &sort,
            )
            .await
        });
        self.pending_table_data = Some(PendingTableData { target, handle });
    }

    fn apply_table_data_result(
        &mut self,
        target: PendingTableDataTarget,
        result: Result<TableData, String>,
    ) {
        match &mut self.view {
            View::Database(state)
                if state.connection.id == target.connection_id
                    && state.selected_entity.as_ref().is_some_and(|entity| {
                        entity.database == target.database && entity.name == target.entity
                    }) =>
            {
                state.is_loading_table_data = false;
                state.table_loading_frame = 0;
                match result {
                    Ok(data) => {
                        state.selected_table_data = Some(data);
                        if target.reset_cursor {
                            state.selected_data_row = 0;
                            state.selected_data_column = 0;
                        } else {
                            state.selected_data_row = state.selected_data_row.min(
                                state
                                    .selected_table_data
                                    .as_ref()
                                    .map_or(0, |data| data.rows.len().saturating_sub(1)),
                            );
                        }
                        state.data_row_offset = 0;
                        state.data_column_offset = 0;
                    }
                    Err(error) => {
                        state.selected_table_data = None;
                        self.notify_error(format!("failed to load table data: {error}"));
                    }
                }
            }
            _ => {}
        }
    }

    fn move_data_cursor_half_page(&self, state: &mut DatabaseViewState, down: bool) {
        let step = (state.data_visible_row_count / 2).max(1);
        if down {
            if let Some(data) = &state.selected_table_data {
                state.selected_data_row =
                    (state.selected_data_row + step).min(data.rows.len().saturating_sub(1));
            }
        } else {
            state.selected_data_row = state.selected_data_row.saturating_sub(step);
        }
    }

    fn move_data_cursor_full_page(&self, state: &mut DatabaseViewState, down: bool) {
        let step = state.data_visible_row_count.max(1);
        if down {
            if let Some(data) = &state.selected_table_data {
                state.selected_data_row =
                    (state.selected_data_row + step).min(data.rows.len().saturating_sub(1));
            }
        } else {
            state.selected_data_row = state.selected_data_row.saturating_sub(step);
        }
    }

    async fn refresh_database_view(&mut self, mut state: DatabaseViewState) {
        if state.selected_entity.is_some() {
            self.refresh_selected_table(state).await;
            return;
        }

        for database in &mut state.databases {
            if database.expanded {
                database.entities = None;
            }
        }
        self.load_expanded_database_entities(&mut state).await;
        self.notify_success("database view refreshed");
        self.view = View::Database(state);
    }

    async fn refresh_selected_table(&mut self, mut state: DatabaseViewState) {
        let Some(entity) = state.selected_entity.clone() else {
            self.view = View::Database(state);
            return;
        };
        let db_entity = crate::db::DatabaseEntity {
            name: entity.name.clone(),
            kind: entity.kind,
        };
        let limit = state
            .selected_table_data
            .as_ref()
            .map(|data| data.limit)
            .unwrap_or(100);
        let offset = state
            .selected_table_data
            .as_ref()
            .map(|data| data.offset)
            .unwrap_or(0);

        match table_properties(&state.connection, &entity.database, &db_entity).await {
            Ok(properties) => {
                let columns = properties.columns.clone();
                state.selected_table_properties = Some(properties);
                state.table_count = None;
                self.start_table_data_load(
                    &mut state,
                    entity.database.clone(),
                    db_entity,
                    columns,
                    limit,
                    offset,
                    false,
                );
                self.notify_success("table refresh started");
            }
            Err(error) => self.notify_error(format!("failed to refresh table properties: {error}")),
        }

        self.view = View::Database(state);
    }

    async fn load_selected_table_page(
        &mut self,
        mut state: DatabaseViewState,
        request: PageRequest,
    ) {
        let Some(entity) = state.selected_entity.clone() else {
            self.notify_error("no table selected");
            self.view = View::Database(state);
            return;
        };
        let Some(properties) = state.selected_table_properties.clone() else {
            self.notify_error("table properties are not loaded");
            self.view = View::Database(state);
            return;
        };

        let current_limit = state
            .selected_table_data
            .as_ref()
            .map(|data| data.limit)
            .unwrap_or(100)
            .max(1);
        let current_offset = state
            .selected_table_data
            .as_ref()
            .map(|data| data.offset)
            .unwrap_or(0);
        let (limit, mut offset) = match request {
            PageRequest::Next => (current_limit, current_offset.saturating_add(current_limit)),
            PageRequest::Previous => (current_limit, current_offset.saturating_sub(current_limit)),
            PageRequest::Limit(limit) => (limit, current_offset),
        };
        if let Some(count) = state.table_count {
            offset = clamp_page_offset(offset, limit, count);
        }

        let db_entity = crate::db::DatabaseEntity {
            name: entity.name.clone(),
            kind: entity.kind,
        };
        self.start_table_data_load(
            &mut state,
            entity.database,
            db_entity,
            properties.columns,
            limit,
            offset,
            true,
        );
        self.view = View::Database(state);
    }

    async fn count_selected_table(&mut self, mut state: DatabaseViewState) {
        let Some(entity) = state.selected_entity.clone() else {
            self.notify_error("no table selected");
            self.view = View::Database(state);
            return;
        };
        let db_entity = crate::db::DatabaseEntity {
            name: entity.name.clone(),
            kind: entity.kind,
        };
        match table_count(
            &state.connection,
            &entity.database,
            &db_entity,
            &state.table_filter,
        )
        .await
        {
            Ok(count) => state.table_count = Some(count),
            Err(error) => self.notify_error(format!("failed to count table rows: {error}")),
        }
        self.view = View::Database(state);
    }

    fn open_selected_cell_details(&mut self, state: DatabaseViewState) {
        let Some(data) = &state.selected_table_data else {
            self.notify_error("no table data loaded");
            self.view = View::Database(state);
            return;
        };
        let Some(field_name) = data.columns.get(state.selected_data_column).cloned() else {
            self.notify_error("no cell selected");
            self.view = View::Database(state);
            return;
        };
        let Some(value) = data
            .rows
            .get(state.selected_data_row)
            .and_then(|row| row.get(state.selected_data_column))
            .cloned()
        else {
            self.notify_error("selected cell is outside loaded data");
            self.view = View::Database(state);
            return;
        };
        let data_type = state
            .selected_table_properties
            .as_ref()
            .and_then(|properties| {
                properties
                    .columns
                    .iter()
                    .find(|column| column.name == field_name)
                    .map(|column| column.data_type.clone())
            })
            .unwrap_or_else(|| "unknown".to_string());

        self.view = View::Database(state);
        self.modal = Some(Modal::CellDetails {
            field_name,
            data_type,
            value: display_cell_value(&value),
            scroll_x: 0,
            scroll_y: 0,
            json_mode: false,
        });
    }

    fn open_cell_edit_modal(&mut self, state: DatabaseViewState) {
        let Some(entity) = state.selected_entity.clone() else {
            self.notify_error("no table selected");
            self.view = View::Database(state);
            return;
        };
        if entity.kind != crate::db::DatabaseEntityKind::Table {
            self.notify_error("only tables can be edited");
            self.view = View::Database(state);
            return;
        }
        let Some(data) = &state.selected_table_data else {
            self.notify_error("no table data loaded");
            self.view = View::Database(state);
            return;
        };
        let Some(properties) = &state.selected_table_properties else {
            self.notify_error("table properties are not loaded");
            self.view = View::Database(state);
            return;
        };
        let Some(field_name) = data.columns.get(state.selected_data_column).cloned() else {
            self.notify_error("no cell selected");
            self.view = View::Database(state);
            return;
        };
        let Some(row) = data.rows.get(state.selected_data_row) else {
            self.notify_error("selected row is outside loaded data");
            self.view = View::Database(state);
            return;
        };
        let row_index = data.offset + state.selected_data_row;
        if state.pending_deletes.iter().any(|delete| {
            delete.database == entity.database
                && delete.entity == entity.name
                && delete.row_index == row_index
        }) {
            self.notify_error("row is marked for deletion");
            self.view = View::Database(state);
            return;
        }
        let pk_columns = properties
            .columns
            .iter()
            .filter(|column| column.primary_key)
            .map(|column| column.name.clone())
            .collect::<Vec<_>>();
        if pk_columns.is_empty() {
            self.notify_error("table edit requires a primary key");
            self.view = View::Database(state);
            return;
        }
        let Some(pk_values) = row_pk_values(data, row, &pk_columns) else {
            self.notify_error("primary key columns must be visible in loaded data");
            self.view = View::Database(state);
            return;
        };
        if pk_values.iter().any(|(_, value)| value == "[NULL]") {
            self.notify_error("cannot edit rows with NULL primary key values");
            self.view = View::Database(state);
            return;
        }
        let original_row_value = row
            .get(state.selected_data_column)
            .cloned()
            .unwrap_or_default();
        let original_value = (original_row_value != "[NULL]").then(|| original_row_value.clone());
        let pending_edit = state.pending_edits.iter().find(|edit| {
            edit.database == entity.database
                && edit.entity == entity.name
                && edit.row_index == row_index
                && edit.column_index == state.selected_data_column
        });
        let value = pending_edit
            .and_then(|edit| edit.new_value.clone())
            .unwrap_or_else(|| original_row_value.clone());
        let null_value = pending_edit.is_some_and(|edit| edit.new_value.is_none());
        let data_type = properties
            .columns
            .iter()
            .find(|column| column.name == field_name)
            .map(|column| column.data_type.clone())
            .unwrap_or_else(|| "unknown".to_string());
        let cursor = value.len();
        let column_index = state.selected_data_column;

        self.view = View::Database(state);
        self.modal = Some(Modal::CellEdit(CellEditForm {
            database: entity.database,
            entity: entity.name,
            field_name,
            data_type,
            original_value,
            value,
            cursor,
            null_value,
            row_index,
            column_index,
            pk_values,
        }));
    }

    fn open_pending_table_edits_modal(&mut self, state: DatabaseViewState) {
        let changes = pending_table_changes(&state);
        if changes.is_empty() {
            self.notify("no pending table changes");
            self.view = View::Database(state);
            return;
        }
        let form = PendingTableEditsForm::new(changes);
        self.view = View::Database(state);
        self.modal = Some(Modal::PendingTableEdits(form));
    }

    fn open_new_row_modal(&mut self, state: DatabaseViewState) {
        let Some(entity) = state.selected_entity.clone() else {
            self.notify_error("no table selected");
            self.view = View::Database(state);
            return;
        };
        if entity.kind != crate::db::DatabaseEntityKind::Table {
            self.notify_error("only tables can be inserted into");
            self.view = View::Database(state);
            return;
        }
        let Some(properties) = &state.selected_table_properties else {
            self.notify_error("table properties are not loaded");
            self.view = View::Database(state);
            return;
        };
        let fields = properties
            .columns
            .iter()
            .map(|column| NewRowField {
                name: column.name.clone(),
                data_type: column.data_type.clone(),
                nullable: column.nullable,
                value: String::new(),
                cursor: 0,
                null_value: column.nullable,
            })
            .collect::<Vec<_>>();
        if fields.is_empty() {
            self.notify_error("table has no columns");
            self.view = View::Database(state);
            return;
        }

        self.view = View::Database(state);
        self.modal = Some(Modal::NewRow(NewRowForm {
            database: entity.database,
            entity: entity.name,
            fields,
            selected: 0,
            action_menu_open: false,
        }));
    }

    fn open_duplicate_row_modal(&mut self, state: DatabaseViewState) {
        let row = match self.yanked_row_from_selected(&state) {
            Ok(row) => row,
            Err(error) => {
                self.notify_error(error.replace("yanked", "duplicated"));
                self.view = View::Database(state);
                return;
            }
        };

        if row.fields.is_empty() {
            self.notify_error("table has no columns");
            self.view = View::Database(state);
            return;
        }

        self.view = View::Database(state);
        self.modal = Some(Modal::NewRow(NewRowForm {
            database: row.database,
            entity: row.entity,
            fields: row.fields,
            selected: 0,
            action_menu_open: false,
        }));
    }

    fn paste_yanked_table_row(&mut self, state: DatabaseViewState) {
        let Some(row) = self.yanked_table_row.clone() else {
            self.notify_error("no yanked row");
            self.view = View::Database(state);
            return;
        };
        let Some(entity) = &state.selected_entity else {
            self.notify_error("no table selected");
            self.view = View::Database(state);
            return;
        };
        if row.database != entity.database || row.entity != entity.name {
            self.notify_error("yanked row belongs to another table");
            self.view = View::Database(state);
            return;
        }

        self.view = View::Database(state);
        self.queue_new_row(&NewRowForm {
            database: row.database,
            entity: row.entity,
            fields: row.fields,
            selected: 0,
            action_menu_open: false,
        });
    }

    fn yanked_row_from_selected(
        &self,
        state: &DatabaseViewState,
    ) -> Result<YankedTableRow, String> {
        let Some(entity) = state.selected_entity.clone() else {
            return Err("no table selected".to_string());
        };
        if entity.kind != crate::db::DatabaseEntityKind::Table {
            return Err("only table rows can be yanked".to_string());
        }
        let Some(properties) = &state.selected_table_properties else {
            return Err("table properties are not loaded".to_string());
        };
        let Some(data) = &state.selected_table_data else {
            return Err("no table data loaded".to_string());
        };
        let Some(row) = data.rows.get(state.selected_data_row) else {
            return Err("selected row is outside loaded data".to_string());
        };

        let row_index = data.offset + state.selected_data_row;
        let fields = properties
            .columns
            .iter()
            .map(|column| {
                let source_value = data
                    .columns
                    .iter()
                    .position(|name| name == &column.name)
                    .and_then(|column_index| {
                        state
                            .pending_edits
                            .iter()
                            .find(|edit| {
                                edit.database == entity.database
                                    && edit.entity == entity.name
                                    && edit.row_index == row_index
                                    && edit.column_index == column_index
                            })
                            .map(|edit| {
                                edit.new_value
                                    .clone()
                                    .unwrap_or_else(|| "[NULL]".to_string())
                            })
                            .or_else(|| row.get(column_index).cloned())
                    });
                let null_value = column.nullable && source_value.as_deref() == Some("[NULL]");
                let value = source_value
                    .filter(|value| value != "[NULL]")
                    .unwrap_or_default();
                let cursor = value.len();

                NewRowField {
                    name: column.name.clone(),
                    data_type: column.data_type.clone(),
                    nullable: column.nullable,
                    value,
                    cursor,
                    null_value,
                }
            })
            .collect::<Vec<_>>();

        Ok(YankedTableRow {
            database: entity.database,
            entity: entity.name,
            fields,
        })
    }

    fn open_table_columns_modal(&mut self, state: DatabaseViewState) {
        let Some(data) = &state.selected_table_data else {
            self.notify_error("no table data loaded");
            self.view = View::Database(state);
            return;
        };
        let columns = ordered_column_names(&state, &data.columns);
        let form = TableColumnsForm::new(columns, &state.hidden_columns);
        self.view = View::Database(state);
        self.modal = Some(Modal::TableColumns(form));
    }

    fn reset_table_columns(&mut self, mut state: DatabaseViewState) {
        if state.selected_entity.is_none() {
            self.notify_error("no table selected");
            self.view = View::Database(state);
            return;
        }
        state.column_order.clear();
        state.hidden_columns.clear();
        state.table_columns_changed = false;
        state.selected_data_column = first_visible_column_index(&state).unwrap_or(0);
        state.data_column_offset = 0;
        self.persist_table_settings(&state);
        self.view = View::Database(state);
    }

    fn open_table_query_modal(&mut self, state: DatabaseViewState) {
        let columns = state
            .selected_table_data
            .as_ref()
            .map(|data| data.columns.clone())
            .unwrap_or_default();
        let form = TableQueryForm::new(
            state.table_filter.clone(),
            state.table_sort.clone(),
            columns,
        );
        self.view = View::Database(state);
        self.modal = Some(Modal::TableQuery(form));
    }

    fn open_cell_filter_modal(&mut self, state: DatabaseViewState, include_cell_value: bool) {
        let Some(data) = &state.selected_table_data else {
            self.notify_error("no table data loaded");
            self.view = View::Database(state);
            return;
        };
        let Some(column_name) = data.columns.get(state.selected_data_column).cloned() else {
            self.notify_error("no cell selected");
            self.view = View::Database(state);
            return;
        };

        let filter = if include_cell_value {
            selected_cell_filter(&state, data, &column_name)
        } else {
            format!("{column_name} = ''")
        };
        let filter_cursor = if filter.ends_with('\'') {
            filter.len().saturating_sub(1)
        } else {
            filter.len()
        };
        let mut form = TableQueryForm::new(filter, state.table_sort.clone(), data.columns.clone());
        form.filter_cursor = filter_cursor;

        self.view = View::Database(state);
        self.modal = Some(Modal::TableQuery(form));
    }

    async fn reset_table_query(&mut self, mut state: DatabaseViewState) {
        state.table_filter.clear();
        state.table_sort.clear();
        state.table_count = None;
        self.persist_table_settings(&state);
        let limit = state
            .selected_table_data
            .as_ref()
            .map(|data| data.limit)
            .unwrap_or(100);
        self.load_selected_table_page(state, PageRequest::Limit(limit))
            .await;
    }

    async fn open_selected_database_node(&mut self, mut state: DatabaseViewState, toggle: bool) {
        let Some(selected_row) = state.rows().get(state.selected_row).copied() else {
            self.view = View::Database(state);
            return;
        };

        let database_index = match selected_row {
            crate::database_view::DatabaseRow::Database(index)
            | crate::database_view::DatabaseRow::TablesGroup(index)
            | crate::database_view::DatabaseRow::ViewsGroup(index) => index,
            crate::database_view::DatabaseRow::Table(database_index, entity_index)
            | crate::database_view::DatabaseRow::View(database_index, entity_index) => {
                let selected_entity = state.databases.get(database_index).and_then(|database| {
                    database.entities.as_ref().and_then(|entities| {
                        entities.get(entity_index).map(|entity| SelectedEntity {
                            database: database.name.clone(),
                            name: entity.name.clone(),
                            kind: entity.kind,
                        })
                    })
                });

                if let Some(entity) = selected_entity {
                    let properties_entity = crate::db::DatabaseEntity {
                        name: entity.name.clone(),
                        kind: entity.kind,
                    };
                    state.selected_entity = Some(entity.clone());
                    self.apply_saved_table_query(&mut state);
                    match table_properties(&state.connection, &entity.database, &properties_entity)
                        .await
                    {
                        Ok(properties) => {
                            let columns = properties.columns.clone();
                            state.selected_table_properties = Some(properties);
                            state.table_count = None;
                            self.start_table_data_load(
                                &mut state,
                                entity.database.clone(),
                                properties_entity,
                                columns,
                                100,
                                0,
                                true,
                            );
                        }
                        Err(error) => {
                            state.selected_table_properties = None;
                            state.selected_table_data = None;
                            self.notify_error(format!("failed to load table properties: {error}"));
                        }
                    }
                    state.selected_entity = Some(entity);
                    self.apply_saved_table_columns(&mut state);
                    state.workspace_tab = WorkspaceTab::Data;
                    state.table_properties_tab = TablePropertiesTab::Structure;
                    state.focus = DatabaseFocus::WorkspaceBody;
                    state.reset_filter_and_reveal_entity(database_index, entity_index);
                    self.persist_database_navigation(&state);
                }
                self.view = View::Database(state);
                return;
            }
        };

        let Some(database) = state.databases.get_mut(database_index) else {
            self.view = View::Database(state);
            return;
        };

        if database.entities.is_none() {
            match list_entities(&state.connection, &database.name).await {
                Ok(entities) => database.entities = Some(entities),
                Err(error) => {
                    self.notify_error(format!("failed to load database entities: {error}"));
                    self.view = View::Database(state);
                    return;
                }
            }
        }

        match selected_row {
            DatabaseRow::Database(_) => {
                database.expanded = if toggle { !database.expanded } else { true };
            }
            DatabaseRow::TablesGroup(_) => {
                database.tables_expanded = if toggle {
                    !database.tables_expanded
                } else {
                    true
                };
            }
            DatabaseRow::ViewsGroup(_) => {
                database.views_expanded = if toggle {
                    !database.views_expanded
                } else {
                    true
                };
            }
            DatabaseRow::Table(_, _) | DatabaseRow::View(_, _) => {}
        }
        self.persist_database_navigation(&state);
        self.view = View::Database(state);
    }

    async fn test_selected_connection(&mut self) {
        let Some(connection) = self.selected_connection().cloned() else {
            self.notify("no connection selected to test");
            return;
        };

        match test_connection(&connection).await {
            Ok(()) => {
                self.notify_success(format!("connection `{}` test succeeded", connection.name))
            }
            Err(error) => self.notify_error(format!(
                "connection `{}` test failed: {error}",
                connection.name
            )),
        }
    }

    fn selected_connection(&self) -> Option<&Connection> {
        self.connection_list_state
            .selected()
            .and_then(|selected| self.connections.get(selected))
    }

    fn normalize_connection_selection(&mut self) {
        if self.connections.is_empty() {
            self.connection_list_state.select(None);
            return;
        }

        let selected = self
            .connection_list_state
            .selected()
            .unwrap_or(0)
            .min(self.connections.len() - 1);
        self.connection_list_state.select(Some(selected));
    }

    fn notify(&mut self, message: impl Into<String>) {
        self.notifications.push(message);
    }

    fn notify_error(&mut self, message: impl Into<String>) {
        self.notifications.push_error(message);
    }

    fn notify_success(&mut self, message: impl Into<String>) {
        self.notifications.push_success(message);
    }

    fn open_notifications_history(&mut self) {
        let previous = self.modal.take().map(Box::new);
        let len = self.notifications.history().len();
        self.modal = Some(Modal::NotificationsHistory {
            selected: len.saturating_sub(1),
            details: None,
            previous,
        });
    }

    fn is_notifications_history_key(&self, key: KeyEvent) -> bool {
        key.code == KeyCode::Char('I')
            && !key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT)
    }

    fn current_driver_name(&self) -> Option<&str> {
        match &self.view {
            View::Database(state) => state.connection.driver.as_deref(),
            View::Connections => None,
        }
    }
}

fn clamp_page_offset(offset: usize, limit: usize, count: usize) -> usize {
    if count == 0 {
        0
    } else {
        let limit = limit.max(1);
        let last_page_offset = ((count - 1) / limit) * limit;
        offset.min(last_page_offset)
    }
}

fn display_cell_value(value: &str) -> String {
    if value.is_empty() {
        "[EMPTY]".to_string()
    } else {
        value.to_string()
    }
}

fn cell_edit_changed(form: &CellEditForm) -> bool {
    if form.null_value {
        form.original_value.is_some()
    } else {
        form.original_value.as_deref() != Some(form.value.as_str())
    }
}

fn clamp_char_boundary(value: &str, cursor: usize) -> usize {
    let mut cursor = cursor.min(value.len());
    while cursor > 0 && !value.is_char_boundary(cursor) {
        cursor -= 1;
    }
    cursor
}

fn previous_char_boundary(value: &str, cursor: usize) -> usize {
    let cursor = clamp_char_boundary(value, cursor);
    value[..cursor]
        .char_indices()
        .next_back()
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn next_char_boundary(value: &str, cursor: usize) -> usize {
    let cursor = clamp_char_boundary(value, cursor);
    if cursor >= value.len() {
        return value.len();
    }
    value[cursor..]
        .char_indices()
        .nth(1)
        .map(|(offset, _)| cursor + offset)
        .unwrap_or(value.len())
}

fn row_pk_values(
    data: &TableData,
    row: &[String],
    pk_columns: &[String],
) -> Option<Vec<(String, String)>> {
    pk_columns
        .iter()
        .map(|column| {
            let index = data.columns.iter().position(|known| known == column)?;
            let value = row.get(index)?.clone();
            Some((column.clone(), value))
        })
        .collect()
}

fn pending_table_changes(state: &DatabaseViewState) -> Vec<PendingTableChange> {
    state
        .pending_edits
        .iter()
        .cloned()
        .map(PendingTableChange::Edit)
        .chain(
            state
                .pending_deletes
                .iter()
                .cloned()
                .map(PendingTableChange::Delete),
        )
        .chain(
            state
                .pending_inserts
                .iter()
                .cloned()
                .map(PendingTableChange::Insert),
        )
        .collect()
}

fn apply_pending_table_changes(state: &mut DatabaseViewState, changes: &[PendingTableChange]) {
    state.pending_edits = changes
        .iter()
        .filter_map(|change| match change {
            PendingTableChange::Edit(edit) => Some(edit.clone()),
            PendingTableChange::Delete(_) | PendingTableChange::Insert(_) => None,
        })
        .collect();
    state.pending_deletes = changes
        .iter()
        .filter_map(|change| match change {
            PendingTableChange::Edit(_) => None,
            PendingTableChange::Delete(delete) => Some(delete.clone()),
            PendingTableChange::Insert(_) => None,
        })
        .collect();
    state.pending_inserts = changes
        .iter()
        .filter_map(|change| match change {
            PendingTableChange::Edit(_) | PendingTableChange::Delete(_) => None,
            PendingTableChange::Insert(insert) => Some(insert.clone()),
        })
        .collect();
}

fn selected_cell_filter(state: &DatabaseViewState, data: &TableData, column_name: &str) -> String {
    let row_index = data.offset + state.selected_data_row;
    let value = state
        .pending_edits
        .iter()
        .find(|edit| {
            state.selected_entity.as_ref().is_some_and(|entity| {
                edit.database == entity.database
                    && edit.entity == entity.name
                    && edit.row_index == row_index
                    && edit.column_index == state.selected_data_column
            })
        })
        .map(|edit| {
            edit.new_value
                .clone()
                .unwrap_or_else(|| "[NULL]".to_string())
        })
        .or_else(|| {
            data.rows
                .get(state.selected_data_row)
                .and_then(|row| row.get(state.selected_data_column))
                .cloned()
        })
        .unwrap_or_default();

    if value == "[NULL]" {
        format!("{column_name} IS NULL")
    } else {
        format!("{column_name} = {}", sql_literal(&value))
    }
}

fn collapse_all_database_nodes(state: &mut DatabaseViewState) {
    for database in &mut state.databases {
        database.expanded = false;
        database.tables_expanded = false;
        database.views_expanded = false;
    }
    state.clamp_selected_row();
}

fn build_update_sql(
    driver: Option<&str>,
    table: &str,
    column: &str,
    new_value: Option<&str>,
    pk_values: &[(String, String)],
) -> String {
    let set_value = new_value
        .map(sql_literal)
        .unwrap_or_else(|| "NULL".to_string());
    let where_clause = pk_values
        .iter()
        .map(|(column, value)| {
            format!(
                "{} = {}",
                quote_identifier_for_driver(driver, column),
                sql_literal(value)
            )
        })
        .collect::<Vec<_>>()
        .join(" AND ");
    format!(
        "UPDATE {} SET {} = {} WHERE {}",
        quote_identifier_for_driver(driver, table),
        quote_identifier_for_driver(driver, column),
        set_value,
        where_clause
    )
}

fn build_delete_sql(driver: Option<&str>, table: &str, pk_values: &[(String, String)]) -> String {
    let where_clause = pk_values
        .iter()
        .map(|(column, value)| {
            format!(
                "{} = {}",
                quote_identifier_for_driver(driver, column),
                sql_literal(value)
            )
        })
        .collect::<Vec<_>>()
        .join(" AND ");
    format!(
        "DELETE FROM {} WHERE {}",
        quote_identifier_for_driver(driver, table),
        where_clause
    )
}

fn build_insert_sql(
    driver: Option<&str>,
    table: &str,
    values: &[(String, Option<String>)],
) -> String {
    let columns = values
        .iter()
        .map(|(column, _)| quote_identifier_for_driver(driver, column))
        .collect::<Vec<_>>()
        .join(", ");
    let values = values
        .iter()
        .map(|(_, value)| {
            value
                .as_deref()
                .map(sql_literal)
                .unwrap_or_else(|| "NULL".to_string())
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "INSERT INTO {} ({columns}) VALUES ({values})",
        quote_identifier_for_driver(driver, table),
    )
}

fn quote_identifier_for_driver(driver: Option<&str>, value: &str) -> String {
    match driver {
        Some("mysql" | "mariadb") => format!("`{}`", value.replace('`', "``")),
        _ => format!("\"{}\"", value.replace('"', "\"\"")),
    }
}

fn sql_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn normalize_column_order(order: Vec<String>, columns: &[String]) -> Vec<String> {
    let mut normalized = order
        .into_iter()
        .filter(|column| columns.iter().any(|known| known == column))
        .collect::<Vec<_>>();
    for column in columns {
        if !normalized.iter().any(|known| known == column) {
            normalized.push(column.clone());
        }
    }
    normalized
}

fn ordered_column_names(state: &DatabaseViewState, columns: &[String]) -> Vec<String> {
    if state.column_order.is_empty() {
        columns.to_vec()
    } else {
        normalize_column_order(state.column_order.clone(), columns)
    }
}

fn table_columns_changed(state: &DatabaseViewState) -> bool {
    let Some(data) = &state.selected_table_data else {
        return false;
    };
    !state.hidden_columns.is_empty()
        || (!state.column_order.is_empty() && state.column_order != data.columns)
}

fn table_settings_changed(state: &DatabaseViewState) -> bool {
    table_columns_changed(state) || !state.table_filter.is_empty() || !state.table_sort.is_empty()
}

fn first_visible_column_index(state: &DatabaseViewState) -> Option<usize> {
    let data = state.selected_table_data.as_ref()?;
    ordered_column_names(state, &data.columns)
        .into_iter()
        .filter(|column| !state.hidden_columns.iter().any(|hidden| hidden == column))
        .find_map(|column| data.columns.iter().position(|known| known == &column))
}

fn adjacent_visible_column_index(state: &DatabaseViewState, next: bool) -> Option<usize> {
    let data = state.selected_table_data.as_ref()?;
    let visible = ordered_column_names(state, &data.columns)
        .into_iter()
        .filter(|column| !state.hidden_columns.iter().any(|hidden| hidden == column))
        .filter_map(|column| data.columns.iter().position(|known| known == &column))
        .collect::<Vec<_>>();
    let position = visible
        .iter()
        .position(|column| *column == state.selected_data_column)
        .unwrap_or(0);
    if next {
        visible.get((position + 1).min(visible.len().saturating_sub(1)))
    } else {
        visible.get(position.saturating_sub(1))
    }
    .copied()
}

fn edit_table_query_form(form: &mut TableQueryForm, key: KeyEvent) {
    let (value, cursor) = match form.focus {
        TableQueryFocus::Filter => (&mut form.filter, &mut form.filter_cursor),
        TableQueryFocus::Sort => (&mut form.sort, &mut form.sort_cursor),
    };
    *cursor = (*cursor).min(value.len());

    match key.code {
        KeyCode::Left => *cursor = (*cursor).saturating_sub(1),
        KeyCode::Right => *cursor = (*cursor + 1).min(value.len()),
        KeyCode::Backspace => {
            if *cursor > 0 {
                value.remove(*cursor - 1);
                *cursor -= 1;
            }
        }
        KeyCode::Delete => {
            if *cursor < value.len() {
                value.remove(*cursor);
            }
        }
        KeyCode::Enter if form.focus == TableQueryFocus::Filter => {
            value.insert(*cursor, '\n');
            *cursor += 1;
        }
        KeyCode::Char(char)
            if !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT) =>
        {
            value.insert(*cursor, char);
            *cursor += char.len_utf8();
        }
        _ => {}
    }
}

fn apply_selected_table_query_completion(form: &mut TableQueryForm) {
    let suggestions = table_query_suggestions(form);
    let Some(suggestion) = suggestions.get(form.completion_selected).cloned() else {
        return;
    };
    let (value, cursor) = match form.focus {
        TableQueryFocus::Filter => (&mut form.filter, &mut form.filter_cursor),
        TableQueryFocus::Sort => (&mut form.sort, &mut form.sort_cursor),
    };
    let start = token_start(value, *cursor);
    value.replace_range(start..*cursor, &suggestion);
    *cursor = start + suggestion.len();
    form.completion_open = false;
    form.completion_selected = 0;
}

fn select_next_table_query_completion(form: &mut TableQueryForm) {
    let suggestions = table_query_suggestions(form);
    if suggestions.is_empty() {
        form.completion_open = false;
        form.completion_selected = 0;
        return;
    }
    if !form.completion_open {
        form.completion_open = true;
        form.completion_selected = 0;
        return;
    }
    form.completion_open = true;
    form.completion_selected = if form.completion_selected + 1 >= suggestions.len() {
        0
    } else {
        form.completion_selected + 1
    };
}

fn select_previous_table_query_completion(form: &mut TableQueryForm) {
    let suggestions = table_query_suggestions(form);
    if suggestions.is_empty() {
        form.completion_open = false;
        form.completion_selected = 0;
        return;
    }
    if !form.completion_open {
        form.completion_open = true;
        form.completion_selected = 0;
        return;
    }
    form.completion_open = true;
    form.completion_selected = if form.completion_selected == 0 {
        suggestions.len() - 1
    } else {
        form.completion_selected - 1
    };
}

fn update_table_query_completion(form: &mut TableQueryForm) {
    let suggestions = table_query_suggestions(form);
    form.completion_open = !current_token_for_form(form).is_empty() && !suggestions.is_empty();
    form.completion_selected = form
        .completion_selected
        .min(suggestions.len().saturating_sub(1));
}

fn table_query_suggestions(form: &TableQueryForm) -> Vec<String> {
    let (value, cursor) = match form.focus {
        TableQueryFocus::Filter => (&form.filter, form.filter_cursor),
        TableQueryFocus::Sort => (&form.sort, form.sort_cursor),
    };
    let prefix = current_token(value, cursor).to_lowercase();
    form.columns
        .iter()
        .filter(|column| prefix.is_empty() || column.to_lowercase().starts_with(&prefix))
        .take(6)
        .cloned()
        .collect()
}

fn current_token_for_form(form: &TableQueryForm) -> String {
    let (value, cursor) = match form.focus {
        TableQueryFocus::Filter => (&form.filter, form.filter_cursor),
        TableQueryFocus::Sort => (&form.sort, form.sort_cursor),
    };
    current_token(value, cursor)
}

fn current_token(value: &str, cursor: usize) -> String {
    let cursor = cursor.min(value.len());
    value[token_start(value, cursor)..cursor].to_string()
}

fn token_start(value: &str, cursor: usize) -> usize {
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
