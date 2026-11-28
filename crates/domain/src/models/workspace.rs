use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::base::Entity;
use crate::constants::validation::{
    WORKSPACE_ALIAS_EXTRA_CHARS, WORKSPACE_ALIAS_MAX_LEN, WORKSPACE_NAME_MAX_LEN,
};
use crate::enums::ProviderType;
use crate::errors::{AppError, AppResult};
use crate::utils::{ids::new_id, time::now_unix_ms};

/// A registered VS Code project (L3 §2.1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    /// Telegram-friendly short name.
    pub alias: String,
    /// Absolute local path opened in VS Code.
    pub project_path: String,
    pub default_provider: ProviderType,
    #[serde(default)]
    pub preferred_chat: Option<String>,
    #[serde(default)]
    pub interaction_settings: InteractionSettings,
    pub registered_at: i64,
    /// `false` after unregistering: hidden everywhere but kept so the user can
    /// register it again with the same settings (L2 §3.3).
    #[serde(default = "default_registered")]
    pub registered: bool,
}

fn default_registered() -> bool {
    true
}

/// Workspace-level interaction overrides. Fields are added when the
/// corresponding features land (L3 §2.1 "if supported").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionSettings {}

impl Workspace {
    pub fn new(
        name: impl Into<String>,
        alias: impl Into<String>,
        project_path: impl Into<String>,
        default_provider: ProviderType,
    ) -> AppResult<Self> {
        let workspace = Self {
            id: new_id(),
            name: name.into().trim().to_string(),
            alias: alias.into().trim().to_ascii_lowercase(),
            project_path: project_path.into().trim().to_string(),
            default_provider,
            preferred_chat: None,
            interaction_settings: InteractionSettings::default(),
            registered_at: now_unix_ms(),
            registered: true,
        };
        workspace.validate()?;
        Ok(workspace)
    }

    /// Structural validation only; whether the path exists is checked at
    /// Task time by the infrastructure layer (L2 §3.3).
    pub fn validate(&self) -> AppResult<()> {
        if self.name.trim().is_empty() || self.name.chars().count() > WORKSPACE_NAME_MAX_LEN {
            return Err(AppError::invalid_input(format!(
                "workspace name must be 1-{WORKSPACE_NAME_MAX_LEN} characters"
            )));
        }
        if !is_valid_alias(&self.alias) {
            return Err(AppError::invalid_input(format!(
                "workspace alias must be 1-{WORKSPACE_ALIAS_MAX_LEN} characters of a-z, 0-9, '-' or '_'"
            )));
        }
        if !Path::new(&self.project_path).is_absolute() {
            return Err(AppError::invalid_input(
                "workspace project path must be absolute",
            ));
        }
        Ok(())
    }
}

impl Entity for Workspace {
    fn id(&self) -> &str {
        &self.id
    }

    fn created_at(&self) -> i64 {
        self.registered_at
    }
}

fn is_valid_alias(alias: &str) -> bool {
    !alias.is_empty()
        && alias.len() <= WORKSPACE_ALIAS_MAX_LEN
        && alias.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || WORKSPACE_ALIAS_EXTRA_CHARS.contains(&c)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::ErrorCode;

    #[test]
    fn new_workspace_normalizes_alias() {
        let workspace =
            Workspace::new("Example", " My-App ", "/Users/me/app", ProviderType::Claude).unwrap();
        assert_eq!(workspace.alias, "my-app");
        assert!(!workspace.id.is_empty());
    }

    #[test]
    fn rejects_invalid_fields() {
        let cases = [
            ("", "app", "/abs"),
            ("Name", "has space", "/abs"),
            ("Name", "app", "relative/path"),
        ];
        for (name, alias, path) in cases {
            let error = Workspace::new(name, alias, path, ProviderType::Copilot).unwrap_err();
            assert_eq!(
                error.code(),
                ErrorCode::InvalidInput,
                "{name}/{alias}/{path}"
            );
        }
    }
}
