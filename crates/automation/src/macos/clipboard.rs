//! System clipboard (NSPasteboard through `arboard`). Callers hold the
//! AI4WardMan Clipboard lock; other apps may still change it (L1 §10.4).

use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::{AppError, AppResult};

fn clipboard_error(operation: &str, error: arboard::Error) -> AppError {
    AppError::new(
        ErrorCode::ClipboardFailed,
        format!("clipboard {operation} failed: {error}"),
    )
}

/// Overwrites the clipboard; previous content is not preserved (L3 §6.3).
pub fn write_text(text: &str) -> AppResult<()> {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_text(text.to_string()))
        .map_err(|error| clipboard_error("write", error))
}

pub fn read_text() -> AppResult<String> {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get_text())
        .map_err(|error| clipboard_error("read", error))
}
