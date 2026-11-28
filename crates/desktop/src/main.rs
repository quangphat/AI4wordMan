//! AI4WardMan entry point and composition root.
//!
//! Startup (L2 §10):
//! 1. Load and validate `workspaces.json`; a corrupt file is preserved and stops the app.
//! 2. Load `tasks.json` (a corrupt file is preserved and reported via Telegram).
//! 3. Background runtime: recover interrupted Tasks, then Telegram long polling,
//!    the session monitor, liveness checks and the update check.
//! 4. Menu bar item; the Settings window opens only when configuration is missing.
//!    Startup never opens VS Code or discovers Workspaces by itself.

mod app;
mod constants;
mod infrastructures;
mod settings;
mod tray;

use std::process::ExitCode;
use std::sync::Arc;

use ai4wardman_application::ports::DocumentRepository;
use ai4wardman_application::services::{
    Notifier, SettingsService, TaskEngine, TaskEngineDeps, UserContext, WorkspaceService,
};
use ai4wardman_automation::{platform_automation, request_accessibility_permission};
use ai4wardman_domain::models::{AppConfig, TaskMetadataDocument};
use ai4wardman_domain::{AppError, AppResult};
use ai4wardman_infrastructure::clock::SystemClock;
use ai4wardman_infrastructure::keychain::KeychainSecretStore;
use ai4wardman_infrastructure::logging::{init_error_logger, log_app_error};
use ai4wardman_infrastructure::login_item::LaunchAgentLoginItem;
use ai4wardman_infrastructure::persistence::{AppPaths, JsonFileStore};
use ai4wardman_infrastructure::runtime::{BotRuntime, CoreServices};
use ai4wardman_infrastructure::update::UpdateManager;

fn main() -> ExitCode {
    init_error_logger();
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log_app_error(&error);
            ExitCode::FAILURE
        }
    }
}

fn run() -> AppResult<()> {
    let paths = AppPaths::resolve()?;
    paths.ensure_data_dir()?;

    let config_store = Arc::new(JsonFileStore::<AppConfig>::new(&paths));
    config_store.load()?;
    let task_store = Arc::new(JsonFileStore::<TaskMetadataDocument>::new(&paths));

    // Shows the system dialog when missing; the user grants it manually.
    request_accessibility_permission();
    let automation = platform_automation();

    let settings = Arc::new(
        SettingsService::new(config_store.clone(), Arc::new(KeychainSecretStore::new()))
            .with_login_item(Arc::new(LaunchAgentLoginItem)),
    );
    let notifier = Notifier::new(Arc::new(SystemClock));
    let workspaces = Arc::new(WorkspaceService::new(
        config_store.clone(),
        automation.vscode.clone(),
    ));
    let engine = TaskEngine::new(TaskEngineDeps {
        config: config_store,
        tasks: task_store,
        vscode: automation.vscode,
        chat: automation.chat,
        notifier: notifier.clone(),
    });
    let core = CoreServices {
        settings,
        workspaces,
        engine,
        notifier,
        context: Arc::new(UserContext::default()),
        updates: Arc::new(UpdateManager::new(paths, env!("CARGO_PKG_VERSION"))),
    };

    let bot = BotRuntime::spawn(core.clone())?;
    let ui_result = app::run(core, bot.clone());
    bot.shutdown();
    ui_result.map_err(|error| AppError::internal(format!("desktop UI failed: {error}")))
}
