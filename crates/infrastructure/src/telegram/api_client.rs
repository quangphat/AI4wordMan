use std::time::Duration;

use ai4wardman_application::ports::{ChatMessenger, InlineButton};
use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::utils::text::truncate_chars;
use ai4wardman_domain::{AppError, AppResult};
use async_trait::async_trait;
use reqwest::multipart::{Form, Part};
use serde::Serialize;
use serde::de::DeserializeOwned;

use super::types::{
    AnswerCallbackQueryParams, ApiResponse, EditMessageTextParams, GetUpdatesParams,
    InlineKeyboardButtonDto, InlineKeyboardMarkupDto, NoParams, SendMessageParams, TgMessage,
    TgUpdate, TgUser,
};
use crate::constants::telegram::{
    ALLOWED_UPDATES, API_ERROR_CONFLICT, API_ERROR_NOT_FOUND, API_ERROR_UNAUTHORIZED,
    CAPTION_MAX_CHARS, CONNECT_TIMEOUT_SECONDS, DOCUMENT_MIME_TYPE, FIELD_CAPTION, FIELD_CHAT_ID,
    FIELD_DOCUMENT, LONG_POLL_CLIENT_MARGIN_SECONDS, LONG_POLL_TIMEOUT_SECONDS,
    METHOD_ANSWER_CALLBACK_QUERY, METHOD_EDIT_MESSAGE_TEXT, METHOD_GET_ME, METHOD_GET_UPDATES,
    METHOD_SEND_DOCUMENT, METHOD_SEND_MESSAGE, REQUEST_TIMEOUT_SECONDS, TELEGRAM_API_BASE_URL,
    UPLOAD_TIMEOUT_SECONDS,
};

/// Minimal Bot API client. Every method goes through [`Self::execute`],
/// which owns envelope parsing and error mapping.
///
/// The Bot Token is part of the request URL, so errors are always built from
/// `reqwest::Error::without_url()` and never include the URL.
pub struct TelegramApiClient {
    http: reqwest::Client,
    endpoint_base: String,
}

impl TelegramApiClient {
    pub fn new(bot_token: &str) -> AppResult<Self> {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECONDS))
            .build()
            .map_err(|error| {
                AppError::internal(format!("cannot build HTTP client: {}", error.without_url()))
            })?;
        Ok(Self {
            http,
            endpoint_base: format!("{TELEGRAM_API_BASE_URL}/bot{}", bot_token.trim()),
        })
    }

    /// Validates the token and returns the bot account.
    pub async fn get_me(&self) -> AppResult<TgUser> {
        self.call(METHOD_GET_ME, &NoParams {}, default_timeout())
            .await
    }

    /// One long-poll request; returns immediately when updates are available.
    pub async fn get_updates(&self, offset: Option<i64>) -> AppResult<Vec<TgUpdate>> {
        let params = GetUpdatesParams {
            offset,
            timeout: LONG_POLL_TIMEOUT_SECONDS,
            allowed_updates: ALLOWED_UPDATES,
        };
        let timeout =
            Duration::from_secs(LONG_POLL_TIMEOUT_SECONDS + LONG_POLL_CLIENT_MARGIN_SECONDS);
        self.call(METHOD_GET_UPDATES, &params, timeout).await
    }

    /// Plain-text message (no parse mode, so no escaping is needed).
    pub async fn send_message(
        &self,
        chat_id: i64,
        text: &str,
        rows: Option<&[Vec<InlineButton>]>,
    ) -> AppResult<TgMessage> {
        let reply_markup = rows.map(|rows| InlineKeyboardMarkupDto {
            inline_keyboard: rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|button| InlineKeyboardButtonDto {
                            text: &button.text,
                            callback_data: &button.callback_data,
                        })
                        .collect()
                })
                .collect(),
        });
        let params = SendMessageParams {
            chat_id,
            text,
            reply_markup,
        };
        self.call(METHOD_SEND_MESSAGE, &params, default_timeout())
            .await
    }

    /// Replaces the text and drops the inline keyboard.
    pub async fn edit_message_text(
        &self,
        chat_id: i64,
        message_id: i64,
        text: &str,
    ) -> AppResult<()> {
        let params = EditMessageTextParams {
            chat_id,
            message_id,
            text,
        };
        self.call::<_, serde_json::Value>(METHOD_EDIT_MESSAGE_TEXT, &params, default_timeout())
            .await
            .map(|_| ())
    }

    /// Uploads a Markdown file (long answers and diffs, L1 FR-016).
    pub async fn send_document(
        &self,
        chat_id: i64,
        file_name: &str,
        content: &[u8],
        caption: &str,
    ) -> AppResult<TgMessage> {
        let part = Part::bytes(content.to_vec())
            .file_name(file_name.to_string())
            .mime_str(DOCUMENT_MIME_TYPE)
            .map_err(|error| transport_error(METHOD_SEND_DOCUMENT, error))?;
        let form = Form::new()
            .text(FIELD_CHAT_ID, chat_id.to_string())
            .text(FIELD_CAPTION, truncate_chars(caption, CAPTION_MAX_CHARS))
            .part(FIELD_DOCUMENT, part);
        let request = self
            .http
            .post(self.url(METHOD_SEND_DOCUMENT))
            .timeout(Duration::from_secs(UPLOAD_TIMEOUT_SECONDS))
            .multipart(form);
        self.execute(METHOD_SEND_DOCUMENT, request).await
    }

    /// Stops the loading spinner on an inline-keyboard button.
    pub async fn answer_callback_query(&self, callback_query_id: &str) -> AppResult<bool> {
        let params = AnswerCallbackQueryParams { callback_query_id };
        self.call(METHOD_ANSWER_CALLBACK_QUERY, &params, default_timeout())
            .await
    }

    fn url(&self, method: &str) -> String {
        format!("{}/{method}", self.endpoint_base)
    }

    async fn call<P, R>(&self, method: &str, params: &P, timeout: Duration) -> AppResult<R>
    where
        P: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        let request = self
            .http
            .post(self.url(method))
            .timeout(timeout)
            .json(params);
        self.execute(method, request).await
    }

    /// Shared by every method: send, parse the `{ok, result}` envelope, map errors.
    async fn execute<R: DeserializeOwned>(
        &self,
        method: &str,
        request: reqwest::RequestBuilder,
    ) -> AppResult<R> {
        let response = request
            .send()
            .await
            .map_err(|error| transport_error(method, error))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|error| transport_error(method, error))?;

        let envelope: ApiResponse<R> = match serde_json::from_slice(&body) {
            Ok(envelope) => envelope,
            Err(_) if status.is_server_error() => {
                return Err(AppError::new(
                    ErrorCode::TelegramUnreachable,
                    format!("{method}: HTTP {}", status.as_u16()),
                ));
            }
            Err(error) => {
                return Err(AppError::new(
                    ErrorCode::TelegramApi,
                    format!(
                        "{method}: unexpected response (HTTP {}): {error}",
                        status.as_u16()
                    ),
                ));
            }
        };
        if envelope.ok {
            return envelope.result.ok_or_else(|| {
                AppError::new(ErrorCode::TelegramApi, format!("{method}: missing result"))
            });
        }
        let error_code = envelope.error_code.unwrap_or(i64::from(status.as_u16()));
        let description = envelope.description.unwrap_or_default();
        Err(api_error(method, error_code, &description))
    }
}

