//! Task engine timing and size limits.

/// How long to wait for a VS Code window after launching it (L2 §3.3).
pub const WINDOW_WAIT_TIMEOUT_SECONDS: u64 = 60;
pub const WINDOW_WAIT_POLL_MILLIS: u64 = 1_000;

/// Fast check of VS Code process / window liveness (L3 §8.2-8.3).
pub const LIFECYCLE_CHECK_INTERVAL_SECONDS: u64 = 3;

/// Telegram allows 4096 characters; keep room for the header lines.
pub const TELEGRAM_TEXT_LIMIT: usize = 3_800;
pub const PERMISSION_SUMMARY_MAX_CHARS: usize = 600;
/// Characters of a Task id used in attachment file names.
pub const SHORT_ID_LEN: usize = 8;

pub const ANSWER_FILE_PREFIX: &str = "answer-";
pub const MARKDOWN_EXTENSION: &str = ".md";

/// Outbox retry while Telegram is unreachable (L3 §8.5).
pub const OUTBOX_RETRY_INITIAL_MILLIS: u64 = 2_000;
pub const OUTBOX_RETRY_MAX_MILLIS: u64 = 60_000;

/// Diagnostic marker for tasks kept for manual inspection after restart (L3 §9).
pub const OBSERVED_UNIDENTIFIED_AFTER_RESTART: &str = "unidentified_after_restart";
