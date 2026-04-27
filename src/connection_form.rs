use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::{
    connections::Connection,
    connections::new_connection_id,
    file_picker::{FilePickerAction, FilePickerState},
};

#[derive(Debug, Clone)]
pub struct NewConnectionForm {
    pub connection_id: Option<String>,
    pub db_kind: DbKind,
    pub overlay: Option<FormOverlay>,
    pub tab: FormTab,
    pub focus: FormFocus,
    pub name: String,
    pub color: ConnectionColor,
    pub host: String,
    pub port: String,
    pub database: String,
    pub user: String,
    pub password: String,
    pub connect_timeout_ms: String,
    pub sqlite_path: String,
    pub ssh_enabled: bool,
    pub ssh_auth_kind: SshAuthKind,
    pub ssh_host: String,
    pub ssh_port: String,
    pub ssh_user: String,
    pub ssh_password: String,
    pub ssh_private_key_path: String,
    pub ssh_private_key_passphrase: String,
    pub local_forward_port: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DbKind {
    Postgres,
    MySql,
    MariaDb,
    Sqlite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormTab {
    Connection,
    Ssh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormFocus {
    DbKind,
    Name,
    Color,
    Host,
    Port,
    Database,
    User,
    Password,
    ConnectTimeoutMs,
    SqlitePath,
    SshEnabled,
    SshAuthKind,
    SshHost,
    SshPort,
    SshUser,
    SshPassword,
    SshPrivateKeyPath,
    SshPrivateKeyPassphrase,
    LocalForwardPort,
    CancelButton,
    TestButton,
    SaveButton,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormOverlay {
    DbKindDropdown,
    ColorDropdown,
    SshAuthDropdown,
    TextInput {
        focus: FormFocus,
        value: String,
        cursor: usize,
    },
    FilePicker {
        focus: FormFocus,
        picker: FilePickerState,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormAction {
    None,
    Cancel,
    Test,
    Save,
}

pub const DB_KINDS: &[DbKind] = &[
    DbKind::Postgres,
    DbKind::MySql,
    DbKind::MariaDb,
    DbKind::Sqlite,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionColor {
    Cyan,
    Blue,
    Green,
    Yellow,
    Magenta,
    Red,
    White,
    BgCyan,
    BgBlue,
    BgGreen,
    BgYellow,
    BgMagenta,
    BgRed,
    BgWhite,
}

pub const CONNECTION_COLORS: &[ConnectionColor] = &[
    ConnectionColor::Cyan,
    ConnectionColor::Blue,
    ConnectionColor::Green,
    ConnectionColor::Yellow,
    ConnectionColor::Magenta,
    ConnectionColor::Red,
    ConnectionColor::White,
    ConnectionColor::BgCyan,
    ConnectionColor::BgBlue,
    ConnectionColor::BgGreen,
    ConnectionColor::BgYellow,
    ConnectionColor::BgMagenta,
    ConnectionColor::BgRed,
    ConnectionColor::BgWhite,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SshAuthKind {
    PrivateKey,
    Password,
}

pub const SSH_AUTH_KINDS: &[SshAuthKind] = &[SshAuthKind::PrivateKey, SshAuthKind::Password];

impl NewConnectionForm {
    pub fn new() -> Self {
        Self {
            connection_id: None,
            db_kind: DbKind::Postgres,
            overlay: None,
            tab: FormTab::Connection,
            focus: FormFocus::DbKind,
            name: String::new(),
            color: ConnectionColor::Cyan,
            host: "localhost".to_string(),
            port: DbKind::Postgres.default_port().to_string(),
            database: String::new(),
            user: String::new(),
            password: String::new(),
            connect_timeout_ms: "5000".to_string(),
            sqlite_path: String::new(),
            ssh_enabled: false,
            ssh_auth_kind: SshAuthKind::PrivateKey,
            ssh_host: String::new(),
            ssh_port: "22".to_string(),
            ssh_user: String::new(),
            ssh_password: String::new(),
            ssh_private_key_path: String::new(),
            ssh_private_key_passphrase: String::new(),
            local_forward_port: String::new(),
        }
    }

    pub fn from_connection(connection: &Connection) -> Self {
        let db_kind = DbKind::from_config_value(connection.driver.as_deref());
        let ssh_auth_kind = SshAuthKind::from_config_value(connection.ssh_auth.as_deref());

        Self {
            connection_id: Some(connection.id.clone()),
            db_kind,
            overlay: None,
            tab: FormTab::Connection,
            focus: FormFocus::DbKind,
            name: connection.name.clone(),
            color: ConnectionColor::from_config_value(&connection.color),
            host: connection
                .host
                .clone()
                .unwrap_or_else(|| "localhost".to_string()),
            port: connection
                .port
                .unwrap_or_else(|| db_kind.default_port())
                .to_string(),
            database: if db_kind == DbKind::Sqlite {
                String::new()
            } else {
                connection.database.clone().unwrap_or_default()
            },
            user: connection.user.clone().unwrap_or_default(),
            password: connection.password.clone().unwrap_or_default(),
            connect_timeout_ms: connection.connect_timeout_ms.unwrap_or(5000).to_string(),
            sqlite_path: if db_kind == DbKind::Sqlite {
                connection.database.clone().unwrap_or_default()
            } else {
                String::new()
            },
            ssh_enabled: connection.use_ssh,
            ssh_auth_kind,
            ssh_host: connection.ssh_host.clone().unwrap_or_default(),
            ssh_port: connection.ssh_port.unwrap_or(22).to_string(),
            ssh_user: connection.ssh_user.clone().unwrap_or_default(),
            ssh_password: connection.ssh_password.clone().unwrap_or_default(),
            ssh_private_key_path: connection.ssh_private_key_path.clone().unwrap_or_default(),
            ssh_private_key_passphrase: connection
                .ssh_private_key_passphrase
                .clone()
                .unwrap_or_default(),
            local_forward_port: connection
                .local_forward_port
                .map(|port| port.to_string())
                .unwrap_or_default(),
        }
    }

    pub fn is_editing(&self) -> bool {
        self.connection_id.is_some()
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> FormAction {
        if self.overlay.is_some() {
            return self.handle_overlay_key(key);
        }

        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => FormAction::Cancel,
            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => FormAction::Save,
            KeyCode::Char('t') if key.modifiers.contains(KeyModifiers::CONTROL) => FormAction::Test,
            KeyCode::Tab => {
                if key.modifiers.contains(KeyModifiers::SHIFT) {
                    self.previous_focus();
                } else {
                    self.next_focus();
                }
                FormAction::None
            }
            KeyCode::BackTab => {
                self.previous_focus();
                FormAction::None
            }
            KeyCode::Char('1') => {
                self.tab = FormTab::Connection;
                self.focus = self.first_focus_for_tab();
                FormAction::None
            }
            KeyCode::Char('2') => {
                self.tab = FormTab::Ssh;
                self.focus = self.first_focus_for_tab();
                FormAction::None
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.next_focus();
                FormAction::None
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.previous_focus();
                FormAction::None
            }
            KeyCode::Char('h') | KeyCode::Left => {
                self.previous_tab();
                FormAction::None
            }
            KeyCode::Char('l') | KeyCode::Right => {
                self.next_tab();
                FormAction::None
            }
            KeyCode::Enter => self.activate_focused(),
            KeyCode::Char(' ') if self.focus == FormFocus::DbKind => {
                self.overlay = Some(FormOverlay::DbKindDropdown);
                FormAction::None
            }
            KeyCode::Char(' ') if self.focus == FormFocus::Color => {
                self.overlay = Some(FormOverlay::ColorDropdown);
                FormAction::None
            }
            KeyCode::Char(' ') if self.focus == FormFocus::SshAuthKind => {
                self.overlay = Some(FormOverlay::SshAuthDropdown);
                FormAction::None
            }
            KeyCode::Char(' ') if self.focus == FormFocus::SshEnabled => {
                self.ssh_enabled = !self.ssh_enabled;
                FormAction::None
            }
            _ => FormAction::None,
        }
    }

    pub fn to_connection(&self) -> Connection {
        Connection {
            id: self.connection_id.clone().unwrap_or_else(new_connection_id),
            name: self.name.trim().to_string(),
            color: self.color.config_value().to_string(),
            driver: Some(self.db_kind.config_value().to_string()),
            database: match self.db_kind {
                DbKind::Sqlite => Some(self.sqlite_path.trim().to_string()),
                _ => Some(self.database.trim().to_string()),
            },
            host: empty_to_none(&self.host),
            port: self.port.trim().parse().ok(),
            user: empty_to_none(&self.user),
            password: empty_to_none(&self.password),
            connect_timeout_ms: self.connect_timeout_ms.trim().parse().ok(),
            use_ssh: self.ssh_enabled,
            local_forward_port: self
                .ssh_enabled
                .then(|| self.local_forward_port.trim().parse().ok())
                .flatten(),
            ssh_auth: self
                .ssh_enabled
                .then(|| self.ssh_auth_kind.config_value().to_string()),
            ssh_host: self
                .ssh_enabled
                .then(|| empty_to_none(&self.ssh_host))
                .flatten(),
            ssh_port: self
                .ssh_enabled
                .then(|| self.ssh_port.trim().parse().ok())
                .flatten(),
            ssh_user: self
                .ssh_enabled
                .then(|| empty_to_none(&self.ssh_user))
                .flatten(),
            ssh_password: match (self.ssh_enabled, self.ssh_auth_kind) {
                (true, SshAuthKind::Password) => empty_to_none(&self.ssh_password),
                _ => None,
            },
            ssh_private_key_path: match (self.ssh_enabled, self.ssh_auth_kind) {
                (true, SshAuthKind::PrivateKey) => empty_to_none(&self.ssh_private_key_path),
                _ => None,
            },
            ssh_private_key_passphrase: match (self.ssh_enabled, self.ssh_auth_kind) {
                (true, SshAuthKind::PrivateKey) => empty_to_none(&self.ssh_private_key_passphrase),
                _ => None,
            },
        }
    }

    pub fn focused_label(&self) -> &'static str {
        self.focus.label()
    }

    fn handle_overlay_key(&mut self, key: KeyEvent) -> FormAction {
        let Some(overlay) = self.overlay.take() else {
            return FormAction::None;
        };

        match overlay {
            FormOverlay::DbKindDropdown => self.handle_dropdown_key(key),
            FormOverlay::ColorDropdown => self.handle_color_dropdown_key(key),
            FormOverlay::SshAuthDropdown => self.handle_ssh_auth_dropdown_key(key),
            FormOverlay::TextInput {
                focus,
                mut value,
                mut cursor,
            } => {
                match key.code {
                    KeyCode::Esc => {}
                    KeyCode::Enter => self.set_field_value(focus, value),
                    KeyCode::Left => {
                        cursor = cursor.saturating_sub(1);
                        self.overlay = Some(FormOverlay::TextInput {
                            focus,
                            value,
                            cursor,
                        });
                    }
                    KeyCode::Right => {
                        cursor = (cursor + 1).min(value.chars().count());
                        self.overlay = Some(FormOverlay::TextInput {
                            focus,
                            value,
                            cursor,
                        });
                    }
                    KeyCode::Home => {
                        self.overlay = Some(FormOverlay::TextInput {
                            focus,
                            value,
                            cursor: 0,
                        });
                    }
                    KeyCode::End => {
                        cursor = value.chars().count();
                        self.overlay = Some(FormOverlay::TextInput {
                            focus,
                            value,
                            cursor,
                        });
                    }
                    KeyCode::Backspace => {
                        if cursor > 0 {
                            remove_char_at(&mut value, cursor - 1);
                            cursor -= 1;
                        }
                        self.overlay = Some(FormOverlay::TextInput {
                            focus,
                            value,
                            cursor,
                        });
                    }
                    KeyCode::Char(char)
                        if !key.modifiers.contains(KeyModifiers::CONTROL)
                            && !key.modifiers.contains(KeyModifiers::ALT) =>
                    {
                        insert_char_at(&mut value, cursor, char);
                        cursor += 1;
                        self.overlay = Some(FormOverlay::TextInput {
                            focus,
                            value,
                            cursor,
                        });
                    }
                    _ => {
                        self.overlay = Some(FormOverlay::TextInput {
                            focus,
                            value,
                            cursor,
                        })
                    }
                }

                FormAction::None
            }
            FormOverlay::FilePicker { focus, mut picker } => {
                match picker.handle_key(key) {
                    FilePickerAction::None => {
                        self.overlay = Some(FormOverlay::FilePicker { focus, picker });
                    }
                    FilePickerAction::Cancel => {}
                    FilePickerAction::Selected(path) => {
                        self.set_field_value(focus, path.display().to_string());
                    }
                }

                FormAction::None
            }
        }
    }

    fn handle_dropdown_key(&mut self, key: KeyEvent) -> FormAction {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Enter => self.port = self.db_kind.default_port().to_string(),
            KeyCode::Char('j') | KeyCode::Char('l') | KeyCode::Down | KeyCode::Right => {
                self.select_next_db_kind();
                self.overlay = Some(FormOverlay::DbKindDropdown);
            }
            KeyCode::Char('k') | KeyCode::Char('h') | KeyCode::Up | KeyCode::Left => {
                self.select_previous_db_kind();
                self.overlay = Some(FormOverlay::DbKindDropdown);
            }
            _ => self.overlay = Some(FormOverlay::DbKindDropdown),
        }

        FormAction::None
    }

    fn handle_color_dropdown_key(&mut self, key: KeyEvent) -> FormAction {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Enter => {}
            KeyCode::Char('j') | KeyCode::Char('l') | KeyCode::Down | KeyCode::Right => {
                self.select_next_color();
                self.overlay = Some(FormOverlay::ColorDropdown);
            }
            KeyCode::Char('k') | KeyCode::Char('h') | KeyCode::Up | KeyCode::Left => {
                self.select_previous_color();
                self.overlay = Some(FormOverlay::ColorDropdown);
            }
            _ => self.overlay = Some(FormOverlay::ColorDropdown),
        }

        FormAction::None
    }

    fn handle_ssh_auth_dropdown_key(&mut self, key: KeyEvent) -> FormAction {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Enter => {}
            KeyCode::Char('j') | KeyCode::Char('l') | KeyCode::Down | KeyCode::Right => {
                self.select_next_ssh_auth_kind();
                self.overlay = Some(FormOverlay::SshAuthDropdown);
            }
            KeyCode::Char('k') | KeyCode::Char('h') | KeyCode::Up | KeyCode::Left => {
                self.select_previous_ssh_auth_kind();
                self.overlay = Some(FormOverlay::SshAuthDropdown);
            }
            _ => self.overlay = Some(FormOverlay::SshAuthDropdown),
        }

        FormAction::None
    }

    fn activate_focused(&mut self) -> FormAction {
        match self.focus {
            FormFocus::DbKind => {
                self.overlay = Some(FormOverlay::DbKindDropdown);
                FormAction::None
            }
            FormFocus::SshEnabled => {
                self.ssh_enabled = !self.ssh_enabled;
                FormAction::None
            }
            FormFocus::Color => {
                self.overlay = Some(FormOverlay::ColorDropdown);
                FormAction::None
            }
            FormFocus::SshAuthKind => {
                self.overlay = Some(FormOverlay::SshAuthDropdown);
                FormAction::None
            }
            focus @ (FormFocus::SshPrivateKeyPath | FormFocus::SqlitePath) => {
                self.overlay = Some(FormOverlay::FilePicker {
                    focus,
                    picker: FilePickerState::new(self.field_value(focus)),
                });
                FormAction::None
            }
            FormFocus::CancelButton => FormAction::Cancel,
            FormFocus::TestButton => FormAction::Test,
            FormFocus::SaveButton => FormAction::Save,
            focus if focus.is_text_input() => {
                let value = self.field_value(focus).to_string();
                let cursor = value.chars().count();
                self.overlay = Some(FormOverlay::TextInput {
                    focus,
                    value,
                    cursor,
                });
                FormAction::None
            }
            _ => FormAction::None,
        }
    }

    fn next_tab(&mut self) {
        self.tab = match self.tab {
            FormTab::Connection => FormTab::Ssh,
            FormTab::Ssh => FormTab::Connection,
        };
        self.focus = self.first_focus_for_tab();
    }

    fn previous_tab(&mut self) {
        self.next_tab();
    }

    fn next_focus(&mut self) {
        self.focus = self.next_focus_in_direction(1);
    }

    fn previous_focus(&mut self) {
        self.focus = self.next_focus_in_direction(-1);
    }

    fn next_focus_in_direction(&self, direction: isize) -> FormFocus {
        let focuses = self.focuses_for_current_tab();
        let current_index = focuses
            .iter()
            .position(|focus| *focus == self.focus)
            .unwrap_or(0) as isize;
        let next_index = (current_index + direction).rem_euclid(focuses.len() as isize) as usize;
        focuses[next_index]
    }

    fn focuses_for_current_tab(&self) -> Vec<FormFocus> {
        let mut focuses = match self.tab {
            FormTab::Connection => {
                let mut fields = vec![FormFocus::DbKind, FormFocus::Name, FormFocus::Color];
                match self.db_kind {
                    DbKind::Sqlite => fields.push(FormFocus::SqlitePath),
                    DbKind::Postgres | DbKind::MySql | DbKind::MariaDb => fields.extend([
                        FormFocus::Host,
                        FormFocus::Port,
                        FormFocus::Database,
                        FormFocus::User,
                        FormFocus::Password,
                        FormFocus::ConnectTimeoutMs,
                    ]),
                }
                fields
            }
            FormTab::Ssh => vec![
                FormFocus::SshEnabled,
                FormFocus::SshAuthKind,
                FormFocus::SshHost,
                FormFocus::SshPort,
                FormFocus::SshUser,
                FormFocus::LocalForwardPort,
                match self.ssh_auth_kind {
                    SshAuthKind::PrivateKey => FormFocus::SshPrivateKeyPath,
                    SshAuthKind::Password => FormFocus::SshPassword,
                },
            ],
        };
        if self.tab == FormTab::Ssh && self.ssh_auth_kind == SshAuthKind::PrivateKey {
            focuses.push(FormFocus::SshPrivateKeyPassphrase);
        }
        focuses.extend([
            FormFocus::CancelButton,
            FormFocus::TestButton,
            FormFocus::SaveButton,
        ]);
        focuses
    }

    fn first_focus_for_tab(&self) -> FormFocus {
        self.focuses_for_current_tab()
            .first()
            .copied()
            .unwrap_or(FormFocus::CancelButton)
    }

    fn select_next_db_kind(&mut self) {
        self.db_kind = self.db_kind_at_offset(1);
        self.port = self.db_kind.default_port().to_string();
    }

    fn select_previous_db_kind(&mut self) {
        self.db_kind = self.db_kind_at_offset(-1);
        self.port = self.db_kind.default_port().to_string();
    }

    fn select_next_ssh_auth_kind(&mut self) {
        self.ssh_auth_kind = self.ssh_auth_kind_at_offset(1);
    }

    fn select_previous_ssh_auth_kind(&mut self) {
        self.ssh_auth_kind = self.ssh_auth_kind_at_offset(-1);
    }

    fn select_next_color(&mut self) {
        self.color = self.color_at_offset(1);
    }

    fn select_previous_color(&mut self) {
        self.color = self.color_at_offset(-1);
    }

    fn db_kind_at_offset(&self, offset: isize) -> DbKind {
        let current_index = DB_KINDS
            .iter()
            .position(|kind| *kind == self.db_kind)
            .unwrap_or(0) as isize;
        let next_index = (current_index + offset).rem_euclid(DB_KINDS.len() as isize) as usize;
        DB_KINDS[next_index]
    }

    fn ssh_auth_kind_at_offset(&self, offset: isize) -> SshAuthKind {
        let current_index = SSH_AUTH_KINDS
            .iter()
            .position(|kind| *kind == self.ssh_auth_kind)
            .unwrap_or(0) as isize;
        let next_index =
            (current_index + offset).rem_euclid(SSH_AUTH_KINDS.len() as isize) as usize;
        SSH_AUTH_KINDS[next_index]
    }

    fn color_at_offset(&self, offset: isize) -> ConnectionColor {
        let current_index = CONNECTION_COLORS
            .iter()
            .position(|color| *color == self.color)
            .unwrap_or(0) as isize;
        let next_index =
            (current_index + offset).rem_euclid(CONNECTION_COLORS.len() as isize) as usize;
        CONNECTION_COLORS[next_index]
    }

    fn field_value(&self, focus: FormFocus) -> &str {
        match focus {
            FormFocus::Name => &self.name,
            FormFocus::Host => &self.host,
            FormFocus::Port => &self.port,
            FormFocus::Database => &self.database,
            FormFocus::User => &self.user,
            FormFocus::Password => &self.password,
            FormFocus::ConnectTimeoutMs => &self.connect_timeout_ms,
            FormFocus::SqlitePath => &self.sqlite_path,
            FormFocus::SshHost => &self.ssh_host,
            FormFocus::SshPort => &self.ssh_port,
            FormFocus::SshUser => &self.ssh_user,
            FormFocus::SshPassword => &self.ssh_password,
            FormFocus::SshPrivateKeyPath => &self.ssh_private_key_path,
            FormFocus::SshPrivateKeyPassphrase => &self.ssh_private_key_passphrase,
            FormFocus::LocalForwardPort => &self.local_forward_port,
            _ => "",
        }
    }

    fn set_field_value(&mut self, focus: FormFocus, value: String) {
        match focus {
            FormFocus::Name => self.name = value,
            FormFocus::Host => self.host = value,
            FormFocus::Port => self.port = value,
            FormFocus::Database => self.database = value,
            FormFocus::User => self.user = value,
            FormFocus::Password => self.password = value,
            FormFocus::ConnectTimeoutMs => self.connect_timeout_ms = value,
            FormFocus::SqlitePath => self.sqlite_path = value,
            FormFocus::SshHost => self.ssh_host = value,
            FormFocus::SshPort => self.ssh_port = value,
            FormFocus::SshUser => self.ssh_user = value,
            FormFocus::SshPassword => self.ssh_password = value,
            FormFocus::SshPrivateKeyPath => self.ssh_private_key_path = value,
            FormFocus::SshPrivateKeyPassphrase => self.ssh_private_key_passphrase = value,
            FormFocus::LocalForwardPort => self.local_forward_port = value,
            _ => {}
        }
    }
}

impl DbKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Postgres => "PostgreSQL",
            Self::MySql => "MySQL",
            Self::MariaDb => "MariaDB",
            Self::Sqlite => "SQLite",
        }
    }

    pub fn config_value(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::MySql => "mysql",
            Self::MariaDb => "mariadb",
            Self::Sqlite => "sqlite",
        }
    }

