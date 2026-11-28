use std::fs;
use std::path::{Path, PathBuf};

use ai4wardman_domain::base::VersionedDocument;
use ai4wardman_domain::constants::storage::DATA_DIR_NAME;
use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::{AppError, AppResult};

use crate::constants::storage::DATA_DIR_PERMISSIONS;

/// Location of the application data directory and the files inside it.
#[derive(Debug, Clone)]
pub struct AppPaths {
    data_dir: PathBuf,
}

impl AppPaths {
    /// `~/Library/Application Support/AI4WardMan` on macOS,
    /// `%APPDATA%\AI4WardMan` on Windows.
    pub fn resolve() -> AppResult<Self> {
        let base = dirs::data_dir().ok_or_else(|| {
            AppError::new(
                ErrorCode::DataDirUnavailable,
                "cannot determine the OS application data directory",
            )
        })?;
        Ok(Self::from_dir(base.join(DATA_DIR_NAME)))
    }

    pub fn from_dir(data_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn document_path<T: VersionedDocument>(&self) -> PathBuf {
        self.data_dir.join(T::FILE_NAME)
    }

    /// Creates the directory if needed and restricts it to the current account.
    pub fn ensure_data_dir(&self) -> AppResult<()> {
        fs::create_dir_all(&self.data_dir).map_err(|error| {
            AppError::new(
                ErrorCode::DataDirUnavailable,
                format!("cannot create data directory: {error}"),
            )
        })?;
        restrict_permissions(&self.data_dir)
    }
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(DATA_DIR_PERMISSIONS)).map_err(|error| {
        AppError::new(
            ErrorCode::DataDirUnavailable,
            format!("cannot restrict data directory permissions: {error}"),
        )
    })
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> AppResult<()> {
    // Windows: the per-user %APPDATA% ACL already limits access (Phase 7).
    let _ = DATA_DIR_PERMISSIONS;
    Ok(())
}
