use ai4wardman_domain::AppResult;
use async_trait::async_trait;

/// One Inline Keyboard button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineButton {
    pub text: String,
    pub callback_data: String,
}

impl InlineButton {
    pub fn new(text: impl Into<String>, callback_data: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            callback_data: callback_data.into(),
        }
    }
}

/// Outbound messages to the user's chat (Telegram in v1).
#[async_trait]
pub trait ChatMessenger: Send + Sync {
    /// Plain-text message; returns the message id.
    async fn send_text(&self, chat_id: i64, text: &str) -> AppResult<i64>;

    /// Message with an Inline Keyboard (one inner `Vec` per row).
    async fn send_with_buttons(
        &self,
        chat_id: i64,
        text: &str,
        rows: &[Vec<InlineButton>],
    ) -> AppResult<i64>;

    /// Replaces a message's text and removes its keyboard.
    async fn edit_text(&self, chat_id: i64, message_id: i64, text: &str) -> AppResult<()>;

    /// File attachment (used for long answers and diffs, L1 FR-016).
    async fn send_document(
        &self,
        chat_id: i64,
        file_name: &str,
        content: &[u8],
        caption: &str,
    ) -> AppResult<()>;
}