    fn from_config_value(value: Option<&str>) -> Self {
        match value {
            Some("mysql") => Self::MySql,
            Some("mariadb") => Self::MariaDb,
            Some("sqlite") => Self::Sqlite,
            Some("postgres" | "postgresql") | None => Self::Postgres,
            Some(_) => Self::Postgres,
        }
    }

    fn default_port(self) -> u16 {
        match self {
            Self::Postgres => 5432,
            Self::MySql | Self::MariaDb => 3306,
            Self::Sqlite => 0,
        }
    }
}

impl SshAuthKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::PrivateKey => "Private key",
            Self::Password => "Password",
        }
    }

    pub fn config_value(self) -> &'static str {
        match self {
            Self::PrivateKey => "private_key",
            Self::Password => "password",
        }
    }

    fn from_config_value(value: Option<&str>) -> Self {
        match value {
            Some("password") => Self::Password,
            Some("private_key") | None => Self::PrivateKey,
            Some(_) => Self::PrivateKey,
        }
    }
}

impl ConnectionColor {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cyan | Self::BgCyan => "Cyan",
            Self::Blue | Self::BgBlue => "Blue",
            Self::Green | Self::BgGreen => "Green",
            Self::Yellow | Self::BgYellow => "Yellow",
            Self::Magenta | Self::BgMagenta => "Magenta",
            Self::Red | Self::BgRed => "Red",
            Self::White | Self::BgWhite => "White",
        }
    }

    pub fn config_value(self) -> &'static str {
        match self {
            Self::Cyan => "cyan",
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Magenta => "magenta",
            Self::Red => "red",
            Self::White => "white",
            Self::BgCyan => "bg_cyan",
            Self::BgBlue => "bg_blue",
            Self::BgGreen => "bg_green",
            Self::BgYellow => "bg_yellow",
            Self::BgMagenta => "bg_magenta",
            Self::BgRed => "bg_red",
            Self::BgWhite => "bg_white",
        }
    }

    pub fn is_background(self) -> bool {
        matches!(
            self,
            Self::BgCyan
                | Self::BgBlue
                | Self::BgGreen
                | Self::BgYellow
                | Self::BgMagenta
                | Self::BgRed
                | Self::BgWhite
        )
    }

    fn from_config_value(value: &str) -> Self {
        match value {
            "blue" => Self::Blue,
            "green" => Self::Green,
            "yellow" => Self::Yellow,
            "magenta" => Self::Magenta,
            "red" => Self::Red,
            "white" => Self::White,
            "bg_blue" => Self::BgBlue,
            "bg_green" => Self::BgGreen,
            "bg_yellow" => Self::BgYellow,
            "bg_magenta" => Self::BgMagenta,
            "bg_red" => Self::BgRed,
            "bg_white" => Self::BgWhite,
            "bg_cyan" => Self::BgCyan,
            "cyan" => Self::Cyan,
            _ => Self::Cyan,
        }
    }
}

