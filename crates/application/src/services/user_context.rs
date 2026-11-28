use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

use ai4wardman_domain::enums::{ProviderType, RegistrationStep};

/// Runtime conversation state of the single authorized user (not persisted).
#[derive(Default)]
pub struct UserContext {
    state: Mutex<ContextState>,
}

#[derive(Default)]
struct ContextState {
    active_workspace_id: Option<String>,
    provider_overrides: HashMap<String, ProviderType>,
    registration: Option<RegistrationStep>,
    new_session_armed: bool,
}

impl UserContext {
    fn state(&self) -> MutexGuard<'_, ContextState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn active_workspace_id(&self) -> Option<String> {
        self.state().active_workspace_id.clone()
    }

    pub fn set_active_workspace(&self, workspace_id: impl Into<String>) {
        self.state().active_workspace_id = Some(workspace_id.into());
    }

    /// `/ai` override for subsequent Tasks of a Workspace (L3 §4).
    pub fn provider_override(&self, workspace_id: &str) -> Option<ProviderType> {
        self.state().provider_overrides.get(workspace_id).copied()
    }

    pub fn set_provider_override(&self, workspace_id: impl Into<String>, provider: ProviderType) {
        self.state()
            .provider_overrides
            .insert(workspace_id.into(), provider);
    }

    pub fn registration_step(&self) -> Option<RegistrationStep> {
        self.state().registration.clone()
    }

    pub fn set_registration_step(&self, step: Option<RegistrationStep>) {
        self.state().registration = step;
    }

    /// `/new` without text: the next message starts a new session.
    pub fn arm_new_session(&self) {
        self.state().new_session_armed = true;
    }

    pub fn take_new_session_armed(&self) -> bool {
        std::mem::take(&mut self.state().new_session_armed)
    }
}
