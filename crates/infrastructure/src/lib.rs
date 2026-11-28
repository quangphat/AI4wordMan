//! AI4WardMan infrastructure adapters.
//!
//! Implements the application ports against real systems: JSON files,
//! macOS Keychain, Telegram Bot API (long polling), local clock,
//! LaunchAgent login item, automatic updates and Console error logging.
//! Also hosts the background runtime started by the desktop app.

pub mod clock;
pub mod constants;
pub mod keychain;
pub mod logging;
pub mod login_item;
pub mod persistence;
pub mod runtime;
pub mod telegram;
pub mod update;
