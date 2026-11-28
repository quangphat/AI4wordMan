use ai4wardman_application::services::failure_reason;
use ai4wardman_domain::AppError;
use ai4wardman_domain::enums::ErrorCode;

use crate::constants::labels::{
    ELLIPSIS, ERROR_KEYCHAIN, ERROR_TELEGRAM_UNREACHABLE, ERROR_TOKEN_REJECTED, HOME_MARK,
    NO_INITIAL,
};

/// User-facing sentence for an error shown in the Settings window.
pub fn describe_error(error: &AppError) -> String {
    match error.code() {
        ErrorCode::TelegramUnauthorized => ERROR_TOKEN_REJECTED.to_string(),
        ErrorCode::TelegramUnreachable => ERROR_TELEGRAM_UNREACHABLE.to_string(),
        ErrorCode::KeychainAccess => format!("{ERROR_KEYCHAIN} ({})", error.detail()),
        ErrorCode::InvalidInput => capitalize(error.detail()),
        ErrorCode::Internal | ErrorCode::StorageIo => error.to_string(),
        code => capitalize(failure_reason(code)),
    }
}

pub fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `~/Projects/app` instead of `/Users/me/Projects/app`, shortened in the
/// middle when longer than `max_chars`.
pub fn display_path(path: &str, home: Option<&str>, max_chars: usize) -> String {
    let relative = home
        .filter(|home| !home.is_empty() && *home != "/")
        .and_then(|home| path.strip_prefix(home.trim_end_matches('/')))
        .filter(|rest| rest.is_empty() || rest.starts_with('/'));
    let shown = match relative {
        Some(rest) => format!("{HOME_MARK}{rest}"),
        None => path.to_string(),
    };
    truncate_middle(&shown, max_chars)
}

/// Keeps both ends of `text`, which carry the most meaning in a path.
pub fn truncate_middle(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars || max_chars == 0 {
        return text.to_string();
    }
    let kept = max_chars - 1;
    let tail = kept / 2;
    let head = kept - tail;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}{ELLIPSIS}{end}")
}

/// First letter or digit of a name, upper-cased, for an avatar.
pub fn initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| NO_INITIAL.to_string())
}

/// Stable index in `0..len` derived from `seed`, so a project keeps its colour.
pub fn stable_index(seed: &str, len: usize) -> usize {
    let hash = seed.bytes().fold(0usize, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(byte as usize)
    });
    hash % len.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_known_codes_to_friendly_text() {
        let error = AppError::new(ErrorCode::TelegramUnauthorized, "getMe: 401 Unauthorized");
        assert_eq!(describe_error(&error), ERROR_TOKEN_REJECTED);
        let error = AppError::invalid_input("polling interval must be between 5 and 3600 seconds");
        assert!(describe_error(&error).starts_with("Polling interval"));
        let error = AppError::new(ErrorCode::WorkspaceAlreadyRegistered, "x");
        assert_eq!(describe_error(&error), "This folder is already registered.");
    }

    #[test]
    fn paths_are_shown_relative_to_home() {
        let home = Some("/Users/me");
        assert_eq!(
            display_path("/Users/me/Projects/app", home, 80),
            "~/Projects/app"
        );
        assert_eq!(display_path("/Users/me", home, 80), "~");
        assert_eq!(display_path("/Users/meow/app", home, 80), "/Users/meow/app");
        assert_eq!(
            display_path("/Volumes/Data/app", home, 80),
            "/Volumes/Data/app"
        );
        assert_eq!(display_path("/Users/me/app", None, 80), "/Users/me/app");
    }

    #[test]
    fn long_text_keeps_both_ends() {
        assert_eq!(truncate_middle("abcdefghij", 7), "abc…hij");
        assert_eq!(truncate_middle("short", 7), "short");
        assert_eq!(truncate_middle("abcdefghij", 7).chars().count(), 7);
    }

    #[test]
    fn avatars_use_a_letter_and_a_stable_colour() {
        assert_eq!(initial("app"), "A");
        assert_eq!(initial("  42-tools"), "4");
        assert_eq!(initial("…"), "?");
        assert_eq!(stable_index("App", 6), stable_index("App", 6));
        assert!(stable_index("App", 6) < 6);
        assert_eq!(stable_index("x", 0), 0);
    }
}
