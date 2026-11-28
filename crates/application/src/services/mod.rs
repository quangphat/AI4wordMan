//! Use-case services.

mod access_policy;
mod command_parser;
mod command_router;
mod locks;
mod notifier;
mod settings_service;
mod task_engine;
mod user_context;
mod window_matcher;
mod workspace_service;

pub use access_policy::AccessPolicy;
pub use command_parser::parse_input;
pub use command_router::CommandRouter;
pub use locks::{AutomationLocks, ClipboardGuard, WindowUiGuard};
pub use notifier::{Notifier, failure_reason};
pub use settings_service::{BotCredentials, SettingsService, SettingsSnapshot, SettingsUpdate};
pub use task_engine::{TaskEngine, TaskEngineDeps, TaskRequest};
pub use user_context::UserContext;
pub use window_matcher::{select_window, window_matches};
pub use workspace_service::{DiscoveredWorkspace, WorkspaceService};
