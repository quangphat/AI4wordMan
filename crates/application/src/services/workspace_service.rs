//! Workspace registration, selection data and discovery (L2 §3.3).

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use ai4wardman_domain::enums::{ErrorCode, ProviderType};
use ai4wardman_domain::models::{AppConfig, Workspace};
use ai4wardman_domain::utils::text::{path_basename, slugify};
use ai4wardman_domain::utils::time::now_unix_ms;
use ai4wardman_domain::{AppError, AppResult};

use crate::constants::commands::{HOME_ENV_VAR, HOME_PREFIX};
use crate::ports::{DocumentRepository, VscodeController};
use crate::services::window_matcher::window_matches;

/// Fallback alias when a folder name has no usable characters.
const DEFAULT_ALIAS: &str = "workspace";

/// An open VS Code folder offered for registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredWorkspace {
    pub path: String,
    pub name: String,
    pub registered: bool,
}

pub struct WorkspaceService {
    config: Arc<dyn DocumentRepository<AppConfig>>,
    vscode: Arc<dyn VscodeController>,
}

impl WorkspaceService {
    pub fn new(
        config: Arc<dyn DocumentRepository<AppConfig>>,
        vscode: Arc<dyn VscodeController>,
    ) -> Self {
        Self { config, vscode }
    }

    fn load(&self) -> AppResult<AppConfig> {
        Ok(self.config.load()?.unwrap_or_default())
    }

    pub fn list_registered(&self) -> AppResult<Vec<Workspace>> {
        Ok(self.load()?.registered_workspaces().cloned().collect())
    }

    pub fn find(&self, workspace_id: &str) -> AppResult<Workspace> {
        self.load()?
            .find_workspace(workspace_id)
            .filter(|workspace| workspace.registered)
            .cloned()
            .ok_or_else(|| {
                AppError::new(ErrorCode::WorkspaceNotFound, "workspace is not registered")
            })
    }

    /// Normalises a user-typed path and checks it is an existing folder.
    pub fn validate_path(&self, raw_path: &str) -> AppResult<String> {
        let trimmed = raw_path.trim();
        let expanded = match trimmed.strip_prefix(HOME_PREFIX) {
            Some(rest) => std::env::var(HOME_ENV_VAR)
                .map(|home| format!("{}/{rest}", home.trim_end_matches('/')))
                .unwrap_or_else(|_| trimmed.to_string()),
            None => trimmed.to_string(),
        };
        let path = if expanded.len() > 1 {
            expanded.trim_end_matches('/').to_string()
        } else {
            expanded
        };
        if !Path::new(&path).is_absolute() {
            return Err(AppError::invalid_input("workspace path must be absolute"));
        }
        if !Path::new(&path).is_dir() {
            return Err(AppError::new(
                ErrorCode::WorkspacePathMissing,
                "workspace folder does not exist",
            ));
        }
        Ok(path)
    }

    /// Registers a folder, or re-registers a previously unregistered one.
    pub fn register(&self, raw_path: &str, provider: ProviderType) -> AppResult<Workspace> {
        let path = self.validate_path(raw_path)?;
        let mut result = None;
        self.config.update(&mut |config| {
            if let Some(existing) = config
                .workspaces
                .iter_mut()
                .find(|workspace| workspace.project_path.trim_end_matches('/') == path)
            {
                if existing.registered {
                    return Err(AppError::new(
                        ErrorCode::WorkspaceAlreadyRegistered,
                        "folder is already registered",
                    ));
                }
                existing.registered = true;
                existing.default_provider = provider;
                existing.registered_at = now_unix_ms();
                result = Some(existing.clone());
                return Ok(());
            }
            let name = path_basename(&path).to_string();
            let alias = unique_alias(config, &name);
            let workspace = Workspace::new(name, alias, path.clone(), provider)?;
            result = Some(workspace.clone());
            config.workspaces.push(workspace);
            Ok(())
        })?;
        result.ok_or_else(|| AppError::internal("workspace registration produced no result"))
    }

    /// Hides the Workspace but keeps its settings for re-registration (L2 §3.3).
    pub fn unregister(&self, workspace_id: &str) -> AppResult<()> {
        self.edit(workspace_id, |workspace| workspace.registered = false)
    }

    pub fn set_default_provider(
        &self,
        workspace_id: &str,
        provider: ProviderType,
    ) -> AppResult<()> {
        self.edit(workspace_id, |workspace| {
            workspace.default_provider = provider
        })
    }

