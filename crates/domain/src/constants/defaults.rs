use crate::enums::ProviderType;

/// Global generation-state polling interval (L1 §5.3, L2 §3.8).
pub const DEFAULT_GENERATE_POLLING_INTERVAL_SECONDS: u64 = 30;

/// Launch-at-login is opt-in (L2 §4).
pub const DEFAULT_LAUNCH_AT_LOGIN: bool = false;

/// Provider pre-selected when registering a new Workspace.
pub const DEFAULT_PROVIDER: ProviderType = ProviderType::Claude;
