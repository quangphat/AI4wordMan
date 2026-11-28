//! Matching VS Code windows to registered Workspace folders (L3 §6.1).

use ai4wardman_domain::utils::text::path_basename;

use crate::ports::VscodeWindow;

/// VS Code joins title parts with an em dash: `file.rs — project — profile`.
const TITLE_SEPARATOR: &str = " — ";

/// True when the window's active file lives inside the project folder.
pub fn document_matches(window: &VscodeWindow, project_path: &str) -> bool {
    let root = project_path.trim_end_matches('/');
    window.document_path.as_deref().is_some_and(|document| {
        document == root
            || document
                .strip_prefix(root)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// True when one part of the window title is the project folder name.
pub fn title_matches(window: &VscodeWindow, project_path: &str) -> bool {
    let name = path_basename(project_path);
    !name.is_empty()
        && window
            .title
            .split(TITLE_SEPARATOR)
            .any(|part| part.trim() == name)
}

pub fn window_matches(window: &VscodeWindow, project_path: &str) -> bool {
    document_matches(window, project_path) || title_matches(window, project_path)
}

/// Picks the window for a project. `windows` is ordered most recently used
/// first, so the first match wins (L2 §3.5); a match on the active file's
/// path beats a match on the title.
pub fn select_window<'a>(
    windows: &'a [VscodeWindow],
    project_path: &str,
) -> Option<&'a VscodeWindow> {
    windows
        .iter()
        .find(|window| document_matches(window, project_path))
        .or_else(|| {
            windows
                .iter()
                .find(|window| title_matches(window, project_path))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::WindowRef;

    fn window(id: &str, title: &str, document: Option<&str>) -> VscodeWindow {
        VscodeWindow {
            window: WindowRef {
                window_id: id.into(),
                pid: 1,
            },
            title: title.into(),
            document_path: document.map(str::to_string),
        }
    }

    #[test]
    fn prefers_document_match_then_most_recent_title_match() {
        let windows = [
            window("1", "notes.md — app", Some("/other/notes.md")),
            window("2", "main.rs — api", Some("/work/app/src/main.rs")),
            window("3", "app", None),
        ];
        assert_eq!(
            select_window(&windows, "/work/app/").map(|w| w.window.window_id.as_str()),
            Some("2")
        );
        assert_eq!(
            select_window(&windows[..1], "/work/app").map(|w| w.window.window_id.as_str()),
            Some("1")
        );
        assert!(select_window(&windows, "/work/missing").is_none());
    }

    #[test]
    fn document_prefix_must_end_at_a_folder_boundary() {
        let candidate = window("1", "x", Some("/work/app2/main.rs"));
        assert!(!document_matches(&candidate, "/work/app"));
        assert!(document_matches(&candidate, "/work/app2"));
    }
}
