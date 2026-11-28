//! Domain entities and persisted documents (L3 §2, §3).

mod app_config;
mod approval;
mod session;
mod task;
mod task_metadata;
mod workspace;

pub use app_config::{AppConfig, GlobalSettings};
pub use approval::ApprovalRequest;
pub use session::ChatSession;
pub use task::Task;
pub use task_metadata::TaskMetadataDocument;
pub use workspace::{InteractionSettings, Workspace};