    fn edit(&self, workspace_id: &str, change: impl Fn(&mut Workspace)) -> AppResult<()> {
        self.config
            .update(&mut |config| {
                let workspace = config
                    .workspaces
                    .iter_mut()
                    .find(|workspace| workspace.id == workspace_id)
                    .ok_or_else(|| {
                        AppError::new(ErrorCode::WorkspaceNotFound, "workspace is not registered")
                    })?;
                change(workspace);
                Ok(())
            })
            .map(|_| ())
    }

    /// Folders open in VS Code right now, on user request only (L1 §5.1).
    pub fn discover(&self) -> AppResult<Vec<DiscoveredWorkspace>> {
        let windows = self.vscode.list_windows()?;
        let config = self.load()?;
        let paths: BTreeSet<String> = self
            .vscode
            .known_workspace_paths()?
            .into_iter()
            .map(|path| path.trim_end_matches('/').to_string())
            .filter(|path| windows.iter().any(|window| window_matches(window, path)))
            .collect();
        Ok(paths
            .into_iter()
            .map(|path| DiscoveredWorkspace {
                name: path_basename(&path).to_string(),
                registered: config
                    .find_workspace_by_path(&path)
                    .is_some_and(|workspace| workspace.registered),
                path,
            })
            .collect())
    }
}

fn unique_alias(config: &AppConfig, name: &str) -> String {
    let base = match slugify(name) {
        slug if slug.is_empty() => DEFAULT_ALIAS.to_string(),
        slug => slug.chars().take(24).collect(),
    };
    let taken = |alias: &str| config.find_workspace_by_alias(alias).is_some();
    if !taken(&base) {
        return base;
    }
    (2..)
        .map(|index| format!("{base}-{index}"))
        .find(|alias| !taken(alias))
        .unwrap_or(base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::{VscodeWindow, WindowRef};
    use crate::test_support::{FakeVscode, InMemoryRepository};

    fn service(vscode: FakeVscode) -> WorkspaceService {
        WorkspaceService::new(
            Arc::new(InMemoryRepository::<AppConfig>::default()),
            Arc::new(vscode),
        )
    }

    fn temp_dir(name: &str) -> String {
        let dir =
            std::env::temp_dir().join(format!("ai4wardman-test-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.to_string_lossy().to_string()
    }

    #[test]
    fn registers_with_unique_alias_and_rejects_duplicates() {
        let service = service(FakeVscode::default());
        let first_dir = temp_dir("my app");
        let first = service
            .register(&format!("{first_dir}/"), ProviderType::Claude)
            .unwrap();
        assert_eq!(first.project_path, first_dir);
        assert!(first.alias.starts_with("ai4wardman-test-my-app"));
        assert_eq!(
            service
                .register(&first_dir, ProviderType::Claude)
                .unwrap_err()
                .code(),
            ErrorCode::WorkspaceAlreadyRegistered
        );
        assert_eq!(
            service
                .register("/definitely/missing", ProviderType::Claude)
                .unwrap_err()
                .code(),
            ErrorCode::WorkspacePathMissing
        );
        assert_eq!(
            service
                .register("relative/path", ProviderType::Claude)
                .unwrap_err()
                .code(),
            ErrorCode::InvalidInput
        );
    }

    #[test]
    fn unregister_hides_and_register_again_restores() {
        let service = service(FakeVscode::default());
        let dir = temp_dir("restore");
        let workspace = service.register(&dir, ProviderType::Claude).unwrap();
        service.unregister(&workspace.id).unwrap();
        assert!(service.list_registered().unwrap().is_empty());
        assert_eq!(
            service.find(&workspace.id).unwrap_err().code(),
            ErrorCode::WorkspaceNotFound
        );
        let again = service.register(&dir, ProviderType::Copilot).unwrap();
        assert_eq!(again.id, workspace.id);
        assert_eq!(again.default_provider, ProviderType::Copilot);
    }

    #[test]
    fn discovery_lists_only_open_folders() {
        let vscode = FakeVscode::default();
        vscode.set_windows(vec![VscodeWindow {
            window: WindowRef {
                window_id: "1".into(),
                pid: 7,
            },
            title: "main.rs — app".into(),
            document_path: Some("/work/app/src/main.rs".into()),
        }]);
        vscode.set_known_paths(vec!["/work/app".into(), "/work/closed".into()]);
        let found = service(vscode).discover().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "/work/app");
        assert!(!found[0].registered);
    }
}
