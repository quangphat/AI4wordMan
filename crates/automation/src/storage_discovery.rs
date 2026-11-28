//! Folder discovery from VS Code's `storage.json` (cross-platform, pure).
//!
//! `backupWorkspaces.folders` and `windowsState` list the folders of the
//! currently/recently open windows with their full paths, which window titles
//! do not contain.

use serde_json::Value;

use crate::constants::vscode::FILE_URI_PREFIX;

pub fn workspace_paths_from_storage(json: &str) -> Vec<String> {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let mut uris: Vec<&str> = Vec::new();
    if let Some(folders) = root
        .pointer("/backupWorkspaces/folders")
        .and_then(Value::as_array)
    {
        uris.extend(
            folders
                .iter()
                .filter_map(|f| f.get("folderUri").and_then(Value::as_str)),
        );
    }
    if let Some(folder) = root
        .pointer("/windowsState/lastActiveWindow/folder")
        .and_then(Value::as_str)
    {
        uris.push(folder);
    }
    if let Some(windows) = root
        .pointer("/windowsState/openedWindows")
        .and_then(Value::as_array)
    {
        uris.extend(
            windows
                .iter()
                .filter_map(|w| w.get("folder").and_then(Value::as_str)),
        );
    }
    let mut paths: Vec<String> = uris.into_iter().filter_map(file_uri_to_path).collect();
    paths.sort();
    paths.dedup();
    paths
}

/// `file:///Users/me/My%20App` → `/Users/me/My App` (other schemes → None).
pub fn file_uri_to_path(uri: &str) -> Option<String> {
    let encoded = uri.strip_prefix(FILE_URI_PREFIX)?;
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let Ok(byte) =
                u8::from_str_radix(std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?, 16)
        {
            decoded.push(byte);
            index += 3;
            continue;
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    let path = String::from_utf8(decoded).ok()?;
    let path = if path.len() > 1 {
        path.trim_end_matches('/').to_string()
    } else {
        path
    };
    path.starts_with('/').then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_file_uris() {
        assert_eq!(
            file_uri_to_path("file:///Volumes/Lampard/My%20App/").as_deref(),
            Some("/Volumes/Lampard/My App")
        );
        assert_eq!(file_uri_to_path("vscode-remote://ssh/x"), None);
        assert_eq!(
            file_uri_to_path("file:///Users/me/caf%C3%A9").as_deref(),
            Some("/Users/me/café")
        );
    }

    #[test]
    fn collects_folders_from_storage_json() {
        let json = r#"{
            "backupWorkspaces": {"folders": [{"folderUri": "file:///work/a"}, {"folderUri": "file:///work/b"}]},
            "windowsState": {
                "lastActiveWindow": {"folder": "file:///work/a"},
                "openedWindows": [{"folder": "file:///work/c"}, {"workspaceIdentifier": {}}]
            }
        }"#;
        assert_eq!(
            workspace_paths_from_storage(json),
            ["/work/a", "/work/b", "/work/c"]
        );
        assert!(workspace_paths_from_storage("not json").is_empty());
    }
}
