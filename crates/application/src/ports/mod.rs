//! Ports: interfaces the application needs from the outside world.
//! Infrastructure and automation crates provide the adapters.

mod automation;
mod chat_messenger;
mod clock;
mod document_repository;
mod inbound_handler;
mod login_item;
mod secret_store;

pub use automation::{
    ChatAutomation, PermissionPrompt, VisibleSession, VscodeController, VscodeWindow, WindowRef,
};
pub use chat_messenger::{ChatMessenger, InlineButton};
pub use clock::Clock;
pub use document_repository::DocumentRepository;
pub use inbound_handler::{InboundContext, InboundHandler};
pub use login_item::LoginItemManager;
pub use secret_store::SecretStore;
