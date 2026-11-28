use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::base::{Entity, VersionedDocument, find_by_id};
use crate::constants::defaults::{
    DEFAULT_GENERATE_POLLING_INTERVAL_SECONDS, DEFAULT_LAUNCH_AT_LOGIN,
};
use crate::constants::storage::{WORKSPACE_CONFIG_FILE_NAME, WORKSPACE_CONFIG_SCHEMA_VERSION};
use crate::constants::validation::{
    MAX_POLLING_INTERVAL_SECONDS, MIN_POLLING_INTERVAL_SECONDS, UPDATE_FEED_URL_SCHEME,
};
use crate::errors::{AppError, AppResult};
use crate::models::workspace::Workspace;

/// Content of `workspaces.json`: every Workspace plus global settings (L3 §3.1).
/// Secrets are never stored here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub schema_version: u32,
    #[serde(default)]
    pub workspaces: Vec<Workspace>,
    #[serde(default)]
    pub global_settings: GlobalSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSettings {
    #[serde(default = "default_polling_interval")]
    pub generate_polling_interval_seconds: u64,
    #[serde(default = "default_launch_at_login")]
    pub launch_at_login: bool,
    /// The only Telegram user allowed to control the bot. It is an
    /// identifier, not a secret, so it lives in JSON (L3 §3.4).
    #[serde(default)]
    pub allowed_telegram_user_id: Option<i64>,
    /// HTTPS URL of the update manifest (L2 §3.14). No updates when unset.
    #[serde(default)]
    pub update_feed_url: Option<String>,
}

fn default_polling_interval() -> u64 {
    DEFAULT_GENERATE_POLLING_INTERVAL_SECONDS
}

fn default_launch_at_login() -> bool {
    DEFAULT_LAUNCH_AT_LOGIN
}

impl Default for GlobalSettings {
    fn default() -> Self {
        Self {
            generate_polling_interval_seconds: default_polling_interval(),
            launch_at_login: default_launch_at_login(),
            allowed_telegram_user_id: None,
            update_feed_url: None,
        }
    }
}

impl GlobalSettings {
    pub fn validate(&self) -> AppResult<()> {
        let interval = self.generate_polling_interval_seconds;
        if !(MIN_POLLING_INTERVAL_SECONDS..=MAX_POLLING_INTERVAL_SECONDS).contains(&interval) {
            return Err(AppError::invalid_input(format!(
                "polling interval must be between {MIN_POLLING_INTERVAL_SECONDS} and {MAX_POLLING_INTERVAL_SECONDS} seconds"
            )));
        }
        if matches!(self.allowed_telegram_user_id, Some(id) if id <= 0) {
            return Err(AppError::invalid_input(
                "Telegram user ID must be a positive number",
            ));
        }
        if let Some(url) = &self.update_feed_url
            && !url.starts_with(UPDATE_FEED_URL_SCHEME)
        {
            return Err(AppError::invalid_input(
                "update feed URL must start with https://",
            ));
        }
        Ok(())
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            schema_version: Self::SCHEMA_VERSION,
            workspaces: Vec::new(),
            global_settings: GlobalSettings::default(),
        }
    }
}

impl AppConfig {
    pub fn find_workspace(&self, id: &str) -> Option<&Workspace> {
        find_by_id(&self.workspaces, id)
    }

    pub fn find_workspace_by_alias(&self, alias: &str) -> Option<&Workspace> {
        self.workspaces
            .iter()
            .find(|workspace| workspace.alias.eq_ignore_ascii_case(alias))
    }

    pub fn find_workspace_by_path(&self, project_path: &str) -> Option<&Workspace> {
        let wanted = project_path.trim_end_matches('/');
        self.workspaces
            .iter()
            .find(|workspace| workspace.project_path.trim_end_matches('/') == wanted)
    }

    /// Registered Workspaces in registration order (unregistered ones are hidden).
    pub fn registered_workspaces(&self) -> impl Iterator<Item = &Workspace> {
        self.workspaces
            .iter()
            .filter(|workspace| workspace.registered)
    }
}

impl VersionedDocument for AppConfig {
    const SCHEMA_VERSION: u32 = WORKSPACE_CONFIG_SCHEMA_VERSION;
    const FILE_NAME: &'static str = WORKSPACE_CONFIG_FILE_NAME;

    fn schema_version(&self) -> u32 {
        self.schema_version
    }

    fn validate(&self) -> AppResult<()> {
        self.global_settings.validate()?;
        let mut ids = HashSet::new();
        let mut aliases = HashSet::new();
        for workspace in &self.workspaces {
            workspace.validate()?;
            if !ids.insert(workspace.id()) {
                return Err(AppError::invalid_input("duplicate workspace id"));
            }
            if !aliases.insert(workspace.alias.as_str()) {
                return Err(AppError::invalid_input(format!(
                    "duplicate workspace alias '{}'",
                    workspace.alias
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::ProviderType;

    #[test]
    fn default_config_is_valid() {
        let config = AppConfig::default();
        assert_eq!(config.schema_version, WORKSPACE_CONFIG_SCHEMA_VERSION);
        assert_eq!(config.global_settings.generate_polling_interval_seconds, 30);
        assert!(config.validate().is_ok());
    }

    #[test]
    fn rejects_out_of_range_polling_and_bad_user_id() {
        let mut settings = GlobalSettings {
            generate_polling_interval_seconds: 1,
            ..GlobalSettings::default()
        };
        assert!(settings.validate().is_err());
        settings.generate_polling_interval_seconds = 30;
        settings.allowed_telegram_user_id = Some(-5);
        assert!(settings.validate().is_err());
    }

    #[test]
    fn rejects_duplicate_aliases() {
        let config = AppConfig {
            workspaces: vec![
                Workspace::new("A", "app", "/a", ProviderType::Claude).unwrap(),
                Workspace::new("B", "app", "/b", ProviderType::Claude).unwrap(),
            ],
            ..AppConfig::default()
        };
        assert!(config.validate().is_err());
    }

    #[test]
    fn json_uses_documented_field_names() {
        let json = serde_json::to_value(AppConfig::default()).unwrap();
        assert_eq!(json["schemaVersion"], 1);
        assert_eq!(json["globalSettings"]["generatePollingIntervalSeconds"], 30);
        assert_eq!(json["globalSettings"]["launchAtLogin"], false);
    }
}
