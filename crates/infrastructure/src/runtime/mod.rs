//! Background runtime hosting the Telegram bot and the Task engine next to
//! the (configuration-only) desktop UI.

mod bot_runtime;

pub use bot_runtime::{BotRuntime, BotRuntimeHandle, CoreServices};
