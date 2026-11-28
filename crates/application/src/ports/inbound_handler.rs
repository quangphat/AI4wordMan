use ai4wardman_domain::AppResult;
use async_trait::async_trait;

/// Where an authorized inbound message came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InboundContext {
    pub chat_id: i64,
    pub user_id: i64,
    pub message_id: i64,
}

/// Receives already-authorized user input from the chat gateway.
#[async_trait]
pub trait InboundHandler: Send + Sync {
    async fn handle_text(&self, context: InboundContext, text: &str) -> AppResult<()>;

    /// Inline-keyboard button press; `data` is the button's callback payload.
    async fn handle_callback(&self, context: InboundContext, data: &str) -> AppResult<()>;
}
