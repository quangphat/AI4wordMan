//! Unified application error model (L2 §6, L3 §12).
//!
//! An [`AppError`] carries a stable [`ErrorCode`] plus a technical detail string.
//! The detail is written to the error log, so it MUST NEVER contain prompt text,
//! AI responses, the Bot Token or any other secret.

use std::fmt;

use crate::enums::ErrorCode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError {
    code: ErrorCode,
    detail: String,
}

impl AppError {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    pub fn code(&self) -> ErrorCode {
        self.code
    }

    pub fn detail(&self) -> &str {
        &self.detail
    }

    pub fn invalid_input(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidInput, detail)
    }

    pub fn internal(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::Internal, detail)
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.detail)
    }
}

impl std::error::Error for AppError {}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_includes_code_and_detail() {
        let error = AppError::new(ErrorCode::StorageCorrupt, "workspaces.json: invalid JSON");
        assert_eq!(
            error.to_string(),
            "[STORAGE_CORRUPT] workspaces.json: invalid JSON"
        );
    }
}
