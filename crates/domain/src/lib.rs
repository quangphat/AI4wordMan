//! AI4WardMan domain layer.
//!
//! Pure business model: entities, state machines, enums and constants shared by
//! every other crate. This crate must never depend on macOS APIs, Telegram,
//! file-system details or the Iced UI toolkit (see L3 §1).

pub mod base;
pub mod constants;
pub mod enums;
pub mod errors;
pub mod models;
pub mod utils;

pub use errors::{AppError, AppResult};
