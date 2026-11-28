//! English Telegram texts (L1: Telegram notification language is English).

pub const MSG_HELP_BODY: &str = "\
Commands:
/projects - choose the active workspace
/list - list registered workspaces and their folder paths
/register [path] - register a workspace folder
/new [task] - start a new task in a new chat session
/ai claude | /ai copilot - choose the AI provider for the active workspace

Any other message is a task for the active workspace. While a task is running, \
your message is sent to that task as extra input.";

pub const MSG_UNKNOWN_COMMAND: &str = "Unknown command. Send /help to see the available commands.";
pub const MSG_USAGE_PREFIX: &str = "Usage: ";
pub const MSG_CHOOSE_WORKSPACE: &str = "Choose the active workspace:";
pub const MSG_WORKSPACE_LIST_HEADER: &str = "Registered workspaces";
pub const MSG_ACTIVE_WORKSPACE_PREFIX: &str = "Active workspace: ";
pub const MSG_PROVIDER_LABEL: &str = "Provider: ";
pub const MSG_PROVIDER_SET_SUFFIX: &str = " will be used for the next tasks in this workspace.";
pub const MSG_REGISTER_ASK_PATH: &str =
    "Send the absolute path of the project folder, for example /Users/me/Projects/app";
pub const MSG_REGISTER_ASK_PROVIDER: &str = "Choose the default AI provider for ";
pub const MSG_REGISTERED_PREFIX: &str = "Workspace registered and selected: ";
pub const MSG_NEW_SESSION_ARMED: &str =
    "OK. Your next message starts a task in a new chat session.";
pub const MSG_TASK_STILL_STARTING: &str =
    "The current task is still starting. Please send your message again in a moment.";
pub const MSG_SUPPLEMENT_SENT: &str = "Sent to the running task as extra input.";
pub const MSG_ACTION_ALREADY_HANDLED: &str = "This request was already handled.";
pub const MSG_ACTION_EXPIRED: &str = "This button is no longer valid.";
pub const MSG_NOT_TEXT: &str = "Only text messages are supported.";

// Notification headers
pub const NOTE_TASK_STARTED: &str = "▶️ Task started";
pub const NOTE_TASK_COMPLETED: &str = "✅ Task completed";
pub const NOTE_TASK_FAILED: &str = "❌ Task failed";
pub const NOTE_RESULT_UNAVAILABLE: &str =
    "⚠️ Task completed, but the final response could not be copied. Open VS Code to read it.";
pub const NOTE_ANSWER_ATTACHED: &str = "The answer is long, so it is attached as a Markdown file.";
pub const NOTE_PERMISSION_REQUESTED: &str = "🔐 Permission requested";
pub const NOTE_APPROVED: &str = "→ Approved";
pub const NOTE_REJECTED: &str = "→ Rejected";
pub const NOTE_HANDLED_IN_VSCODE: &str = "→ Handled directly in VS Code";
pub const NOTE_APPROVAL_CANCELLED: &str = "→ Cancelled (the task ended)";
pub const NOTE_RECOVERY_RESUMED: &str = "♻️ AI4WardMan restarted and resumed monitoring a task.";
pub const NOTE_RECOVERY_KEPT: &str = "⚠️ AI4WardMan restarted and could not identify the chat session of a task. \
Its metadata was kept in tasks.json for manual inspection; it is not monitored.";
pub const NOTE_TASK_METADATA_CORRUPT: &str = "⚠️ tasks.json is corrupt and was kept unchanged for inspection. \
New tasks cannot be tracked until the file is fixed or removed.";

// Labels
pub const LABEL_WORKSPACE: &str = "Workspace: ";
pub const LABEL_PROVIDER: &str = "Provider: ";
pub const LABEL_SESSION: &str = "Session: ";
pub const LABEL_TIME: &str = "Time: ";
pub const LABEL_REASON: &str = "Reason: ";
pub const SESSION_NEW: &str = "new";
pub const SESSION_CONTINUED: &str = "continued";
pub const BUTTON_APPROVE: &str = "✅ Approve";
pub const BUTTON_REJECT: &str = "❌ Reject";
pub const ACTIVE_MARK: &str = "✓ ";

// Failure reasons (generic, never the error body: L3 §11)
pub const REASON_WORKSPACE_PATH_MISSING: &str =
    "the workspace folder no longer exists. Its configuration was kept unchanged.";
pub const REASON_NO_ACTIVE_WORKSPACE: &str = "no active workspace. Send /projects to choose one.";
pub const REASON_NO_WORKSPACE: &str =
    "no workspace is registered yet. Use /register or the Settings window.";
pub const REASON_WORKSPACE_NOT_FOUND: &str = "the workspace is not registered.";
pub const REASON_WORKSPACE_ALREADY_REGISTERED: &str = "this folder is already registered.";
pub const REASON_VSCODE_NOT_INSTALLED: &str = "Visual Studio Code (Stable) is not installed.";
pub const REASON_VSCODE_WINDOW: &str =
    "the VS Code window for this workspace could not be found or opened.";
pub const REASON_PROVIDER_NOT_INSTALLED: &str =
    "the AI provider extension is not installed in VS Code. Install it manually.";
pub const REASON_PROVIDER_NOT_AUTHENTICATED: &str =
    "the AI provider is not signed in. Sign in manually in VS Code.";
pub const REASON_CHAT_PANEL_NOT_FOUND: &str = "the chat panel of this provider is not open in the VS Code window of this workspace. \
Open it there (or switch with /ai), then resend your message.";
pub const REASON_WORKSPACE_UNTRUSTED: &str = "VS Code opened the folder in Restricted Mode, where the AI \
provider is disabled. Trust the folder manually in VS Code.";
pub const REASON_ACCESSIBILITY: &str = "AI4WardMan has no Accessibility permission. Grant it manually in \
System Settings > Privacy & Security > Accessibility.";
pub const REASON_AUTOMATION: &str = "AI4WardMan has no Automation permission. Grant it manually in \
System Settings > Privacy & Security > Automation.";
pub const REASON_UI_STATE_UNKNOWN: &str = "the AI chat UI could not be recognised (the UI may have changed). \
Nothing was retried or resent.";
pub const REASON_SESSION_UNAVAILABLE: &str =
    "the chat session of this task is no longer available.";
pub const REASON_SESSION_CLOSED: &str = "the chat session was closed.";
pub const REASON_WINDOW_CLOSED: &str = "the VS Code window was closed.";
pub const REASON_PROCESS_EXITED: &str = "VS Code quit or crashed.";
pub const REASON_CLIPBOARD: &str = "the clipboard could not be used.";
pub const REASON_APPROVAL_REJECTED: &str = "you rejected the permission request.";
pub const REASON_RECOVERY: &str = "AI4WardMan restarted while the task was starting or waiting for approval. \
The task was stopped and the prompt was not resent.";
pub const REASON_STORAGE: &str = "task metadata could not be saved (tasks.json).";
pub const REASON_INVALID_INPUT: &str = "the request is not valid.";
pub const REASON_GENERIC: &str = "an unexpected error occurred. See the AI4WardMan error log.";
