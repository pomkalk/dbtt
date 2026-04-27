use std::{collections::BTreeMap, fs, io, path::Path};

use serde::{Deserialize, Serialize};

use crate::{constants::SETTINGS_FILE_NAME, error::AppError};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ProjectSettings {
    #[serde(default)]
    pub connections: BTreeMap<String, ConnectionSettings>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ConnectionSettings {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub visible_databases: Vec<String>,
}

impl ProjectSettings {
    pub fn visible_databases(&self, connection_id: &str) -> &[String] {
        self.connections
            .get(connection_id)
            .map(|settings| settings.visible_databases.as_slice())
            .unwrap_or(&[])
    }

    pub fn set_visible_databases(&mut self, connection_id: &str, databases: Vec<String>) {
        self.connections
            .entry(connection_id.to_string())
            .or_default()
            .visible_databases = databases;
    }
}

pub fn load_settings(project_path: &Path) -> Result<ProjectSettings, AppError> {
    let path = project_path.join(SETTINGS_FILE_NAME);
    let content = match fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(ProjectSettings::default());
        }
        Err(source) => return Err(AppError::SettingsRead { path, source }),
    };

    toml::from_str::<ProjectSettings>(&content)
        .map_err(|source| AppError::SettingsParse { path, source })
}

pub fn save_settings(project_path: &Path, settings: &ProjectSettings) -> Result<(), AppError> {
    let path = project_path.join(SETTINGS_FILE_NAME);
    let content =
        toml::to_string_pretty(settings).map_err(|source| AppError::SettingsSerialize {
            path: path.clone(),
            source,
        })?;

    fs::write(&path, content).map_err(|source| AppError::SettingsWrite { path, source })
}
