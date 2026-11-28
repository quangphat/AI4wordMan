//! Telegram Bot API adapter: thin HTTP client + long-polling gateway (L2 §3.1).

mod api_client;
mod gateway;
mod types;

pub use api_client::TelegramApiClient;
pub use gateway::TelegramGateway;
pub use types::{TgCallbackQuery, TgChat, TgMessage, TgUpdate, TgUser};
