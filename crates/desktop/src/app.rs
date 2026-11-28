//! Iced daemon: menu bar item + on-demand Settings window. Configuration only,
//! no task dashboard (L2 §3.13). Closing the window keeps AI4WardMan running.

use std::time::Duration;

use ai4wardman_application::services::{DiscoveredWorkspace, SettingsSnapshot, SettingsUpdate};
use ai4wardman_domain::enums::ProviderType;
use ai4wardman_domain::models::Workspace;
use ai4wardman_domain::{AppError, AppResult};
use ai4wardman_infrastructure::runtime::{BotRuntimeHandle, CoreServices};
use ai4wardman_infrastructure::telegram::TelegramApiClient;
use iced::theme::Mode;
use iced::{Element, Size, Subscription, Task, Theme, window};

use crate::constants::labels::{
    ERROR_SETTINGS_LOAD_PREFIX, STATUS_CONNECTED_PREFIX, STATUS_PROVIDER_CHANGED,
    STATUS_REGISTERED_PREFIX, STATUS_REMOVED, STATUS_SAVED, STATUS_TELEGRAM_SAVED,
    STATUS_TOKEN_REQUIRED, WINDOW_TITLE,
};
use crate::constants::layout::{WINDOW_HEIGHT, WINDOW_MIN_HEIGHT, WINDOW_MIN_WIDTH, WINDOW_WIDTH};
use crate::constants::tray::TRAY_POLL_MILLIS;
use crate::infrastructures::formatters::describe_error;
use crate::infrastructures::theme::theme_for;
use crate::infrastructures::validators::optional_text;
use crate::settings::{self, Connection, SettingsForm, SettingsView, StatusLine};
use crate::tray::{Tray, TrayAction};

pub fn run(core: CoreServices, bot: BotRuntimeHandle) -> iced::Result {
    iced::daemon(
        move || DesktopApp::boot(core.clone(), bot.clone()),
        DesktopApp::update,
        DesktopApp::view,
    )
    .title(DesktopApp::title)
    .theme(DesktopApp::theme)
    .subscription(DesktopApp::subscription)
    .run()
}

#[derive(Debug, Clone)]
pub enum Message {
    InitTray,
    TrayTick,
    WindowOpened,
    WindowClosed(window::Id),
    ThemeChanged(Mode),
    DismissStatus,
    // Telegram card
    EditTelegram,
    CancelTelegram,
    BotTokenChanged(String),
    AllowedUserIdChanged(String),
    TestConnectionPressed,
    TestConnectionFinished(Result<String, AppError>),
    ConnectionChecked(Result<String, AppError>),
    SaveTelegram,
    // General card
    PollingIntervalChanged(String),
    LaunchAtLoginToggled(bool),
    UpdateFeedChanged(String),
    SaveGeneral,
    RevertGeneral,
    // Projects card
    NewWorkspacePathChanged(String),
    NewWorkspaceProviderSelected(ProviderType),
    RegisterPressed,
    RegisterDiscovered(String),
    DiscoverPressed,
    DiscoverFinished(Result<Vec<DiscoveredWorkspace>, AppError>),
    DismissDiscovered,
    WorkspaceProviderSelected(String, ProviderType),
    RemoveWorkspace(String),
}

struct DesktopApp {
    core: CoreServices,
    bot: BotRuntimeHandle,
    tray: Option<Tray>,
    window: Option<window::Id>,
    theme_mode: Mode,
    home: Option<String>,
    form: SettingsForm,
    /// Settings as last loaded or saved; `None` if they could not be read.
    saved: Option<SettingsSnapshot>,
    editing_telegram: bool,
    connection: Connection,
    testing: bool,
    workspaces: Vec<Workspace>,
    discovered: Option<Vec<DiscoveredWorkspace>>,
    discovering: bool,
    status: Option<StatusLine>,
}

impl DesktopApp {
    fn boot(core: CoreServices, bot: BotRuntimeHandle) -> (Self, Task<Message>) {
        let mut app = Self {
            core,
            bot,
            tray: None,
            window: None,
            theme_mode: Mode::None,
            home: std::env::var("HOME").ok(),
            form: SettingsForm::default(),
            saved: None,
            editing_telegram: false,
            connection: Connection::Unknown,
            testing: false,
            workspaces: Vec::new(),
            discovered: None,
            discovering: false,
            status: None,
        };
        let configured = app.reload();
        // The tray needs the running event loop, so it is created by a message.
        let mut tasks = vec![
            Task::done(Message::InitTray),
            iced::system::theme().map(Message::ThemeChanged),
        ];
        if !configured {
            tasks.push(app.open_window());
        }
        (app, Task::batch(tasks))
    }

    fn configured(&self) -> bool {
        self.saved
            .as_ref()
            .is_some_and(|saved| saved.has_bot_token && saved.allowed_telegram_user_id.is_some())
    }

