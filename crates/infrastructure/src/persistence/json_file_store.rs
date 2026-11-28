use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use ai4wardman_application::ports::DocumentRepository;
use ai4wardman_domain::base::VersionedDocument;
use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::{AppError, AppResult};
use serde::Deserialize;

use super::app_paths::AppPaths;
use crate::constants::storage::{DATA_FILE_PERMISSIONS, TEMP_FILE_SUFFIX};

/// Base repository for every versioned JSON document (`workspaces.json`,
/// `tasks.json`, ...). Concrete documents only implement `VersionedDocument`.
///
/// Guarantees (L2 §3.12, §9):
/// - missing file → `Ok(None)`; caller decides whether to use defaults;
/// - corrupt / unsupported file → error, file left untouched for inspection;
/// - never overwrites a corrupt file, even through `save`;
/// - atomic writes (temp file + rename), file mode 0600.
pub struct JsonFileStore<T: VersionedDocument> {
    path: PathBuf,
    lock: Mutex<()>,
    _document: PhantomData<fn() -> T>,
}

/// Reads only the version so that a newer schema is reported as such
/// instead of as a generic parse error.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SchemaProbe {
    schema_version: Option<u32>,
}

impl<T: VersionedDocument> JsonFileStore<T> {
    pub fn new(paths: &AppPaths) -> Self {
        Self::at_path(paths.document_path::<T>())
    }

    pub fn at_path(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            lock: Mutex::new(()),
            _document: PhantomData,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn read_unlocked(&self) -> AppResult<Option<T>> {
        match fs::read(&self.path) {
            Ok(bytes) => Self::decode(&bytes).map(Some),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(io_error("read", error)),
        }
    }

    fn decode(bytes: &[u8]) -> AppResult<T> {
        let probe: SchemaProbe = serde_json::from_slice(bytes).map_err(json_error::<T>)?;
        match probe.schema_version {
            None => return Err(corrupt::<T>("missing schemaVersion")),
            Some(version) if version != T::SCHEMA_VERSION => {
                return Err(AppError::new(
                    ErrorCode::StorageUnsupportedSchema,
                    format!(
                        "{}: schemaVersion {version} is not supported (expected {})",
                        T::FILE_NAME,
                        T::SCHEMA_VERSION
                    ),
                ));
            }
            Some(_) => {}
        }
        let document: T = serde_json::from_slice(bytes).map_err(json_error::<T>)?;
        document
            .validate()
            .map_err(|error| corrupt::<T>(error.detail()))?;
        Ok(document)
    }

    fn write_unlocked(&self, document: &T) -> AppResult<()> {
        // Refuse to replace a file we could not read: it must stay for manual inspection.
        self.read_unlocked()?;
        document.validate()?;

        let mut json = serde_json::to_vec_pretty(document)
            .map_err(|error| AppError::internal(format!("{}: serialize: {error}", T::FILE_NAME)))?;
        json.push(b'\n');

        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|error| io_error("create directory", error))?;
        }
        let temp_path = self.temp_path();
        let mut file = open_private_file(&temp_path).map_err(|error| io_error("create", error))?;
        file.write_all(&json)
            .and_then(|()| file.sync_all())
            .map_err(|error| io_error("write", error))?;
        drop(file);
        fs::rename(&temp_path, &self.path).map_err(|error| io_error("replace", error))
    }

    fn temp_path(&self) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(TEMP_FILE_SUFFIX);
        self.path.with_file_name(name)
    }
}

impl<T: VersionedDocument> DocumentRepository<T> for JsonFileStore<T> {
    fn load(&self) -> AppResult<Option<T>> {
        let _guard = self.guard();
        self.read_unlocked()
    }

    fn save(&self, document: &T) -> AppResult<()> {
        let _guard = self.guard();
        self.write_unlocked(document)
    }

    fn update(&self, mutate: &mut dyn FnMut(&mut T) -> AppResult<()>) -> AppResult<T> {
        let _guard = self.guard();
        let mut document = self.read_unlocked()?.unwrap_or_default();
        mutate(&mut document)?;
        self.write_unlocked(&document)?;
        Ok(document)
    }
}

