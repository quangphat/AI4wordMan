//! macOS Keychain adapter (Windows Credential Manager through the same crate later).

use ai4wardman_application::ports::SecretStore;
use ai4wardman_domain::enums::{ErrorCode, SecretKey};
use ai4wardman_domain::{AppError, AppResult};
use keyring::{Entry, Error as KeyringError};

use crate::constants::keychain::KEYCHAIN_SERVICE_NAME;

pub struct KeychainSecretStore {
    service: String,
}

impl Default for KeychainSecretStore {
    fn default() -> Self {
        Self::new()
    }
}

impl KeychainSecretStore {
    pub fn new() -> Self {
        Self::with_service(KEYCHAIN_SERVICE_NAME)
    }

    /// Separate service name, e.g. for integration tests.
    pub fn with_service(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, key: SecretKey) -> AppResult<Entry> {
        Entry::new(&self.service, key.account()).map_err(|error| keychain_error("open", &error))
    }
}

impl SecretStore for KeychainSecretStore {
    fn read(&self, key: SecretKey) -> AppResult<Option<String>> {
        match self.entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(keychain_error("read", &error)),
        }
    }

    fn write(&self, key: SecretKey, value: &str) -> AppResult<()> {
        self.entry(key)?
            .set_password(value)
            .map_err(|error| keychain_error("write", &error))
    }

    fn delete(&self, key: SecretKey) -> AppResult<()> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(keychain_error("delete", &error)),
        }
    }
}

/// Never uses the error's own `Display`: some variants embed the stored bytes.
fn keychain_error(operation: &str, error: &KeyringError) -> AppError {
    let reason = match error {
        KeyringError::PlatformFailure(inner) => format!("platform failure: {inner}"),
        KeyringError::NoStorageAccess(inner) => format!("no storage access: {inner}"),
        KeyringError::NoEntry => "entry not found".to_string(),
        KeyringError::BadEncoding(_) => "stored value is not valid UTF-8".to_string(),
        KeyringError::TooLong(attribute, limit) => format!("{attribute} exceeds {limit}"),
        KeyringError::Invalid(attribute, reason) => format!("invalid {attribute}: {reason}"),
        _ => "unexpected keychain error".to_string(),
    };
    AppError::new(
        ErrorCode::KeychainAccess,
        format!("keychain {operation} failed: {reason}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Touches the real login Keychain (may show a macOS prompt):
    /// `cargo test -p ai4wardman-infrastructure -- --ignored keychain`
    #[test]
    #[ignore = "uses the real macOS Keychain"]
    fn keychain_round_trip() {
        let store = KeychainSecretStore::with_service("com.ai4wardman.app.tests");
        let key = SecretKey::TelegramBotToken;
        store.delete(key).unwrap();
        assert_eq!(store.read(key).unwrap(), None);
        store.write(key, "123:secret").unwrap();
        assert_eq!(store.read(key).unwrap().as_deref(), Some("123:secret"));
        store.delete(key).unwrap();
        assert_eq!(store.read(key).unwrap(), None);
    }
}
