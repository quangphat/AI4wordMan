/// Lower bound keeps the UI-automation load on VS Code reasonable.
pub const MIN_POLLING_INTERVAL_SECONDS: u64 = 5;
pub const MAX_POLLING_INTERVAL_SECONDS: u64 = 3_600;

pub const WORKSPACE_NAME_MAX_LEN: usize = 64;
pub const WORKSPACE_ALIAS_MAX_LEN: usize = 32;

/// Characters allowed in a Workspace alias besides ASCII lowercase letters and digits.
pub const WORKSPACE_ALIAS_EXTRA_CHARS: &[char] = &['-', '_'];

/// Telegram Bot Tokens look like `<bot id>:<secret>`; the secret part is ~35 chars.
pub const BOT_TOKEN_SEPARATOR: char = ':';
pub const BOT_TOKEN_SECRET_MIN_LEN: usize = 30;

/// Update manifests are only fetched over HTTPS.
pub const UPDATE_FEED_URL_SCHEME: &str = "https://";
