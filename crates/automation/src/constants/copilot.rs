//! VS Code built-in Chat view (GitHub Copilot Chat, VS Code 1.146).

pub const PANEL_DOM_ID: &str = "workbench.panel.chat";
pub const SESSION_CLASS: &str = "interactive-session";
pub const INPUT_CONTAINER_CLASS: &str = "chat-input-container";
pub const NEW_CHAT_DESCRIPTION_PREFIX: &str = "New Chat";
pub const NEW_CHAT_ICON_CLASS: &str = "codicon-plus";
pub const SEND_DESCRIPTION_PREFIX: &str = "Send";
/// `workbench.action.chat.cancel` uses the stop-circle icon (title "Cancel").
pub const CANCEL_ICON_CLASS: &str = "codicon-stop-circle";
pub const CANCEL_DESCRIPTION_PREFIXES: &[&str] = &["Cancel", "Stop"];
pub const REQUEST_CLASS: &str = "interactive-request";
/// The response toolbar only renders on hover, so the answer is copied from
/// the response row's context menu (validated on VS Code 1.146).
pub const RESPONSE_ROW_CLASS: &str = "response";
pub const LIST_ROW_CLASS: &str = "monaco-list-row";
pub const COPY_MENU_LABELS: &[&str] = &["Copy Final Response", "Copy"];
pub const CONFIRMATION_CLASS: &str = "chat-confirmation-widget-container";
pub const CONFIRMATION_TITLE_CLASS: &str = "chat-confirmation-widget-title";
pub const CONFIRMATION_MESSAGE_CLASS: &str = "chat-confirmation-widget-message";
pub const CONFIRMATION_BUTTONS_CLASS: &str = "chat-buttons";
pub const REJECT_LABEL_PREFIXES: &[&str] = &["Skip", "Cancel", "Deny", "Reject", "No"];
/// Title button of the chat view; opens the session quick pick.
pub const SESSION_PICKER_DESCRIPTION: &str = "Pick Agent Session";
pub const QUICK_PICK_ENTRY_CLASS: &str = "quick-input-list-entry";
/// Inline "Agent Sessions" list shown for an empty session.
pub const SESSION_ROW_CLASS: &str = "agent-session-item-row";
pub const SIGN_IN_LABELS: &[&str] = &["Sign in", "Sign In"];
/// Side bar view tab of the Chat view ("Chat (⌃⌘I)").
pub const PANEL_TAB_LABEL: &str = "Chat";
pub const PANEL_TAB_SHORTCUT_PREFIX: &str = "Chat (";
/// Built-in extension folder inside the VS Code app bundle.
pub const BUILTIN_EXTENSION_PATH: &str = "Contents/Resources/app/extensions/copilot";
pub const MARKETPLACE_DIR_PREFIX: &str = "github.copilot-chat-";
