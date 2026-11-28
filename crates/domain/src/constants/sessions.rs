/// Number of alphanumeric characters of the first prompt used to fingerprint
/// a chat session. Long enough that similarly-worded prompts differ (48 was
/// shown to collide in end-to-end tests); only a hash is ever stored.
pub const SESSION_FINGERPRINT_CHARS: usize = 120;

/// Hex characters kept from the SHA-256 digest.
pub const SESSION_FINGERPRINT_HEX_LEN: usize = 24;

/// Chat sessions remembered per Task metadata file (oldest are pruned).
pub const MAX_REMEMBERED_SESSIONS: usize = 50;
