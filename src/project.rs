use std::{
    env,
    path::{Path, PathBuf},
};

use crate::error::AppError;

#[derive(Debug, Clone)]
pub struct ProjectPath {
    path: PathBuf,
}

impl ProjectPath {
    pub fn resolve(project: Option<PathBuf>) -> Result<Self, AppError> {
        let path = match project {
            Some(path) => path,
            None => env::current_dir().map_err(AppError::CurrentDir)?,
        };

        if !path.exists() {
            return Err(AppError::ProjectDirectoryMissing { path });
        }

        if !path.is_dir() {
            return Err(AppError::ProjectPathIsNotDirectory { path });
        }

        let path =
            path.canonicalize()
                .map_err(|source| AppError::ProjectDirectoryCanonicalize {
                    path: path.clone(),
                    source,
                })?;

        Ok(Self { path })
    }

    pub fn as_path(&self) -> &Path {
        &self.path
    }
}
