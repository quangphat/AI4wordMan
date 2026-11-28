//! Automatic updates (L2 §3.14, L3 §13).
//!
//! The feed URL points to a JSON manifest:
//! `{"version":"0.2.0","url":"https://…/AI4WardMan-0.2.0.zip","sha256":"<hex>"}`.
//! The archive is downloaded immediately, verified, and installed only when no
//! Task is active and no approval is pending. Then AI4WardMan alone restarts
//! (VS Code is not reopened and old Tasks are not restored by the update).

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::utils::time::now_unix_ms;
use ai4wardman_domain::{AppError, AppResult};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::sync::watch;

use crate::constants::update::{
    APP_BUNDLE_EXTENSION, BACKUP_BUNDLE_MARKER, DITTO_BINARY, DOWNLOAD_TIMEOUT_SECONDS,
    MANIFEST_TIMEOUT_SECONDS, OPEN_BINARY, RELAUNCH_DELAY_SECONDS, SHELL_BINARY,
    UPDATE_ARCHIVE_EXTENSION, UPDATE_ARCHIVE_PREFIX, UPDATES_DIR_NAME,
};
use crate::persistence::AppPaths;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

pub struct UpdateManager {
    http: reqwest::Client,
    paths: AppPaths,
    current_version: String,
}

impl UpdateManager {
    pub fn new(paths: AppPaths, current_version: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            paths,
            current_version: current_version.into(),
        }
    }

    /// Startup check: download if newer, wait until idle, install, restart.
    pub async fn check_and_install(
        &self,
        feed_url: &str,
        mut busy: watch::Receiver<bool>,
        mut stop: watch::Receiver<bool>,
    ) -> AppResult<()> {
        remove_previous_bundles();
        let manifest = self.fetch_manifest(feed_url).await?;
        if !is_newer(&manifest.version, &self.current_version) {
            return Ok(());
        }
        let archive = self.download(&manifest).await?;
        let Some(bundle) = current_app_bundle() else {
            // Development build (not inside an .app): nothing to replace.
            return Ok(());
        };
        // Defer installation while Tasks or approvals are active.
        tokio::select! {
            _ = stop.changed() => return Ok(()),
            result = busy.wait_for(|busy| !*busy) => {
                result.map_err(|_| update_error("busy signal closed"))?;
            }
        }
        let new_bundle = tokio::task::spawn_blocking(move || install(&archive, &bundle))
            .await
            .map_err(|error| update_error(&format!("installer crashed: {error}")))??;
        relaunch(&new_bundle)
    }

    async fn fetch_manifest(&self, feed_url: &str) -> AppResult<UpdateManifest> {
        let response = self
            .http
            .get(feed_url)
            .timeout(Duration::from_secs(MANIFEST_TIMEOUT_SECONDS))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| update_error(&format!("manifest: {}", error.without_url())))?;
        response
            .json::<UpdateManifest>()
            .await
            .map_err(|error| update_error(&format!("manifest JSON: {}", error.without_url())))
    }

    async fn download(&self, manifest: &UpdateManifest) -> AppResult<PathBuf> {
        if !manifest.url.starts_with("https://") {
            return Err(update_error("download URL must use https"));
        }
        let bytes = self
            .http
            .get(&manifest.url)
            .timeout(Duration::from_secs(DOWNLOAD_TIMEOUT_SECONDS))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| update_error(&format!("download: {}", error.without_url())))?
            .bytes()
            .await
            .map_err(|error| update_error(&format!("download: {}", error.without_url())))?;
        verify_sha256(&bytes, &manifest.sha256)?;

        let directory = self.paths.data_dir().join(UPDATES_DIR_NAME);
        std::fs::create_dir_all(&directory)
            .map_err(|error| update_error(&format!("cannot create updates folder: {error}")))?;
        let archive = directory.join(format!(
            "{UPDATE_ARCHIVE_PREFIX}{}{UPDATE_ARCHIVE_EXTENSION}",
            sanitize_version(&manifest.version)
        ));
        std::fs::write(&archive, &bytes)
            .map_err(|error| update_error(&format!("cannot save update: {error}")))?;
        Ok(archive)
    }
}

/// `…/AI4WardMan.app` when running from a bundle, else `None`.
pub fn current_app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .find(|path| {
            path.extension()
                .is_some_and(|ext| ext == APP_BUNDLE_EXTENSION)
        })
        .map(Path::to_path_buf)
}

