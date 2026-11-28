/// Downloads live in `<data dir>/updates/`.
pub const UPDATES_DIR_NAME: &str = "updates";
pub const UPDATE_ARCHIVE_PREFIX: &str = "AI4WardMan-";
pub const UPDATE_ARCHIVE_EXTENSION: &str = ".zip";
pub const APP_BUNDLE_EXTENSION: &str = "app";
/// Suffix of the previous bundle kept during replacement.
pub const BACKUP_BUNDLE_MARKER: &str = ".previous-";
pub const MANIFEST_TIMEOUT_SECONDS: u64 = 20;
pub const DOWNLOAD_TIMEOUT_SECONDS: u64 = 600;
pub const DITTO_BINARY: &str = "/usr/bin/ditto";
pub const OPEN_BINARY: &str = "/usr/bin/open";
pub const SHELL_BINARY: &str = "/bin/sh";
/// Delay before the relaunched app starts, so this process has exited.
pub const RELAUNCH_DELAY_SECONDS: u64 = 1;
