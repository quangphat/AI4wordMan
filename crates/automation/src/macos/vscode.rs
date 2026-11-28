//! VS Code discovery, launch and liveness on macOS (L3 §6.1, §8).

use std::path::Path;
use std::process::Command;

use ai4wardman_application::ports::{VscodeController, VscodeWindow, WindowRef};
use ai4wardman_domain::enums::{ErrorCode, ProviderType};
use ai4wardman_domain::{AppError, AppResult};

use super::apps::{is_process_alive, vscode_bundle_path, vscode_pids};
use super::ax::{AxElement, is_process_trusted};
use crate::constants::ax::{
    ATTR_DOCUMENT, ATTR_SUBROLE, ATTR_TITLE, ATTR_WINDOWS, SUBROLE_STANDARD_WINDOW,
};
use crate::constants::claude::EXTENSION_DIR_PREFIX as CLAUDE_EXTENSION_PREFIX;
use crate::constants::copilot::{BUILTIN_EXTENSION_PATH, MARKETPLACE_DIR_PREFIX};
use crate::constants::vscode::{
    OPEN_BINARY, STORAGE_JSON_PATH, USER_EXTENSIONS_DIR, VSCODE_BUNDLE_ID,
};
use crate::storage_discovery::{file_uri_to_path, workspace_paths_from_storage};

#[derive(Default)]
pub struct MacVscodeController;

/// AX window elements of all VS Code processes, front-to-back per process.
pub(crate) fn window_elements() -> Vec<(i32, AxElement, AxElement)> {
    let mut found = Vec::new();
    for pid in vscode_pids() {
        let Some(app) = AxElement::application(pid) else {
            continue;
        };
        for window in app.elements(ATTR_WINDOWS) {
            found.push((pid, app.clone(), window));
        }
    }
    found
}

/// Finds the live AX element for a window reference.
pub(crate) fn resolve_window(window: &WindowRef) -> AppResult<(AxElement, AxElement)> {
    let pid = i32::try_from(window.pid)
        .map_err(|_| AppError::new(ErrorCode::WindowClosed, "invalid process id"))?;
    let app = AxElement::application(pid)
        .ok_or_else(|| AppError::new(ErrorCode::ProcessExited, "VS Code process not found"))?;
    app.elements(ATTR_WINDOWS)
        .into_iter()
        .find(|candidate| {
            candidate
                .window_id()
                .is_some_and(|id| id.to_string() == window.window_id)
        })
        .map(|element| (app, element))
        .ok_or_else(|| AppError::new(ErrorCode::WindowClosed, "VS Code window not found"))
}

fn has_dir_with_prefix(directory: &Path, prefix: &str) -> bool {
    std::fs::read_dir(directory)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .any(|entry| entry.file_name().to_string_lossy().starts_with(prefix))
        })
        .unwrap_or(false)
}

impl VscodeController for MacVscodeController {
    fn ensure_permissions(&self) -> AppResult<()> {
        if is_process_trusted() {
            Ok(())
        } else {
            Err(AppError::new(
                ErrorCode::AccessibilityPermissionMissing,
                "Accessibility permission not granted",
            ))
        }
    }

    fn list_windows(&self) -> AppResult<Vec<VscodeWindow>> {
        self.ensure_permissions()?;
        Ok(window_elements()
            .into_iter()
            .filter(|(_, _, window)| {
                window.string(ATTR_SUBROLE).as_deref() == Some(SUBROLE_STANDARD_WINDOW)
            })
            .filter_map(|(pid, _, window)| {
                Some(VscodeWindow {
                    window: WindowRef {
                        window_id: window.window_id()?.to_string(),
                        pid: u32::try_from(pid).ok()?,
                    },
                    title: window.string(ATTR_TITLE).unwrap_or_default(),
                    document_path: window
                        .string(ATTR_DOCUMENT)
                        .as_deref()
                        .and_then(file_uri_to_path),
                })
            })
            .collect())
    }

    fn known_workspace_paths(&self) -> AppResult<Vec<String>> {
        let Some(storage) = dirs::data_dir().map(|dir| dir.join(STORAGE_JSON_PATH)) else {
            return Ok(Vec::new());
        };
        Ok(std::fs::read_to_string(storage)
            .map(|json| workspace_paths_from_storage(&json))
            .unwrap_or_default())
    }

    fn launch_workspace(&self, project_path: &str) -> AppResult<()> {
        if vscode_bundle_path().is_none() {
            return Err(AppError::new(
                ErrorCode::VscodeNotInstalled,
                "VS Code is not installed",
            ));
        }
        let status = Command::new(OPEN_BINARY)
            .args(["-b", VSCODE_BUNDLE_ID])
            .arg(project_path)
            .status()
            .map_err(|error| {
                AppError::new(
                    ErrorCode::VscodeLaunchFailed,
                    format!("cannot run open: {error}"),
                )
            })?;
        if status.success() {
            Ok(())
        } else {
            Err(AppError::new(
                ErrorCode::VscodeLaunchFailed,
                format!("open exited with {status}"),
            ))
        }
    }

    fn is_process_alive(&self, pid: u32) -> bool {
        is_process_alive(pid)
    }

    fn window_exists(&self, window: &WindowRef) -> AppResult<bool> {
        match resolve_window(window) {
            Ok(_) => Ok(true),
            Err(error)
                if matches!(
                    error.code(),
                    ErrorCode::WindowClosed | ErrorCode::ProcessExited
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    fn is_provider_installed(&self, provider: ProviderType) -> bool {
        let user_extensions = dirs::home_dir().map(|home| home.join(USER_EXTENSIONS_DIR));
        match provider {
            ProviderType::Claude => user_extensions
                .is_some_and(|dir| has_dir_with_prefix(&dir, CLAUDE_EXTENSION_PREFIX)),
            ProviderType::Copilot => {
                vscode_bundle_path()
                    .is_some_and(|bundle| bundle.join(BUILTIN_EXTENSION_PATH).is_dir())
                    || user_extensions
                        .is_some_and(|dir| has_dir_with_prefix(&dir, MARKETPLACE_DIR_PREFIX))
            }
        }
    }
}
