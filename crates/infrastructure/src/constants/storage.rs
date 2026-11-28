/// App data directory is private to the current macOS account (L2 §5).
pub const DATA_DIR_PERMISSIONS: u32 = 0o700;
pub const DATA_FILE_PERMISSIONS: u32 = 0o600;

/// Suffix of the temporary file used for atomic JSON writes.
pub const TEMP_FILE_SUFFIX: &str = ".tmp";
