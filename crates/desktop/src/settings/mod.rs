//! Settings screen: form state, status, view and its cards.

mod components;
mod form;
mod general;
mod projects;
mod status;
mod telegram;
mod view;

pub use form::SettingsForm;
pub use status::{Connection, StatusLine};
pub use view::{SettingsView, render};
