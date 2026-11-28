pub const TELEGRAM_API_BASE_URL: &str = "https://api.telegram.org";

// Bot API methods
pub const METHOD_GET_ME: &str = "getMe";
pub const METHOD_GET_UPDATES: &str = "getUpdates";
pub const METHOD_SEND_MESSAGE: &str = "sendMessage";
pub const METHOD_ANSWER_CALLBACK_QUERY: &str = "answerCallbackQuery";

/// Server-side wait of one `getUpdates` long-poll request.
pub const LONG_POLL_TIMEOUT_SECONDS: u64 = 30;
/// Extra client-side time on top of the long-poll wait before giving up.
pub const LONG_POLL_CLIENT_MARGIN_SECONDS: u64 = 10;
/// Timeout for every other Bot API call.
pub const REQUEST_TIMEOUT_SECONDS: u64 = 20;
pub const CONNECT_TIMEOUT_SECONDS: u64 = 10;

/// Reconnect backoff while Telegram is unreachable (L2 §3.1).
pub const RETRY_BACKOFF_INITIAL_MS: u64 = 1_000;
pub const RETRY_BACKOFF_MAX_MS: u64 = 60_000;

/// Update types requested from Telegram.
pub const ALLOWED_UPDATES: &[&str] = &["message", "callback_query"];

pub const CHAT_TYPE_PRIVATE: &str = "private";

// HTTP / Bot API error codes with special handling
pub const API_ERROR_UNAUTHORIZED: i64 = 401;
/// Telegram answers 404 for a malformed/unknown token.
pub const API_ERROR_NOT_FOUND: i64 = 404;
/// Another process is already long-polling with the same token.
pub const API_ERROR_CONFLICT: i64 = 409;

pub const METHOD_EDIT_MESSAGE_TEXT: &str = "editMessageText";
pub const METHOD_SEND_DOCUMENT: &str = "sendDocument";
/// Uploads can be slower than other calls.
pub const UPLOAD_TIMEOUT_SECONDS: u64 = 120;
pub const DOCUMENT_MIME_TYPE: &str = "text/markdown";
pub const FIELD_CHAT_ID: &str = "chat_id";
pub const FIELD_CAPTION: &str = "caption";
pub const FIELD_DOCUMENT: &str = "document";
/// Telegram caption limit.
pub const CAPTION_MAX_CHARS: usize = 1_024;
