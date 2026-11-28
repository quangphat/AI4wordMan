use ai4wardman_domain::AppResult;

/// Optional launch at login (L2 §4).
pub trait LoginItemManager: Send + Sync {
    fn set_enabled(&self, enabled: bool) -> AppResult<()>;
}
