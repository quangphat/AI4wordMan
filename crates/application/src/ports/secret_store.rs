use ai4wardman_domain::AppResult;
use ai4wardman_domain::enums::SecretKey;

/// OS secret storage (macOS Keychain in v1). Implementations must never log values.
pub trait SecretStore: Send + Sync {
    fn read(&self, key: SecretKey) -> AppResult<Option<String>>;
    fn write(&self, key: SecretKey, value: &str) -> AppResult<()>;
    /// Deleting a missing secret succeeds.
    fn delete(&self, key: SecretKey) -> AppResult<()>;
}
