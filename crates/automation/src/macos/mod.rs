//! macOS adapters: Accessibility, CGEvent keyboard, NSPasteboard, AppKit.

mod apps;
pub(crate) mod ax;
mod chat;
mod clipboard;
mod input;
mod providers;
mod query;
mod vscode;

pub use chat::MacChatAutomation;
pub use vscode::MacVscodeController;
