use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::errors::AppResult;

/// A JSON document persisted as one file with a top-level `schemaVersion`.
///
/// `Default` must produce an empty document carrying [`Self::SCHEMA_VERSION`];
/// it is used only when the file does not exist yet, never to replace a
/// corrupt file (L2 §3.12).
pub trait VersionedDocument:
    Serialize + DeserializeOwned + Default + Send + Sync + 'static
{
    const SCHEMA_VERSION: u32;
    const FILE_NAME: &'static str;

    fn schema_version(&self) -> u32;

    /// Semantic validation applied after loading and before saving.
    fn validate(&self) -> AppResult<()> {
        Ok(())
    }
}