#[async_trait]
impl ChatMessenger for TelegramApiClient {
    async fn send_text(&self, chat_id: i64, text: &str) -> AppResult<i64> {
        self.send_message(chat_id, text, None)
            .await
            .map(|message| message.message_id)
    }

    async fn send_with_buttons(
        &self,
        chat_id: i64,
        text: &str,
        rows: &[Vec<InlineButton>],
    ) -> AppResult<i64> {
        self.send_message(chat_id, text, Some(rows))
            .await
            .map(|message| message.message_id)
    }

    async fn edit_text(&self, chat_id: i64, message_id: i64, text: &str) -> AppResult<()> {
        self.edit_message_text(chat_id, message_id, text).await
    }

    async fn send_document(
        &self,
        chat_id: i64,
        file_name: &str,
        content: &[u8],
        caption: &str,
    ) -> AppResult<()> {
        TelegramApiClient::send_document(self, chat_id, file_name, content, caption)
            .await
            .map(|_| ())
    }
}

fn default_timeout() -> Duration {
    Duration::from_secs(REQUEST_TIMEOUT_SECONDS)
}

fn api_error(method: &str, error_code: i64, description: &str) -> AppError {
    let code = match error_code {
        API_ERROR_UNAUTHORIZED | API_ERROR_NOT_FOUND => ErrorCode::TelegramUnauthorized,
        API_ERROR_CONFLICT => ErrorCode::TelegramConflict,
        _ => ErrorCode::TelegramApi,
    };
    AppError::new(code, format!("{method}: {error_code} {description}"))
}

fn transport_error(method: &str, error: reqwest::Error) -> AppError {
    let error = error.without_url();
    AppError::new(
        ErrorCode::TelegramUnreachable,
        format!(
            "{method}: {error} (timeout={}, connect={})",
            error.is_timeout(),
            error.is_connect()
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_bot_api_error_codes() {
        assert_eq!(
            api_error("getMe", 401, "Unauthorized").code(),
            ErrorCode::TelegramUnauthorized
        );
        assert_eq!(
            api_error("getMe", 404, "Not Found").code(),
            ErrorCode::TelegramUnauthorized
        );
        assert_eq!(
            api_error("getUpdates", 409, "Conflict").code(),
            ErrorCode::TelegramConflict
        );
        assert_eq!(
            api_error("sendMessage", 400, "Bad Request").code(),
            ErrorCode::TelegramApi
        );
    }

    #[test]
    fn request_shapes() {
        let params = GetUpdatesParams {
            offset: None,
            timeout: 30,
            allowed_updates: ALLOWED_UPDATES,
        };
        let json = serde_json::to_value(&params).unwrap();
        assert!(json.get("offset").is_none());
        assert_eq!(json["allowed_updates"][1], "callback_query");

        let buttons = [vec![InlineButton::new("Approve", "ap:1:y")]];
        let markup = InlineKeyboardMarkupDto {
            inline_keyboard: buttons
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|b| InlineKeyboardButtonDto {
                            text: &b.text,
                            callback_data: &b.callback_data,
                        })
                        .collect()
                })
                .collect(),
        };
        let message = SendMessageParams {
            chat_id: 1,
            text: "t",
            reply_markup: Some(markup),
        };
        let json = serde_json::to_value(&message).unwrap();
        assert_eq!(
            json["reply_markup"]["inline_keyboard"][0][0]["callback_data"],
            "ap:1:y"
        );
        let plain = SendMessageParams {
            chat_id: 1,
            text: "t",
            reply_markup: None,
        };
        assert!(
            serde_json::to_value(&plain)
                .unwrap()
                .get("reply_markup")
                .is_none()
        );
    }
}