impl FormFocus {
    pub fn label(self) -> &'static str {
        match self {
            Self::DbKind => "Database type",
            Self::Name => "Connection name",
            Self::Color => "Color",
            Self::Host => "Host",
            Self::Port => "Port",
            Self::Database => "Database",
            Self::User => "User",
            Self::Password => "Password",
            Self::ConnectTimeoutMs => "Connect timeout ms",
            Self::SqlitePath => "SQLite file path",
            Self::SshEnabled => "Use SSH",
            Self::SshAuthKind => "SSH auth type",
            Self::SshHost => "SSH host",
            Self::SshPort => "SSH port",
            Self::SshUser => "SSH user",
            Self::SshPassword => "SSH password",
            Self::SshPrivateKeyPath => "SSH private key",
            Self::SshPrivateKeyPassphrase => "SSH key passphrase",
            Self::LocalForwardPort => "Local forward port",
            Self::CancelButton => "Cancel",
            Self::TestButton => "Test",
            Self::SaveButton => "Save",
        }
    }

    fn is_text_input(self) -> bool {
        matches!(
            self,
            Self::Name
                | Self::Host
                | Self::Port
                | Self::Database
                | Self::User
                | Self::Password
                | Self::ConnectTimeoutMs
                | Self::SqlitePath
                | Self::SshHost
                | Self::SshPort
                | Self::SshUser
                | Self::SshPassword
                | Self::SshPrivateKeyPath
                | Self::SshPrivateKeyPassphrase
                | Self::LocalForwardPort
        )
    }
}

fn empty_to_none(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn byte_index_at_char(value: &str, char_index: usize) -> usize {
    value
        .char_indices()
        .nth(char_index)
        .map(|(byte_index, _)| byte_index)
        .unwrap_or(value.len())
}

fn insert_char_at(value: &mut String, char_index: usize, char: char) {
    let byte_index = byte_index_at_char(value, char_index);
    value.insert(byte_index, char);
}

fn remove_char_at(value: &mut String, char_index: usize) {
    let start = byte_index_at_char(value, char_index);
    let end = byte_index_at_char(value, char_index + 1);
    value.replace_range(start..end, "");
}
