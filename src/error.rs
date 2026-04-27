use std::{
    io,
    path::{Path, PathBuf},
};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("failed to read current directory: {0}")]
    CurrentDir(#[source] io::Error),

    #[error("project directory does not exist: {}", display_path(.path))]
    ProjectDirectoryMissing { path: PathBuf },

    #[error("project path is not a directory: {}", display_path(.path))]
    ProjectPathIsNotDirectory { path: PathBuf },

    #[error("failed to resolve project directory {}: {source}", display_path(.path))]
    ProjectDirectoryCanonicalize {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to read connections config {}: {source}", display_path(.path))]
    ConnectionConfigRead {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to parse connections config {}: {source}", display_path(.path))]
    ConnectionConfigParse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("failed to serialize connections config {}: {source}", display_path(.path))]
    ConnectionConfigSerialize {
        path: PathBuf,
        #[source]
        source: toml::ser::Error,
    },

    #[error("failed to write connections config {}: {source}", display_path(.path))]
    ConnectionConfigWrite {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to read settings config {}: {source}", display_path(.path))]
    SettingsRead {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("failed to parse settings config {}: {source}", display_path(.path))]
    SettingsParse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("failed to serialize settings config {}: {source}", display_path(.path))]
    SettingsSerialize {
        path: PathBuf,
        #[source]
        source: toml::ser::Error,
    },

    #[error("failed to write settings config {}: {source}", display_path(.path))]
    SettingsWrite {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

fn display_path(path: &Path) -> String {
    path.display().to_string()
}
