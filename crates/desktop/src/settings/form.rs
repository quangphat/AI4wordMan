use ai4wardman_application::services::{SettingsSnapshot, SettingsUpdate};
use ai4wardman_domain::constants::defaults::DEFAULT_PROVIDER;
use ai4wardman_domain::enums::ProviderType;

use crate::constants::labels::ERROR_TELEGRAM_FIRST;
use crate::infrastructures::validators::{optional_text, parse_seconds, parse_user_id};

/// Raw text of the Settings form fields.
///
/// The Telegram and General cards are saved separately: each save takes its
/// own fields from the form and the other card's values as last saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsForm {
    /// Always starts empty: the stored token is never shown again.
    pub bot_token: String,
    pub allowed_user_id: String,
    pub polling_interval: String,
    pub launch_at_login: bool,
    pub update_feed_url: String,
    pub new_workspace_path: String,
    pub new_workspace_provider: ProviderType,
}

impl Default for SettingsForm {
    fn default() -> Self {
        Self {
            bot_token: String::new(),
            allowed_user_id: String::new(),
            polling_interval: String::new(),
            launch_at_login: false,
            update_feed_url: String::new(),
            new_workspace_path: String::new(),
            new_workspace_provider: DEFAULT_PROVIDER,
        }
    }
}

impl SettingsForm {
    pub fn from_snapshot(snapshot: &SettingsSnapshot) -> Self {
        let mut form = Self::default();
        form.reset_telegram(snapshot);
        form.reset_general(snapshot);
        form
    }

    /// Discards Telegram edits.
    pub fn reset_telegram(&mut self, saved: &SettingsSnapshot) {
        self.bot_token.clear();
        self.allowed_user_id = saved
            .allowed_telegram_user_id
            .map(|id| id.to_string())
            .unwrap_or_default();
    }

    /// Discards General edits.
    pub fn reset_general(&mut self, saved: &SettingsSnapshot) {
        self.polling_interval = saved.generate_polling_interval_seconds.to_string();
        self.launch_at_login = saved.launch_at_login;
        self.update_feed_url = saved.update_feed_url.clone().unwrap_or_default();
    }

    /// Whether the General card differs from what is saved.
    pub fn general_changed(&self, saved: &SettingsSnapshot) -> bool {
        self.polling_interval.trim() != saved.generate_polling_interval_seconds.to_string()
            || self.launch_at_login != saved.launch_at_login
            || optional_text(&self.update_feed_url) != saved.update_feed_url
    }

    /// Telegram card from the form, General as saved.
    pub fn telegram_update(
        &self,
        saved: &SettingsSnapshot,
    ) -> Result<SettingsUpdate, &'static str> {
        Ok(SettingsUpdate {
            bot_token: optional_text(&self.bot_token),
            allowed_telegram_user_id: parse_user_id(&self.allowed_user_id)?,
            generate_polling_interval_seconds: saved.generate_polling_interval_seconds,
            launch_at_login: saved.launch_at_login,
            update_feed_url: saved.update_feed_url.clone(),
        })
    }

    /// General card from the form, Telegram as saved (the token is kept).
    pub fn general_update(&self, saved: &SettingsSnapshot) -> Result<SettingsUpdate, &'static str> {
        Ok(SettingsUpdate {
            bot_token: None,
            allowed_telegram_user_id: saved.allowed_telegram_user_id.ok_or(ERROR_TELEGRAM_FIRST)?,
            generate_polling_interval_seconds: parse_seconds(&self.polling_interval)?,
            launch_at_login: self.launch_at_login,
            update_feed_url: optional_text(&self.update_feed_url),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> SettingsSnapshot {
        SettingsSnapshot {
            has_bot_token: true,
            allowed_telegram_user_id: Some(42),
            generate_polling_interval_seconds: 30,
            launch_at_login: true,
            update_feed_url: None,
        }
    }

    #[test]
    fn snapshot_round_trips_without_changes() {
        let form = SettingsForm::from_snapshot(&saved());
        assert!(form.bot_token.is_empty());
        assert!(!form.general_changed(&saved()));
        let update = form.telegram_update(&saved()).unwrap();
        assert_eq!(update.bot_token, None);
        assert_eq!(update.allowed_telegram_user_id, 42);
        assert_eq!(update.generate_polling_interval_seconds, 30);
        assert!(update.launch_at_login);
        assert_eq!(update.update_feed_url, None);
    }

    #[test]
    fn each_card_saves_only_its_own_edits() {
        let mut form = SettingsForm::from_snapshot(&saved());
        form.allowed_user_id = "7".into();
        form.polling_interval = "60".into();
        assert!(form.general_changed(&saved()));

        let telegram = form.telegram_update(&saved()).unwrap();
        assert_eq!(telegram.allowed_telegram_user_id, 7);
        assert_eq!(telegram.generate_polling_interval_seconds, 30);

        let general = form.general_update(&saved()).unwrap();
        assert_eq!(general.allowed_telegram_user_id, 42);
        assert_eq!(general.generate_polling_interval_seconds, 60);
        assert_eq!(general.bot_token, None);
    }

    #[test]
    fn general_needs_telegram_first_and_resets_cleanly() {
        let unconfigured = SettingsSnapshot {
            allowed_telegram_user_id: None,
            ..saved()
        };
        let mut form = SettingsForm::from_snapshot(&unconfigured);
        assert_eq!(
            form.general_update(&unconfigured),
            Err(ERROR_TELEGRAM_FIRST)
        );

        form.launch_at_login = false;
        form.bot_token = "secret".into();
        form.reset_general(&unconfigured);
        form.reset_telegram(&unconfigured);
        assert!(form.launch_at_login);
        assert!(form.bot_token.is_empty());
    }
}
