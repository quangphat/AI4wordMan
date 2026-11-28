#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Success,
    Error,
}

/// Feedback shown in the footer of the Settings window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusLine {
    pub kind: StatusKind,
    pub text: String,
}

impl StatusLine {
    pub fn success(text: impl Into<String>) -> Self {
        Self::new(StatusKind::Success, text)
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self::new(StatusKind::Error, text)
    }

    fn new(kind: StatusKind, text: impl Into<String>) -> Self {
        Self {
            kind,
            text: text.into(),
        }
    }
}

/// Result of checking the saved bot token with Telegram (`getMe`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Connection {
    /// Not checked (bot not configured).
    #[default]
    Unknown,
    Checking,
    /// Bot username.
    Connected(String),
    /// User-facing reason.
    Failed(String),
}