    /// Reloads settings + workspaces; returns whether the bot is configured.
    fn reload(&mut self) -> bool {
        match self.core.settings.snapshot() {
            Ok(snapshot) => {
                let provider = self.form.new_workspace_provider;
                self.form = SettingsForm::from_snapshot(&snapshot);
                self.form.new_workspace_provider = provider;
                self.saved = Some(snapshot);
                self.editing_telegram = false;
                self.status = None;
                self.refresh_workspaces();
                self.configured()
            }
            Err(error) => {
                self.saved = None;
                self.status = Some(StatusLine::error(format!(
                    "{ERROR_SETTINGS_LOAD_PREFIX}{}",
                    describe_error(&error)
                )));
                false
            }
        }
    }

    fn refresh_workspaces(&mut self) {
        match self.core.workspaces.list_registered() {
            Ok(workspaces) => self.workspaces = workspaces,
            Err(error) => self.status = Some(StatusLine::error(describe_error(&error))),
        }
        if let Some(discovered) = &mut self.discovered {
            for found in discovered.iter_mut() {
                found.registered = self
                    .workspaces
                    .iter()
                    .any(|workspace| workspace.project_path == found.path);
            }
        }
    }

    fn open_window(&mut self) -> Task<Message> {
        if let Some(id) = self.window {
            return window::gain_focus(id);
        }
        self.reload();
        self.discovered = None;
        let (id, opened) = window::open(window::Settings {
            size: Size::new(WINDOW_WIDTH, WINDOW_HEIGHT),
            min_size: Some(Size::new(WINDOW_MIN_WIDTH, WINDOW_MIN_HEIGHT)),
            ..window::Settings::default()
        });
        self.window = Some(id);
        Task::batch([
            opened.map(|_| Message::WindowOpened),
            self.check_connection(),
        ])
    }

    fn title(&self, _window: window::Id) -> String {
        WINDOW_TITLE.to_string()
    }

