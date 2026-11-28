//! VS Code process discovery through AppKit.

use std::path::PathBuf;

use objc2_app_kit::{NSRunningApplication, NSWorkspace};
use objc2_foundation::NSString;

use crate::constants::vscode::VSCODE_BUNDLE_ID;

/// Running VS Code Stable processes (Insiders has a different bundle id).
pub fn vscode_pids() -> Vec<i32> {
    let bundle_id = NSString::from_str(VSCODE_BUNDLE_ID);
    NSRunningApplication::runningApplicationsWithBundleIdentifier(&bundle_id)
        .iter()
        .filter(|app| !app.isTerminated())
        .map(|app| app.processIdentifier())
        .collect()
}

/// Installed `Visual Studio Code.app`, wherever it lives.
pub fn vscode_bundle_path() -> Option<PathBuf> {
    let bundle_id = NSString::from_str(VSCODE_BUNDLE_ID);
    let url = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&bundle_id)?;
    url.path().map(|path| PathBuf::from(path.to_string()))
}

/// `kill(pid, 0)`: the process exists (EPERM still means it exists).
pub fn is_process_alive(pid: u32) -> bool {
    let Ok(pid) = i32::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 only checks for existence.
    let result = unsafe { libc::kill(pid, 0) };
    result == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}
