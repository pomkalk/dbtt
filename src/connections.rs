use std::{fs, io, path::Path};

use serde::Deserialize;

use crate::{constants::CONNECTIONS_FILE_NAME, error::AppError};

#[derive(Debug, Clone)]
pub struct Connection {
    pub name: String,
    pub driver: Option<String>,
    pub database: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ConnectionsFile {
    #[serde(default)]
    connections: Vec<ConnectionConfig>,
}

#[derive(Debug, Deserialize)]
struct ConnectionConfig {
    name: String,
    #[serde(default)]
    driver: Option<String>,
    #[serde(default)]
    database: Option<String>,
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

    Ok(file.connections.into_iter().map(Connection::from).collect())
}

impl From<ConnectionConfig> for Connection {
    fn from(config: ConnectionConfig) -> Self {
        Self {
            name: config.name,
            driver: config.driver,
            database: config.database,
        }
    }
}
