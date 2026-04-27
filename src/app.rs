use std::path::PathBuf;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::widgets::ListState;

use crate::{
    bindings::{self, Action},
    connection_form::{FormAction, NewConnectionForm},
    connections::{Connection, save_connections},
    db::test_connection,
    notifications::Notifications,
};

#[derive(Debug)]
pub struct App {
    pub project_path: PathBuf,
    pub connections: Vec<Connection>,
    pub connection_list_state: ListState,
    pub view: View,
    pub modal: Option<Modal>,
    pub notifications: Notifications,
    pub show_help: bool,
    should_quit: bool,
}

#[derive(Debug, Clone)]
pub enum View {
    Connections,
    Database { connection_name: String },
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
    NewConnection(NewConnectionForm),
}

impl App {
    pub fn new(project_path: PathBuf, connections: Vec<Connection>) -> Self {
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
            show_help: false,
            should_quit: false,
        }
    }

    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    pub async fn handle_key(&mut self, key: KeyEvent) {
        if self.is_notifications_history_key(key) {
            self.open_notifications_history();
            return;
        }

        if self.show_help {
            self.handle_help_key(key);
            return;
        }

        if let Some(modal) = self.modal.take() {
            self.handle_modal_key(modal, key).await;
            return;
        }

        match self.view {
            View::Connections => {
                self.handle_connections_action(bindings::action_for_key(key))
                    .await
            }
            View::Database { .. } => self.handle_database_key(key),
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
            Action::Connect => self.open_selected_connection(),
            Action::ToggleHelp => self.show_help = true,
            Action::Quit => self.should_quit = true,
            Action::None | Action::Confirm | Action::Cancel => {}
        }
    }

    fn handle_database_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => self.view = View::Connections,
            KeyCode::Char('h') => self.show_help = true,
            KeyCode::Char('Q') => self.should_quit = true,
            _ => self.notify("database view actions are not implemented yet"),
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
            Modal::NewConnection(mut form) => {
                self.handle_new_connection_form_key(&mut form, key).await
            }
        }
    }

    fn handle_info_modal_key(&mut self, connection: Connection, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter => {}
            KeyCode::Char('h') => {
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
            KeyCode::Char('h') | KeyCode::Char('q') | KeyCode::Esc | KeyCode::Enter => {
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

    fn open_selected_connection(&mut self) {
        match self.selected_connection_name() {
            Some(connection_name) => {
                self.view = View::Database {
                    connection_name: connection_name.clone(),
                };
                self.notify(format!("connected to `{connection_name}` placeholder"));
            }
            None => self.notify("no connection selected to connect"),
        }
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

    fn selected_connection_name(&self) -> Option<String> {
        self.selected_connection()
            .map(|connection| connection.name.clone())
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
}
