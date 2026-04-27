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
}

fn display_path(path: &Path) -> String {
    path.display().to_string()
}
