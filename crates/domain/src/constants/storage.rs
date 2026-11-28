/// Folder created inside the OS application-data directory
/// (`~/Library/Application Support/` on macOS). See docs/decisions/0002.
pub const DATA_DIR_NAME: &str = "AI4WardMan";

/// Single JSON file holding every Workspace plus global settings (L2 §3.12).
pub const WORKSPACE_CONFIG_FILE_NAME: &str = "workspaces.json";

/// JSON file holding active/recoverable Task metadata (L2 §3.12).
pub const TASK_METADATA_FILE_NAME: &str = "tasks.json";

pub const WORKSPACE_CONFIG_SCHEMA_VERSION: u32 = 1;
pub const TASK_METADATA_SCHEMA_VERSION: u32 = 1;
