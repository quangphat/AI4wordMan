use std::sync::Arc;

use ai4wardman_domain::constants::validation::{BOT_TOKEN_SECRET_MIN_LEN, BOT_TOKEN_SEPARATOR};
use ai4wardman_domain::enums::{ErrorCode, SecretKey};
use ai4wardman_domain::models::AppConfig;
use ai4wardman_domain::{AppError, AppResult};

use crate::ports::{DocumentRepository, LoginItemManager, SecretStore};

/// What the Settings UI shows. The Bot Token itself is never exposed, only
/// whether one is stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsSnapshot {
    pub has_bot_token: bool,
    pub allowed_telegram_user_id: Option<i64>,
    pub generate_polling_interval_seconds: u64,
    pub launch_at_login: bool,
    pub update_feed_url: Option<String>,
}

/// Settings submitted from the Desktop UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsUpdate {
    /// `None` keeps the currently stored token.
    pub bot_token: Option<String>,
    pub allowed_telegram_user_id: i64,
    pub generate_polling_interval_seconds: u64,
    pub launch_at_login: bool,
    /// `None` disables automatic updates.
    pub update_feed_url: Option<String>,
}

/// Everything the Telegram gateway needs to start.
#[derive(Clone, PartialEq, Eq)]
pub struct BotCredentials {
    pub bot_token: String,
    pub allowed_user_id: i64,
}

/// Configuration use cases: JSON settings + Keychain secrets (L1 §4, L3 §3).
pub struct SettingsService {
    config: Arc<dyn DocumentRepository<AppConfig>>,
    secrets: Arc<dyn SecretStore>,
    login_item: Option<Arc<dyn LoginItemManager>>,
}

impl SettingsService {
    pub fn new(
        config: Arc<dyn DocumentRepository<AppConfig>>,
        secrets: Arc<dyn SecretStore>,
    ) -> Self {
        Self {
            config,
            secrets,
            login_item: None,
        }
    }

    /// Enables the launch-at-login option (macOS LaunchAgent in v1).
    pub fn with_login_item(mut self, login_item: Arc<dyn LoginItemManager>) -> Self {
        self.login_item = Some(login_item);
        self
    }

    /// Current configuration; defaults when the file does not exist yet.
    pub fn load_config(&self) -> AppResult<AppConfig> {
        Ok(self.config.load()?.unwrap_or_default())
    }

    pub fn snapshot(&self) -> AppResult<SettingsSnapshot> {
        let config = self.load_config()?;
        Ok(SettingsSnapshot {
            has_bot_token: self.bot_token()?.is_some(),
            allowed_telegram_user_id: config.global_settings.allowed_telegram_user_id,
            generate_polling_interval_seconds: config
                .global_settings
                .generate_polling_interval_seconds,
            launch_at_login: config.global_settings.launch_at_login,
            update_feed_url: config.global_settings.update_feed_url,
        })
    }

    pub fn bot_token(&self) -> AppResult<Option<String>> {
        self.secrets.read(SecretKey::TelegramBotToken)
    }

    pub fn bot_credentials(&self) -> AppResult<BotCredentials> {
        let bot_token = self.bot_token()?.ok_or_else(|| {
            AppError::new(
                ErrorCode::BotTokenMissing,
                "Telegram Bot Token is not configured",
            )
        })?;
        let allowed_user_id = self
            .load_config()?
            .global_settings
            .allowed_telegram_user_id
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::AllowedUserMissing,
                    "allowed Telegram User ID is not configured",
                )
            })?;
        Ok(BotCredentials {
            bot_token,
            allowed_user_id,
        })
    }

    /// Validates everything first, then writes the token (the step most likely
    /// to fail, e.g. Keychain access denied) before the JSON configuration.
    pub fn save(&self, update: SettingsUpdate) -> AppResult<()> {
        let token = update
            .bot_token
            .as_deref()
            .map(str::trim)
            .filter(|token| !token.is_empty());
        if let Some(token) = token {
            validate_bot_token_format(token)?;
        }

        let current = self.load_config()?.global_settings;
        let mut pending = current.clone();
        pending.allowed_telegram_user_id = Some(update.allowed_telegram_user_id);
        pending.generate_polling_interval_seconds = update.generate_polling_interval_seconds;
        pending.launch_at_login = update.launch_at_login;
        pending.update_feed_url = update
            .update_feed_url
            .map(|url| url.trim().to_string())
            .filter(|url| !url.is_empty());
        pending.validate()?;

        if let Some(token) = token {
            self.secrets.write(SecretKey::TelegramBotToken, token)?;
        }
        if pending.launch_at_login != current.launch_at_login
            && let Some(login_item) = &self.login_item
        {
            login_item.set_enabled(pending.launch_at_login)?;
        }
        self.config.update(&mut |config| {
            config.global_settings = pending.clone();
            Ok(())
        })?;
        Ok(())
    }
}

