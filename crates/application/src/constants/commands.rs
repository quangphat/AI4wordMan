//! Telegram command names (L3 §4), without the leading slash.

pub const COMMAND_PREFIX: char = '/';
/// Separator Telegram uses for `/command@BotName` in group chats.
pub const COMMAND_MENTION_SEPARATOR: char = '@';

pub const CMD_START: &str = "start";
pub const CMD_HELP: &str = "help";
pub const CMD_PROJECTS: &str = "projects";
pub const CMD_LIST: &str = "list";
pub const CMD_REGISTER: &str = "register";
pub const CMD_NEW: &str = "new";
pub const CMD_AI: &str = "ai";

pub const USAGE_AI: &str = "/ai claude  or  /ai copilot";

/// Leading `~/` in a path typed in Telegram is expanded to the home folder.
pub const HOME_PREFIX: &str = "~/";
pub const HOME_ENV_VAR: &str = "HOME";