    fn theme(&self, _window: window::Id) -> Theme {
        theme_for(self.theme_mode)
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::time::every(Duration::from_millis(TRAY_POLL_MILLIS)).map(|_| Message::TrayTick),
            window::close_events().map(Message::WindowClosed),
            iced::system::theme_changes().map(Message::ThemeChanged),
        ])
    }

    fn view(&self, _window: window::Id) -> Element<'_, Message> {
        settings::render(SettingsView {
            form: &self.form,
            saved: self.saved.as_ref(),
            editing_telegram: self.editing_telegram,
            connection: &self.connection,
            testing: self.testing,
            workspaces: &self.workspaces,
            discovered: self.discovered.as_deref(),
            discovering: self.discovering,
            status: self.status.as_ref(),
            home: self.home.as_deref(),
        })
    }

    fn report<T>(&mut self, result: AppResult<T>, success: impl FnOnce(T) -> String) {
        self.status = Some(match result {
            Ok(value) => StatusLine::success(success(value)),
            Err(error) => StatusLine::error(describe_error(&error)),
        });
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::InitTray => match Tray::create() {
                Ok(tray) => self.tray = Some(tray),
                Err(error) => {
                    log::error!("{}", AppError::internal(format!("menu bar item: {error}")));
                    return self.open_window();
                }
            },
            Message::TrayTick => {
                let actions = self.tray.as_ref().map(Tray::poll).unwrap_or_default();
                if actions.contains(&TrayAction::Quit) {
                    return iced::exit();
                }
                if actions.contains(&TrayAction::OpenSettings) {
                    return self.open_window();
                }
            }
            Message::WindowOpened => {}
            Message::WindowClosed(id) => {
                if self.window == Some(id) {
                    self.window = None;
                }
            }
            Message::ThemeChanged(mode) => self.theme_mode = mode,
            Message::DismissStatus => self.status = None,

            Message::EditTelegram => self.editing_telegram = true,
            Message::CancelTelegram => {
                if let Some(saved) = &self.saved {
                    self.form.reset_telegram(saved);
                }
                self.editing_telegram = false;
            }
            Message::BotTokenChanged(value) => self.form.bot_token = value,
            Message::AllowedUserIdChanged(value) => self.form.allowed_user_id = value,
            Message::TestConnectionPressed => return self.test_connection(),
            Message::TestConnectionFinished(result) => {
                self.testing = false;
                self.report(result, |bot| format!("{STATUS_CONNECTED_PREFIX}{bot}"));
            }
            Message::ConnectionChecked(result) => {
                self.connection = match result {
                    Ok(bot) => Connection::Connected(bot),
                    Err(error) => Connection::Failed(describe_error(&error)),
                };
            }
            Message::SaveTelegram => return self.save_telegram(),

            Message::PollingIntervalChanged(value) => self.form.polling_interval = value,
            Message::LaunchAtLoginToggled(value) => self.form.launch_at_login = value,
            Message::UpdateFeedChanged(value) => self.form.update_feed_url = value,
            Message::SaveGeneral => self.save_general(),
            Message::RevertGeneral => {
                if let Some(saved) = &self.saved {
                    self.form.reset_general(saved);
                }
            }

            Message::NewWorkspacePathChanged(value) => self.form.new_workspace_path = value,
            Message::NewWorkspaceProviderSelected(provider) => {
                self.form.new_workspace_provider = provider;
            }
            Message::RegisterPressed => {
                let path = self.form.new_workspace_path.clone();
                if self.register(&path) {
                    self.form.new_workspace_path.clear();
                }
            }
            Message::RegisterDiscovered(path) => {
                self.register(&path);
            }
            Message::DiscoverPressed => {
                self.discovering = true;
                let workspaces = self.core.workspaces.clone();
                return Task::perform(
                    async move { workspaces.discover() },
                    Message::DiscoverFinished,
                );
            }
            Message::DiscoverFinished(result) => {
                self.discovering = false;
                match result {
                    Ok(found) => {
                        self.discovered = Some(found);
                        self.refresh_workspaces();
                    }
                    Err(error) => self.status = Some(StatusLine::error(describe_error(&error))),
                }
            }
            Message::DismissDiscovered => self.discovered = None,
            Message::WorkspaceProviderSelected(id, provider) => {
                let result = self.core.workspaces.set_default_provider(&id, provider);
                self.report(result, |()| STATUS_PROVIDER_CHANGED.to_string());
                self.refresh_workspaces();
            }
            Message::RemoveWorkspace(id) => {
                let result = self.core.workspaces.unregister(&id);
                self.report(result, |()| STATUS_REMOVED.to_string());
                self.refresh_workspaces();
            }
        }
        Task::none()
    }

    fn register(&mut self, path: &str) -> bool {
        let result = self
            .core
            .workspaces
            .register(path, self.form.new_workspace_provider);
        let registered = result.is_ok();
        self.report(result, |workspace| {
            format!(
                "{STATUS_REGISTERED_PREFIX}{} ({})",
                workspace.name, workspace.alias
            )
        });
        self.refresh_workspaces();
        registered
    }

    /// Checks the saved token with Telegram, for the collapsed Telegram card.
    fn check_connection(&mut self) -> Task<Message> {
        if !self.configured() {
            self.connection = Connection::Unknown;
            return Task::none();
        }
        match self.core.settings.bot_token() {
            Ok(Some(token)) => {
                self.connection = Connection::Checking;
                Task::perform(fetch_bot_name(token), Message::ConnectionChecked)
            }
            Ok(None) => {
                self.connection = Connection::Unknown;
                Task::none()
            }
            Err(error) => {
                self.connection = Connection::Failed(describe_error(&error));
                Task::none()
            }
        }
    }

    /// Uses the token typed in the form, or the stored one when the field is empty.
    fn test_connection(&mut self) -> Task<Message> {
        let token = match optional_text(&self.form.bot_token) {
            Some(token) => Some(token),
            None => match self.core.settings.bot_token() {
                Ok(token) => token,
                Err(error) => {
                    self.status = Some(StatusLine::error(describe_error(&error)));
                    return Task::none();
                }
            },
        };
        let Some(token) = token else {
            self.status = Some(StatusLine::error(STATUS_TOKEN_REQUIRED));
            return Task::none();
        };
        self.testing = true;
        self.status = None;
        Task::perform(fetch_bot_name(token), Message::TestConnectionFinished)
    }

    fn save_telegram(&mut self) -> Task<Message> {
        let Some(saved) = self.saved.clone() else {
            return Task::none();
        };
        let update = match self.form.telegram_update(&saved) {
            Ok(update) => update,
            Err(message) => {
                self.status = Some(StatusLine::error(message));
                return Task::none();
            }
        };
        let Some(saved) = self.persist(update) else {
            return Task::none();
        };
        self.form.reset_telegram(&saved);
        self.saved = Some(saved);
        self.editing_telegram = false;
        self.status = Some(StatusLine::success(STATUS_TELEGRAM_SAVED));
        self.check_connection()
    }

    fn save_general(&mut self) {
        let Some(saved) = self.saved.clone() else {
            return;
        };
        let update = match self.form.general_update(&saved) {
            Ok(update) => update,
            Err(message) => {
                self.status = Some(StatusLine::error(message));
                return;
            }
        };
        if let Some(saved) = self.persist(update) {
            self.form.reset_general(&saved);
            self.saved = Some(saved);
            self.status = Some(StatusLine::success(STATUS_SAVED));
        }
    }

    /// Saves, restarts the bot with the new settings and returns them as stored.
    fn persist(&mut self, update: SettingsUpdate) -> Option<SettingsSnapshot> {
        if let Err(error) = self.core.settings.save(update) {
            self.status = Some(StatusLine::error(describe_error(&error)));
            return None;
        }
        self.bot.reload();
        match self.core.settings.snapshot() {
            Ok(saved) => Some(saved),
            Err(error) => {
                self.status = Some(StatusLine::error(describe_error(&error)));
                None
            }
        }
    }
}

async fn fetch_bot_name(token: String) -> AppResult<String> {
    let bot = TelegramApiClient::new(&token)?.get_me().await?;
    Ok(bot.username.unwrap_or(bot.first_name))
}
