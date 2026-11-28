/// Telegram allowlist (FR-002, L2 §6).
///
/// Only the configured user, in a private chat with the bot, is authorized.
/// Requiring a private chat keeps task results from leaking into
/// group chats even when the owner is the sender. With no configured user,
/// nobody is authorized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccessPolicy {
    allowed_user_id: Option<i64>,
}

impl AccessPolicy {
    pub fn new(allowed_user_id: Option<i64>) -> Self {
        Self { allowed_user_id }
    }

    pub fn is_authorized(&self, user_id: i64, is_private_chat: bool) -> bool {
        is_private_chat && self.allowed_user_id == Some(user_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_configured_user_in_private_chat_is_authorized() {
        let policy = AccessPolicy::new(Some(42));
        assert!(policy.is_authorized(42, true));
        assert!(!policy.is_authorized(42, false));
        assert!(!policy.is_authorized(7, true));
    }

    #[test]
    fn nobody_is_authorized_without_configuration() {
        assert!(!AccessPolicy::new(None).is_authorized(42, true));
    }
}