/// Shape check only (`<numeric bot id>:<secret>`); Telegram is the authority.
fn validate_bot_token_format(token: &str) -> AppResult<()> {
    let valid = token
        .split_once(BOT_TOKEN_SEPARATOR)
        .is_some_and(|(bot_id, secret)| {
            !bot_id.is_empty()
                && bot_id.chars().all(|c| c.is_ascii_digit())
                && secret.len() >= BOT_TOKEN_SECRET_MIN_LEN
                && secret
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        });
    if valid {
        Ok(())
    } else {
        Err(AppError::invalid_input(
            "Bot Token format looks wrong (expected <digits>:<secret> from @BotFather)",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{InMemoryRepository, InMemorySecretStore};

    const VALID_TOKEN: &str = "123456789:AAH-abcdefghijklmnopqrstuvwxyz_0123";

    fn service() -> (SettingsService, Arc<InMemorySecretStore>) {
        let secrets = Arc::new(InMemorySecretStore::default());
        let service = SettingsService::new(
            Arc::new(InMemoryRepository::<AppConfig>::default()),
            secrets.clone(),
        );
        (service, secrets)
    }

    fn update(token: Option<&str>, user: i64, interval: u64) -> SettingsUpdate {
        SettingsUpdate {
            bot_token: token.map(str::to_string),
            allowed_telegram_user_id: user,
            generate_polling_interval_seconds: interval,
            launch_at_login: false,
            update_feed_url: None,
        }
    }

    #[test]
    fn fresh_install_has_no_credentials() {
        let (service, _) = service();
        let snapshot = service.snapshot().unwrap();
        assert!(!snapshot.has_bot_token);
        assert_eq!(snapshot.allowed_telegram_user_id, None);
        assert_eq!(snapshot.generate_polling_interval_seconds, 30);
        assert_eq!(
            service.bot_credentials().err().map(|e| e.code()),
            Some(ErrorCode::BotTokenMissing)
        );
    }

    #[test]
    fn save_stores_token_in_secret_store_and_settings_in_config() {
        let (service, secrets) = service();
        service.save(update(Some(VALID_TOKEN), 42, 15)).unwrap();

        assert_eq!(
            secrets.get(SecretKey::TelegramBotToken).as_deref(),
            Some(VALID_TOKEN)
        );
        let credentials = service.bot_credentials().unwrap();
        assert_eq!(credentials.allowed_user_id, 42);
        assert_eq!(
            service
                .snapshot()
                .unwrap()
                .generate_polling_interval_seconds,
            15
        );
    }

    #[test]
    fn empty_token_keeps_existing_one() {
        let (service, secrets) = service();
        service.save(update(Some(VALID_TOKEN), 42, 30)).unwrap();
        service.save(update(Some("  "), 43, 30)).unwrap();
        assert_eq!(
            secrets.get(SecretKey::TelegramBotToken).as_deref(),
            Some(VALID_TOKEN)
        );
        assert_eq!(service.bot_credentials().unwrap().allowed_user_id, 43);
    }

    #[test]
    fn invalid_input_writes_nothing() {
        let (service, secrets) = service();
        assert!(service.save(update(Some("not-a-token"), 42, 30)).is_err());
        assert!(service.save(update(Some(VALID_TOKEN), 42, 1)).is_err());
        assert!(service.save(update(Some(VALID_TOKEN), 0, 30)).is_err());
        assert!(secrets.get(SecretKey::TelegramBotToken).is_none());
        assert_eq!(service.snapshot().unwrap().allowed_telegram_user_id, None);
    }
}
