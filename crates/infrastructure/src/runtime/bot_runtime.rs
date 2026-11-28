use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use ai4wardman_application::ports::{ChatMessenger, InboundHandler};
use ai4wardman_application::services::{
    AccessPolicy, CommandRouter, Notifier, SettingsService, TaskEngine, UserContext,
    WorkspaceService,
};
use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::{AppError, AppResult};
use tokio::sync::watch;
use tokio::task::JoinHandle as TaskHandle;

use crate::constants::runtime::BOT_RUNTIME_THREAD_NAME;
use crate::logging::log_app_error;
use crate::telegram::{TelegramApiClient, TelegramGateway};
use crate::update::UpdateManager;

/// Long-lived services shared by the runtime and the Settings window.
#[derive(Clone)]
pub struct CoreServices {
    pub settings: Arc<SettingsService>,
    pub workspaces: Arc<WorkspaceService>,
    pub engine: Arc<TaskEngine>,
    pub notifier: Arc<Notifier>,
    pub context: Arc<UserContext>,
    pub updates: Arc<UpdateManager>,
}

/// Starts everything on its own thread + Tokio runtime.
pub struct BotRuntime;

/// Cloneable control handle: reload after settings change, shut down on exit.
#[derive(Clone)]
pub struct BotRuntimeHandle {
    reload: Arc<watch::Sender<u64>>,
    shutdown: Arc<watch::Sender<bool>>,
    thread: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl BotRuntime {
    pub fn spawn(core: CoreServices) -> AppResult<BotRuntimeHandle> {
        let (reload_tx, reload_rx) = watch::channel(0_u64);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        let thread = std::thread::Builder::new()
            .name(BOT_RUNTIME_THREAD_NAME.to_string())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        log_app_error(&AppError::internal(format!(
                            "cannot start bot runtime: {error}"
                        )));
                        return;
                    }
                };
                runtime.block_on(supervise(core, reload_rx, shutdown_rx));
            })
            .map_err(|error| AppError::internal(format!("cannot spawn bot thread: {error}")))?;

        Ok(BotRuntimeHandle {
            reload: Arc::new(reload_tx),
            shutdown: Arc::new(shutdown_tx),
            thread: Arc::new(Mutex::new(Some(thread))),
        })
    }
}

impl BotRuntimeHandle {
    /// Restarts the bot and the monitor with freshly loaded settings.
    pub fn reload(&self) {
        self.reload
            .send_modify(|generation| *generation = generation.wrapping_add(1));
    }

    /// Stops everything and waits for the runtime thread to finish.
    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
        let thread = self
            .thread
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }
}

/// Gateway + monitor started for one configuration generation.
struct Session {
    stop: watch::Sender<bool>,
    tasks: Vec<TaskHandle<()>>,
}

impl Session {
    async fn stop(self) {
        let _ = self.stop.send(true);
        for task in self.tasks {
            let _ = task.await;
        }
    }
}

async fn supervise(
    core: CoreServices,
    mut reload: watch::Receiver<u64>,
    mut shutdown: watch::Receiver<bool>,
) {
    let router: Arc<dyn InboundHandler> = Arc::new(CommandRouter::new(
        core.workspaces.clone(),
        core.engine.clone(),
        core.context.clone(),
        core.notifier.clone() as Arc<dyn ChatMessenger>,
    ));

    // App-lifetime workers.
    tokio::spawn(core.notifier.clone().run_outbox(shutdown.clone()));
    tokio::spawn(core.engine.clone().run_lifecycle_watch(shutdown.clone()));

    let mut first_start = true;
    loop {
        if *shutdown.borrow_and_update() {
            return;
        }
        reload.borrow_and_update();
        let client = configure_notifier(&core);
        if first_start {
            // L2 §10: recover interrupted Tasks before polling starts.
            core.engine.recover().await;
            start_update_check(&core, shutdown.clone());
            first_start = false;
        }
        let session = start_session(&core, client, router.clone());

        tokio::select! {
            _ = reload.changed() => {}
            _ = shutdown.changed() => {}
        }
        session.stop().await;
    }
}

/// Points notifications at the configured bot; returns its client.
fn configure_notifier(core: &CoreServices) -> Option<(Arc<TelegramApiClient>, i64)> {
    let credentials = match core.settings.bot_credentials() {
        Ok(credentials) => credentials,
        Err(error) => {
            // Not configured yet is expected on first launch; the Settings window guides the user.
            if !matches!(
                error.code(),
                ErrorCode::BotTokenMissing | ErrorCode::AllowedUserMissing
            ) {
                log_app_error(&error);
            }
            core.notifier.set_target(None, 0);
            return None;
        }
    };
    match TelegramApiClient::new(&credentials.bot_token) {
        Ok(client) => {
            let client = Arc::new(client);
            core.notifier.set_target(
                Some(client.clone() as Arc<dyn ChatMessenger>),
                credentials.allowed_user_id,
            );
            Some((client, credentials.allowed_user_id))
        }
        Err(error) => {
            log_app_error(&error);
            core.notifier.set_target(None, 0);
            None
        }
    }
}

fn start_session(
    core: &CoreServices,
    client: Option<(Arc<TelegramApiClient>, i64)>,
    router: Arc<dyn InboundHandler>,
) -> Session {
    let (stop, stop_rx) = watch::channel(false);
    let mut tasks = Vec::new();

    let interval = core
        .settings
        .load_config()
        .map(|config| config.global_settings.generate_polling_interval_seconds)
        .unwrap_or_else(|error| {
            log_app_error(&error);
            ai4wardman_domain::constants::defaults::DEFAULT_GENERATE_POLLING_INTERVAL_SECONDS
        });
    tasks.push(tokio::spawn(
        core.engine
            .clone()
            .run_monitor(Duration::from_secs(interval), stop_rx.clone()),
    ));

    if let Some((client, allowed_user_id)) = client {
        let gateway =
            TelegramGateway::new(client, AccessPolicy::new(Some(allowed_user_id)), router);
        tasks.push(tokio::spawn(async move {
            // Errors are already logged by the gateway.
            let _ = gateway.run(stop_rx).await;
        }));
    }
    Session { stop, tasks }
}

fn start_update_check(core: &CoreServices, stop: watch::Receiver<bool>) {
    let feed_url = match core.settings.load_config() {
        Ok(config) => config.global_settings.update_feed_url,
        Err(_) => None,
    };
    let Some(feed_url) = feed_url else {
        return;
    };
    let updates = core.updates.clone();
    let busy = core.engine.subscribe_busy();
    tokio::spawn(async move {
        if let Err(error) = updates.check_and_install(&feed_url, busy, stop).await {
            log_app_error(&error);
        }
    });
}
