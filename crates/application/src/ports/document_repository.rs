use ai4wardman_domain::AppResult;
use ai4wardman_domain::base::VersionedDocument;

/// Persistence of one versioned JSON document (L2 §3.12).
pub trait DocumentRepository<T: VersionedDocument>: Send + Sync {
    /// `Ok(None)` when the file does not exist yet. A corrupt or
    /// unsupported file is an error and is left untouched on disk.
    fn load(&self) -> AppResult<Option<T>>;

    /// Replaces the document. Refuses to overwrite a corrupt file.
    fn save(&self, document: &T) -> AppResult<()>;

    /// Load (or default if missing) → mutate → validate → save, atomically
    /// with respect to other calls on the same repository. Returns the saved document.
    fn update(&self, mutate: &mut dyn FnMut(&mut T) -> AppResult<()>) -> AppResult<T>;
}
