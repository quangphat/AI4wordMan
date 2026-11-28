use sha2::{Digest, Sha256};

use crate::constants::sessions::{SESSION_FINGERPRINT_CHARS, SESSION_FINGERPRINT_HEX_LEN};

/// Identity of a chat session, derived from its first user message.
///
/// The same function is applied to the prompt we submit and to the first user
/// message read back from the Provider UI, so formatting differences (Markdown
/// rendering, whitespace, case) do not matter. Only the hash is persisted, never
/// the prompt itself (L3 §2.3).
pub fn session_fingerprint(first_message: &str) -> Option<String> {
    let normalized: String = first_message
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .take(SESSION_FINGERPRINT_CHARS)
        .collect();
    if normalized.is_empty() {
        return None;
    }
    let digest = Sha256::digest(normalized.as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    Some(hex[..SESSION_FINGERPRINT_HEX_LEN].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_formatting_and_case() {
        let submitted = session_fingerprint("Fix the `parser`,\nthen run tests!");
        let rendered = session_fingerprint("fix the parser then run tests");
        assert!(submitted.is_some());
        assert_eq!(submitted, rendered);
        assert_ne!(submitted, session_fingerprint("Fix the lexer"));
    }

    #[test]
    fn similar_prompts_with_a_long_common_prefix_differ() {
        let base = "Reply with exactly this text and nothing else, without using any tools: ";
        assert_ne!(
            session_fingerprint(&format!("{base}AI4WARDMAN E2E OK")),
            session_fingerprint(&format!("{base}AI4WARDMAN ENGINE OK"))
        );
    }

    #[test]
    fn only_long_prefix_matters_and_empty_has_none() {
        let long = "a".repeat(200);
        assert_eq!(
            session_fingerprint(&long),
            session_fingerprint(&format!("{long} trailing"))
        );
        assert_eq!(session_fingerprint("  ...  "), None);
    }
}
