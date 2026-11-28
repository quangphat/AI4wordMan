/// Per-call Accessibility IPC timeout.
pub const AX_MESSAGING_TIMEOUT_SECONDS: f32 = 3.0;
/// Upper bound of nodes visited by one tree search.
pub const MAX_SEARCH_NODES: usize = 25_000;
/// Chromium builds the web tree lazily after `AXManualAccessibility`.
pub const PANEL_WAIT_ATTEMPTS: u32 = 12;
pub const PANEL_WAIT_MILLIS: u64 = 500;
/// Longer wait after revealing a hidden panel tab (first webview load).
pub const REVEAL_WAIT_ATTEMPTS: u32 = 30;
pub const FOCUS_WAIT_ATTEMPTS: u32 = 20;
pub const FOCUS_WAIT_MILLIS: u64 = 75;
pub const KEY_EVENT_GAP_MILLIS: u64 = 40;
/// Time for a paste to land in the input before pressing Return.
pub const PASTE_SETTLE_MILLIS: u64 = 300;
pub const AFTER_SEND_MILLIS: u64 = 400;
pub const UI_SETTLE_MILLIS: u64 = 600;
pub const CLIPBOARD_POLL_ATTEMPTS: u32 = 60;
pub const CLIPBOARD_POLL_MILLIS: u64 = 50;
pub const NEW_SESSION_WAIT_ATTEMPTS: u32 = 20;
pub const NEW_SESSION_WAIT_MILLIS: u64 = 150;
/// Time for a context menu or quick pick to render.
pub const MENU_OPEN_MILLIS: u64 = 500;