#[cfg(unix)]
fn open_private_file(path: &Path) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(DATA_FILE_PERMISSIONS)
        .open(path)
}

#[cfg(not(unix))]
fn open_private_file(path: &Path) -> std::io::Result<fs::File> {
    let _ = DATA_FILE_PERMISSIONS;
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
}

fn io_error(operation: &str, error: std::io::Error) -> AppError {
    AppError::new(ErrorCode::StorageIo, format!("{operation} failed: {error}"))
}

fn corrupt<T: VersionedDocument>(reason: &str) -> AppError {
    AppError::new(
        ErrorCode::StorageCorrupt,
        format!("{}: {reason}", T::FILE_NAME),
    )
}

/// Reports position and category only; serde messages can quote file content.
fn json_error<T: VersionedDocument>(error: serde_json::Error) -> AppError {
    corrupt::<T>(&format!(
        "invalid JSON ({:?}) at line {} column {}",
        error.classify(),
        error.line(),
        error.column()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ai4wardman_domain::models::AppConfig;

    fn store() -> (tempfile::TempDir, JsonFileStore<AppConfig>) {
        let dir = tempfile::tempdir().unwrap();
        let store = JsonFileStore::new(&AppPaths::from_dir(dir.path()));
        (dir, store)
    }

    #[test]
    fn missing_file_loads_as_none() {
        let (_dir, store) = store();
        assert_eq!(store.load().unwrap(), None);
    }

    #[test]
    fn save_then_load_round_trips_with_private_permissions() {
        let (_dir, store) = store();
        let mut config = AppConfig::default();
        config.global_settings.allowed_telegram_user_id = Some(42);
        store.save(&config).unwrap();

        assert_eq!(store.load().unwrap(), Some(config));
        assert!(!store.temp_path().exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(store.path()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, DATA_FILE_PERMISSIONS);
        }
    }

    #[test]
    fn update_starts_from_default_and_persists() {
        let (_dir, store) = store();
        let saved = store
            .update(&mut |config: &mut AppConfig| {
                config.global_settings.generate_polling_interval_seconds = 45;
                Ok(())
            })
            .unwrap();
        assert_eq!(saved.global_settings.generate_polling_interval_seconds, 45);
        assert_eq!(store.load().unwrap(), Some(saved));
    }

    #[test]
    fn corrupt_file_is_reported_and_never_overwritten() {
        let (_dir, store) = store();
        fs::write(store.path(), b"{ not json").unwrap();

        assert_eq!(store.load().unwrap_err().code(), ErrorCode::StorageCorrupt);
        assert_eq!(
            store.save(&AppConfig::default()).unwrap_err().code(),
            ErrorCode::StorageCorrupt
        );
        assert!(store.update(&mut |_| Ok(())).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), b"{ not json");
    }

    #[test]
    fn semantically_invalid_file_is_corrupt() {
        let (_dir, store) = store();
        fs::write(
            store.path(),
            br#"{"schemaVersion":1,"globalSettings":{"generatePollingIntervalSeconds":0}}"#,
        )
        .unwrap();
        assert_eq!(store.load().unwrap_err().code(), ErrorCode::StorageCorrupt);
    }

    #[test]
    fn unknown_schema_version_is_reported() {
        let (_dir, store) = store();
        fs::write(store.path(), br#"{"schemaVersion":99}"#).unwrap();
        assert_eq!(
            store.load().unwrap_err().code(),
            ErrorCode::StorageUnsupportedSchema
        );
        fs::write(store.path(), br#"{"workspaces":[]}"#).unwrap();
        assert_eq!(store.load().unwrap_err().code(), ErrorCode::StorageCorrupt);
    }

    #[test]
    fn invalid_document_is_not_saved() {
        let (_dir, store) = store();
        let mut config = AppConfig::default();
        config.global_settings.generate_polling_interval_seconds = 0;
        assert_eq!(
            store.save(&config).unwrap_err().code(),
            ErrorCode::InvalidInput
        );
        assert!(!store.path().exists());
    }
}