/// Numeric dotted comparison (`0.10.0` > `0.9.3`); pre-release tags are ignored.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    fn parts(version: &str) -> Vec<u64> {
        version
            .trim_start_matches('v')
            .split(['-', '+'])
            .next()
            .unwrap_or_default()
            .split('.')
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    }
    let (mut candidate, mut current) = (parts(candidate), parts(current));
    let len = candidate.len().max(current.len());
    candidate.resize(len, 0);
    current.resize(len, 0);
    candidate > current
}

fn verify_sha256(bytes: &[u8], expected_hex: &str) -> AppResult<()> {
    let actual: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if actual.eq_ignore_ascii_case(expected_hex.trim()) {
        Ok(())
    } else {
        Err(AppError::new(
            ErrorCode::UpdateIntegrity,
            "downloaded update does not match its SHA-256",
        ))
    }
}

fn sanitize_version(version: &str) -> String {
    version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-')
        .collect()
}

/// Extracts the archive next to the current bundle and swaps them, keeping
/// the previous bundle until the next start.
fn install(archive: &Path, bundle: &Path) -> AppResult<PathBuf> {
    let parent = bundle
        .parent()
        .ok_or_else(|| update_error("app bundle has no parent folder"))?;
    let staging = parent.join(format!(".ai4wardman-update-{}", now_unix_ms()));
    let status = Command::new(DITTO_BINARY)
        .arg("-x")
        .arg("-k")
        .arg(archive)
        .arg(&staging)
        .status()
        .map_err(|error| update_error(&format!("cannot run ditto: {error}")))?;
    if !status.success() {
        return Err(update_error("cannot extract update archive"));
    }
    let extracted = std::fs::read_dir(&staging)
        .map_err(|error| update_error(&format!("cannot read update: {error}")))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| {
            path.extension()
                .is_some_and(|ext| ext == APP_BUNDLE_EXTENSION)
        })
        .ok_or_else(|| update_error("update archive contains no .app"))?;

    let backup = PathBuf::from(format!(
        "{}{BACKUP_BUNDLE_MARKER}{}",
        bundle.to_string_lossy(),
        now_unix_ms()
    ));
    std::fs::rename(bundle, &backup)
        .map_err(|error| update_error(&format!("cannot move current app: {error}")))?;
    if let Err(error) = std::fs::rename(&extracted, bundle) {
        // Put the working version back.
        let _ = std::fs::rename(&backup, bundle);
        return Err(update_error(&format!("cannot install new app: {error}")));
    }
    let _ = std::fs::remove_dir_all(&staging);
    Ok(bundle.to_path_buf())
}

fn relaunch(bundle: &Path) -> AppResult<()> {
    let script = format!("sleep {RELAUNCH_DELAY_SECONDS}; {OPEN_BINARY} -n \"$0\"");
    Command::new(SHELL_BINARY)
        .arg("-c")
        .arg(script)
        .arg(bundle)
        .spawn()
        .map_err(|error| update_error(&format!("cannot relaunch: {error}")))?;
    std::process::exit(0);
}

/// Deletes bundles kept by a previous update.
fn remove_previous_bundles() {
    let Some(bundle) = current_app_bundle() else {
        return;
    };
    let (Some(parent), Some(name)) = (bundle.parent(), bundle.file_name()) else {
        return;
    };
    let prefix = format!("{}{BACKUP_BUNDLE_MARKER}", name.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn update_error(detail: &str) -> AppError {
    AppError::new(ErrorCode::UpdateFailed, detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_numerically() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("v1.0", "0.9.9"));
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0-beta", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1"));
    }

    #[test]
    fn verifies_checksum() {
        let expected = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        assert!(verify_sha256(b"hello", expected).is_ok());
        assert_eq!(
            verify_sha256(b"hellO", expected).unwrap_err().code(),
            ErrorCode::UpdateIntegrity
        );
    }

    #[test]
    fn manifest_shape_and_version_sanitizing() {
        let manifest: UpdateManifest = serde_json::from_str(
            r#"{"version":"0.2.0","url":"https://example.com/a.zip","sha256":"ab"}"#,
        )
        .unwrap();
        assert_eq!(manifest.version, "0.2.0");
        assert_eq!(sanitize_version("../0.2.0;rm"), "..0.2.0rm");
    }
}
