use std::{collections::BTreeMap, fs, io, path::Path};

use serde::{Deserialize, Serialize};

use crate::{constants::CONNECTIONS_FILE_NAME, error::AppError};

#[derive(Debug, Clone)]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub color: String,
    pub driver: Option<String>,
    pub database: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub connect_timeout_ms: Option<u64>,
    pub use_ssh: bool,
    pub local_forward_port: Option<u16>,
    pub ssh_auth: Option<String>,
    pub ssh_host: Option<String>,
    pub ssh_port: Option<u16>,
    pub ssh_user: Option<String>,
    pub ssh_password: Option<String>,
    pub ssh_private_key_path: Option<String>,
    pub ssh_private_key_passphrase: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ConnectionsFile {
    #[serde(default)]
    connections: ConnectionsConfig,
}

#[derive(Debug, Serialize)]
struct SavedConnectionsFile {
    connections: BTreeMap<String, ConnectionConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ConnectionsConfig {
    List(Vec<ConnectionConfig>),
    Map(BTreeMap<String, ConnectionConfig>),
}

#[derive(Debug, Deserialize, Serialize)]
struct ConnectionConfig {
    #[serde(default = "new_connection_id", skip_serializing)]
    id: String,
    name: String,
    #[serde(default = "default_connection_color")]
    color: String,
    #[serde(default)]
    driver: Option<String>,
    #[serde(default)]
    database: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    connect_timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "is_false")]
    use_ssh: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    local_forward_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssh_auth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssh_host: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssh_port: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssh_user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssh_password: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssh_private_key_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ssh_private_key_passphrase: Option<String>,
}

pub fn load_connections(project_path: &Path) -> Result<Vec<Connection>, AppError> {
    let path = project_path.join(CONNECTIONS_FILE_NAME);
    let content = match fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(AppError::ConnectionConfigRead { path, source }),
    };

    let file = toml::from_str::<ConnectionsFile>(&content)
        .map_err(|source| AppError::ConnectionConfigParse { path, source })?;

    Ok(file.connections.into_connections())
}

pub fn save_connections(project_path: &Path, connections: &[Connection]) -> Result<(), AppError> {
    let path = project_path.join(CONNECTIONS_FILE_NAME);
    let file = SavedConnectionsFile {
        connections: connections
            .iter()
            .cloned()
            .map(|connection| (connection.id.clone(), ConnectionConfig::from(connection)))
            .collect(),
    };
    let content =
        toml::to_string_pretty(&file).map_err(|source| AppError::ConnectionConfigSerialize {
            path: path.clone(),
            source,
        })?;

    fs::write(&path, content).map_err(|source| AppError::ConnectionConfigWrite { path, source })
}

impl From<ConnectionConfig> for Connection {
    fn from(config: ConnectionConfig) -> Self {
        Self {
            id: config.id,
            name: config.name,
            color: config.color,
            driver: config.driver,
            database: config.database,
            host: config.host,
            port: config.port,
            user: config.user,
            password: config.password,
            connect_timeout_ms: config.connect_timeout_ms,
            use_ssh: config.use_ssh,
            local_forward_port: config.local_forward_port,
            ssh_auth: config.ssh_auth,
            ssh_host: config.ssh_host,
            ssh_port: config.ssh_port,
            ssh_user: config.ssh_user,
            ssh_password: config.ssh_password,
            ssh_private_key_path: config.ssh_private_key_path,
            ssh_private_key_passphrase: config.ssh_private_key_passphrase,
        }
    }
}

impl ConnectionsConfig {
    fn into_connections(self) -> Vec<Connection> {
        match self {
            Self::List(connections) => connections.into_iter().map(Connection::from).collect(),
            Self::Map(connections) => connections
                .into_iter()
                .map(|(id, mut connection)| {
                    connection.id = id;
                    Connection::from(connection)
                })
                .collect(),
        }
    }
}

impl Default for ConnectionsConfig {
    fn default() -> Self {
        Self::Map(BTreeMap::new())
    }
}

impl From<Connection> for ConnectionConfig {
    fn from(connection: Connection) -> Self {
        Self {
            id: connection.id,
            name: connection.name,
            color: connection.color,
            driver: connection.driver,
            database: connection.database,
            host: connection.host,
            port: connection.port,
            user: connection.user,
            password: connection.password,
            connect_timeout_ms: connection.connect_timeout_ms,
            use_ssh: connection.use_ssh,
            local_forward_port: connection.local_forward_port,
            ssh_auth: connection.ssh_auth,
            ssh_host: connection.ssh_host,
            ssh_port: connection.ssh_port,
            ssh_user: connection.ssh_user,
            ssh_password: connection.ssh_password,
            ssh_private_key_path: connection.ssh_private_key_path,
            ssh_private_key_passphrase: connection.ssh_private_key_passphrase,
        }
    }
}

fn is_false(value: &bool) -> bool {
    !value
}

pub fn new_connection_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn default_connection_color() -> String {
    "cyan".to_string()
}
