//! Parsing of raw form text. Range/business rules stay in the domain layer.

use crate::constants::labels::{ERROR_POLLING_INVALID, ERROR_USER_ID_INVALID};

pub fn parse_user_id(raw: &str) -> Result<i64, &'static str> {
    raw.trim()
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or(ERROR_USER_ID_INVALID)
}

pub fn parse_seconds(raw: &str) -> Result<u64, &'static str> {
    raw.trim().parse::<u64>().map_err(|_| ERROR_POLLING_INVALID)
}

/// `None` when the field is blank (meaning "keep the stored value").
pub fn optional_text(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_id_must_be_positive_integer() {
        assert_eq!(parse_user_id(" 123456 "), Ok(123_456));
        assert!(parse_user_id("0").is_err());
        assert!(parse_user_id("-4").is_err());
        assert!(parse_user_id("abc").is_err());
    }

    #[test]
    fn seconds_and_optional_text() {
        assert_eq!(parse_seconds("30"), Ok(30));
        assert!(parse_seconds("3.5").is_err());
        assert_eq!(optional_text("   "), None);
        assert_eq!(optional_text(" x ").as_deref(), Some("x"));
    }
}
