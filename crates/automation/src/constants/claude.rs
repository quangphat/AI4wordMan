//! Claude Code extension webview (anthropic.claude-code 2.1.x).

/// `AXLandmarkRegion` around the message list.
pub const CONVERSATION_DESCRIPTION: &str = "Claude Code conversation";
/// DOM id of the webview root that holds header, conversation and composer.
pub const PANEL_ROOT_DOM_ID: &str = "root";
pub const INPUT_DESCRIPTION: &str = "Message input";
pub const NEW_SESSION_DESCRIPTION: &str = "New session";
pub const SESSION_HISTORY_DESCRIPTION: &str = "Session history";
/// Composer button: "Stop" while generating, "Send message" when idle.
pub const SEND_BUTTON_CLASS_PREFIX: &str = "sendButton_";
pub const SEND_LABEL_IDLE: &str = "Send message";
pub const SEND_LABEL_BUSY: &str = "Stop";
pub const TITLE_CLASS_PREFIX: &str = "titleText_";
/// Titles shown before Claude names the session (not usable to switch back).
pub const PLACEHOLDER_TITLES: &[&str] = &["Untitled", "New session"];
/// User turns are `AXDocumentArticle` "You" with a heading "You: <text>".
pub const USER_MESSAGE_DESCRIPTION: &str = "You";
pub const USER_HEADING_PREFIX: &str = "You: ";
/// Body of a user turn: holds the full text even when visually collapsed
/// (the screen-reader heading is truncated after ~120 characters).
pub const USER_BODY_CLASS_PREFIX: &str = "content_";
pub const COPY_RESPONSE_DESCRIPTION: &str = "Copy response to clipboard";
pub const PERMISSION_CONTAINER_CLASS_PREFIX: &str = "permissionRequestContainer_";
pub const PERMISSION_HEADER_CLASS_PREFIX: &str = "permissionRequestHeader_";
pub const PERMISSION_CONTENT_CLASS_PREFIX: &str = "permissionRequestContent_";
pub const APPROVE_LABEL: &str = "Yes";
pub const REJECT_LABEL: &str = "No";
pub const SESSION_ITEM_CLASS_PREFIX: &str = "sessionItem_";
pub const SESSION_NAME_CLASS_PREFIX: &str = "sessionName_";
pub const SIGN_IN_LABELS: &[&str] = &["Sign in", "Log in", "Login"];
/// Tab that shows an already-open Claude Code panel: the side bar view tab
/// ("Claude Code") or an editor tab ("Claude Code, Editor Group 2").
pub const PANEL_TAB_LABEL: &str = "Claude Code";
pub const PANEL_EDITOR_TAB_PREFIX: &str = "Claude Code, ";
/// Extension folder prefix in `~/.vscode/extensions`.
pub const EXTENSION_DIR_PREFIX: &str = "anthropic.claude-code-";
