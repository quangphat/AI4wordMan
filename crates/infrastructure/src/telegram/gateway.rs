use std::sync::Arc;

use ai4wardman_application::ports::{InboundContext, InboundHandler};
use ai4wardman_application::services::AccessPolicy;
use ai4wardman_domain::AppResult;
use ai4wardman_domain::enums::ErrorCode;
use tokio::sync::watch;

use super::api_client::TelegramApiClient;
use super::types::{TgCallbackQuery, TgMessage, TgUpdate};
use crate::constants::telegram::{
    CHAT_TYPE_PRIVATE, RETRY_BACKOFF_INITIAL_MS, RETRY_BACKOFF_MAX_MS,
};
use crate::logging::log_app_error;
use ai4wardman_domain::utils::backoff::ExponentialBackoff;

/// Long-polling loop: fetch updates → enforce the allowlist → dispatch.
///
/// Connectivity loss is handled by retrying with backoff; it is logged once per
/// outage and never reported to the user (L2 §3.1). Only a rejected Bot Token
/// stops the loop.
pub struct TelegramGateway {
    client: Arc<TelegramApiClient>,
    policy: AccessPolicy,
    handler: Arc<dyn InboundHandler>,
}

impl TelegramGateway {
    pub fn new(
        client: Arc<TelegramApiClient>,
        policy: AccessPolicy,
        handler: Arc<dyn InboundHandler>,
    ) -> Self {
        Self {
            client,
            policy,
            handler,
        }
    }

    /// Runs until `stop` becomes `true` (or its sender is dropped).
    pub async fn run(&self, mut stop: watch::Receiver<bool>) -> AppResult<()> {
        let mut offset: Option<i64> = None;
        let mut backoff = ExponentialBackoff::new(RETRY_BACKOFF_INITIAL_MS, RETRY_BACKOFF_MAX_MS);
        let mut outage_logged = false;

        loop {
            if *stop.borrow() {
                return Ok(());
            }
            let result = tokio::select! {
                _ = stop.changed() => return Ok(()),
                result = self.client.get_updates(offset) => result,
            };

            match result {
                Ok(updates) => {
                    outage_logged = false;
                    backoff.reset();
                    for update in updates {
                        // Acknowledge first so a failing update is never re-delivered in a loop.
                        offset = Some(update.update_id + 1);
                        self.dispatch(update).await;
                    }
                }
                Err(error) if error.code() == ErrorCode::TelegramUnauthorized => {
                    log_app_error(&error);
                    return Err(error);
                }
                Err(error) => {
                    if !outage_logged {
                        log_app_error(&error);
                        outage_logged = true;
                    }
                    let delay = backoff.next_delay();
                    tokio::select! {
                        _ = stop.changed() => return Ok(()),
                        () = tokio::time::sleep(delay) => {}
                    }
                }
            }
        }
    }

    async fn dispatch(&self, update: TgUpdate) {
        let result = if let Some(message) = update.message {
            self.dispatch_message(message).await
        } else if let Some(callback) = update.callback_query {
            self.dispatch_callback(callback).await
        } else {
            Ok(())
        };
        if let Err(error) = result {
            log_app_error(&error);
        }
    }

    async fn dispatch_message(&self, message: TgMessage) -> AppResult<()> {
        let Some(sender) = &message.from else {
            return Ok(());
        };
        // Unauthorized senders are ignored silently: no reply, no log noise.
        if !self.is_authorized(sender.id, &message) {
            return Ok(());
        }
        let Some(text) = message.text.as_deref() else {
            return Ok(());
        };
        let context = InboundContext {
            chat_id: message.chat.id,
            user_id: sender.id,
            message_id: message.message_id,
        };
        self.handler.handle_text(context, text).await
    }

    async fn dispatch_callback(&self, callback: TgCallbackQuery) -> AppResult<()> {
        let Some(message) = &callback.message else {
            return Ok(());
        };
        if !self.is_authorized(callback.from.id, message) {
            return Ok(());
        }
        // A failed acknowledgement only leaves the button spinner on; still handle the action.
        if let Err(error) = self.client.answer_callback_query(&callback.id).await {
            log_app_error(&error);
        }
        let context = InboundContext {
            chat_id: message.chat.id,
            user_id: callback.from.id,
            message_id: message.message_id,
        };
        match callback.data.as_deref() {
            Some(data) => self.handler.handle_callback(context, data).await,
            None => Ok(()),
        }
    }

    fn is_authorized(&self, user_id: i64, message: &TgMessage) -> bool {
        self.policy
            .is_authorized(user_id, message.chat.kind == CHAT_TYPE_PRIVATE)
    }
}
