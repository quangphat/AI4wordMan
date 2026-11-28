//! English UI strings (L1: Desktop UI language is English).

pub const WINDOW_TITLE: &str = "AI4WardMan Settings";
pub const PAGE_TITLE: &str = "AI4WardMan";
pub const PAGE_SUBTITLE: &str = "Run Claude Code and Copilot in VS Code from Telegram.";
pub const PILL_READY: &str = "Ready";
pub const PILL_SETUP_NEEDED: &str = "Setup needed";

// Telegram
pub const SECTION_TELEGRAM: &str = "Telegram";
pub const HINT_TELEGRAM_SETUP: &str = "Create a bot with @BotFather, then save its token and your user ID. \
The bot starts after you save.";
pub const LABEL_BOT_TOKEN: &str = "Bot token";
pub const PLACEHOLDER_BOT_TOKEN_NEW: &str = "123456789:AA…";
pub const PLACEHOLDER_BOT_TOKEN_STORED: &str = "Leave empty to keep the saved token";
pub const HINT_TOKEN_STORED: &str = "A token is saved in the macOS Keychain.";
pub const HINT_TOKEN_MISSING: &str = "Stored in the macOS Keychain.";
pub const LABEL_ALLOWED_USER_ID: &str = "Your Telegram user ID";
pub const PLACEHOLDER_ALLOWED_USER_ID: &str = "123456789";
pub const HINT_ALLOWED_USER_ID: &str =
    "Only this account can use the bot, in a private chat. Ask @userinfobot for it.";
pub const SUMMARY_CHECKING: &str = "Checking connection…";
pub const SUMMARY_CONNECTED_PREFIX: &str = "Connected as @";
pub const SUMMARY_CONFIGURED: &str = "Bot configured";
pub const SUMMARY_USER_PREFIX: &str = "User ID ";
pub const SUMMARY_TOKEN_SUFFIX: &str = " · token in Keychain";
pub const BUTTON_EDIT: &str = "Edit";
pub const BUTTON_CANCEL: &str = "Cancel";
pub const BUTTON_SAVE: &str = "Save";
pub const BUTTON_TEST_CONNECTION: &str = "Test connection";
pub const BUTTON_TESTING: &str = "Testing…";

// Projects
pub const SECTION_PROJECTS: &str = "Projects";
pub const BUTTON_DISCOVER: &str = "Find open in VS Code";
pub const BUTTON_DISCOVERING: &str = "Searching…";
pub const EMPTY_PROJECTS_TITLE: &str = "No projects yet";
pub const EMPTY_PROJECTS_HINT: &str = "Add a folder below, or find the folders open in VS Code.";
pub const PLACEHOLDER_ADD_PROJECT: &str = "Add a folder, e.g. /Users/me/Projects/app";
pub const BUTTON_ADD: &str = "Add";
pub const TOOLTIP_REMOVE: &str = "Remove project";
pub const TOOLTIP_CLOSE: &str = "Close";
pub const ICON_CLOSE: &str = "×";
pub const DISCOVERED_TITLE: &str = "Open in VS Code";
pub const HINT_DISCOVER_EMPTY: &str = "Every folder open in VS Code is already added.";
/// Marks shortened paths (`~/…/app`) and avatars without a letter.
pub const ELLIPSIS: char = '…';
pub const HOME_MARK: char = '~';
pub const NO_INITIAL: &str = "?";
pub const PROVIDER_LABEL_CLAUDE: &str = "Claude Code";
pub const PROVIDER_LABEL_COPILOT: &str = "Copilot";

// General
pub const SECTION_GENERAL: &str = "General";
pub const LABEL_LAUNCH_AT_LOGIN: &str = "Launch at login";
pub const LABEL_POLLING_INTERVAL: &str = "Check interval";
pub const HINT_POLLING_INTERVAL: &str = "How often running tasks are checked.";
pub const UNIT_SECONDS: &str = "sec";
pub const LABEL_UPDATE_FEED: &str = "Update manifest URL";
pub const PLACEHOLDER_UPDATE_FEED: &str = "Optional, https://…/update.json";
pub const HINT_UPDATE_FEED: &str =
    "Checked at startup. Updates install when no task or approval is active.";
pub const BUTTON_REVERT: &str = "Revert";

// Status line
pub const STATUS_TELEGRAM_SAVED: &str = "Telegram settings saved. The bot has restarted.";
pub const STATUS_SAVED: &str = "Settings saved.";
pub const STATUS_CONNECTED_PREFIX: &str = "Connected to bot @";
pub const STATUS_TOKEN_REQUIRED: &str = "Enter a bot token first.";
pub const STATUS_REGISTERED_PREFIX: &str = "Added ";
pub const STATUS_REMOVED: &str = "Project removed. Add the folder again to restore it.";
pub const STATUS_PROVIDER_CHANGED: &str = "Default provider updated.";

pub const ERROR_USER_ID_INVALID: &str = "Telegram User ID must be a positive whole number.";
pub const ERROR_POLLING_INVALID: &str = "Polling interval must be a whole number of seconds.";
pub const ERROR_TELEGRAM_FIRST: &str = "Set up Telegram first.";
pub const ERROR_TOKEN_REJECTED: &str = "Telegram rejected this Bot Token.";
pub const ERROR_TELEGRAM_UNREACHABLE: &str =
    "Cannot reach the Telegram Bot API. Check your connection.";
pub const ERROR_KEYCHAIN: &str = "Cannot access the macOS Keychain.";
pub const ERROR_SETTINGS_LOAD_PREFIX: &str = "Cannot load settings: ";
