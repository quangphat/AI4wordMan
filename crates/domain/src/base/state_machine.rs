use std::fmt::Debug;

use crate::enums::ErrorCode;
use crate::errors::{AppError, AppResult};
use crate::utils::time::now_unix_ms;

/// Guarded state machine. Implementors declare the allowed transitions and how
/// to store a new state; `transition_to` provides the shared validation logic.
pub trait StateMachine {
    type State: Copy + Eq + Debug;

    fn current_state(&self) -> Self::State;

    /// Transition table of the concrete state machine.
    fn allows(from: Self::State, to: Self::State) -> bool;

    /// Stores `next` and updates bookkeeping fields (e.g. `updated_at`).
    /// Callers should use [`StateMachine::transition_to`] instead.
    fn apply_state(&mut self, next: Self::State, at_unix_ms: i64);

    fn can_transition_to(&self, next: Self::State) -> bool {
        Self::allows(self.current_state(), next)
    }

    fn transition_to(&mut self, next: Self::State) -> AppResult<()> {
        let current = self.current_state();
        if !Self::allows(current, next) {
            return Err(AppError::new(
                ErrorCode::InvalidStateTransition,
                format!("{current:?} -> {next:?} is not allowed"),
            ));
        }
        self.apply_state(next, now_unix_ms());
        Ok(())
    }
}
