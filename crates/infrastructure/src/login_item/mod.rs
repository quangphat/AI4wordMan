//! Launch at login via a per-user LaunchAgent (works for ad-hoc signed apps).

use std::path::PathBuf;

use ai4wardman_application::ports::LoginItemManager;
use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::{AppError, AppResult};

use crate::constants::login_item::{
    LAUNCH_AGENT_LABEL, LAUNCH_AGENTS_DIR, OPEN_BINARY, PLIST_EXTENSION,
};
use crate::update::current_app_bundle;

#[derive(Default)]
pub struct LaunchAgentLoginItem;

impl LaunchAgentLoginItem {
    fn plist_path() -> AppResult<PathBuf> {
        let home = dirs::home_dir().ok_or_else(|| {
            AppError::new(
                ErrorCode::DataDirUnavailable,
                "cannot locate the home folder",
            )
        })?;
        Ok(home
            .join(LAUNCH_AGENTS_DIR)
            .join(format!("{LAUNCH_AGENT_LABEL}{PLIST_EXTENSION}")))
    }

    /// `open -a AI4WardMan.app` when bundled, else the binary itself.
    fn program_arguments() -> AppResult<Vec<String>> {
        if let Some(bundle) = current_app_bundle() {
            return Ok(vec![
                OPEN_BINARY.to_string(),
                "-a".to_string(),
                bundle.to_string_lossy().into_owned(),
            ]);
        }
        let exe = std::env::current_exe()
            .map_err(|error| AppError::internal(format!("cannot locate executable: {error}")))?;
        Ok(vec![exe.to_string_lossy().into_owned()])
    }
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub(crate) fn launch_agent_plist(label: &str, arguments: &[String]) -> String {
    let arguments: String = arguments
        .iter()
        .map(|argument| format!("        <string>{}</string>\n", xml_escape(argument)))
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{}</string>
    <key>ProgramArguments</key>
    <array>
{arguments}    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#,
        xml_escape(label)
    )
}

impl LoginItemManager for LaunchAgentLoginItem {
    fn set_enabled(&self, enabled: bool) -> AppResult<()> {
        let path = Self::plist_path()?;
        let io_error = |error: std::io::Error| {
            AppError::new(ErrorCode::StorageIo, format!("launch agent: {error}"))
        };
        if !enabled {
            return match std::fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(error) => Err(io_error(error)),
            };
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(io_error)?;
        }
        let plist = launch_agent_plist(LAUNCH_AGENT_LABEL, &Self::program_arguments()?);
        std::fs::write(&path, plist).map_err(io_error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plist_contains_label_and_escaped_arguments() {
        let plist = launch_agent_plist("com.ai4wardman.app", &["/Apps/A & B.app".to_string()]);
        assert!(plist.contains("<string>com.ai4wardman.app</string>"));
        assert!(plist.contains("<string>/Apps/A &amp; B.app</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>"));
    }
}
