use std::sync::Arc;

use ai4wardman_domain::constants::app::APP_NAME;
use ai4wardman_domain::enums::{
    BotCommand, CallbackAction, ErrorCode, ParsedInput, ProviderType, RegistrationStep, TaskMode,
    TaskState,
};
use ai4wardman_domain::models::Workspace;
use ai4wardman_domain::utils::text::truncate_chars;
use ai4wardman_domain::{AppError, AppResult};
use async_trait::async_trait;

use crate::constants::engine::TELEGRAM_TEXT_LIMIT;
use crate::constants::messages::*;
use crate::ports::{ChatMessenger, InboundContext, InboundHandler, InlineButton};
use crate::services::command_parser::parse_input;
use crate::services::notifier::failure_reason;
use crate::services::task_engine::{TaskEngine, TaskRequest};
use crate::services::user_context::UserContext;
use crate::services::workspace_service::WorkspaceService;

/// Routes authorized Telegram input to use cases (L2 §3.2, L3 §4).
pub struct CommandRouter {
    workspaces: Arc<WorkspaceService>,
    engine: Arc<TaskEngine>,
    context: Arc<UserContext>,
    messenger: Arc<dyn ChatMessenger>,
}

impl CommandRouter {
    pub fn new(
        workspaces: Arc<WorkspaceService>,
        engine: Arc<TaskEngine>,
        context: Arc<UserContext>,
        messenger: Arc<dyn ChatMessenger>,
    ) -> Self {
        Self {
            workspaces,
            engine,
            context,
            messenger,
        }
    }

    async fn reply(&self, chat_id: i64, text: &str) -> AppResult<()> {
        self.messenger.send_text(chat_id, text).await.map(|_| ())
    }

    /// Errors the user can act on become a reply; others are logged too.
    async fn reply_error(&self, chat_id: i64, error: AppError) -> AppResult<()> {
        if !is_user_error(error.code()) {
            log::error!("{error}");
        }
        let reason = failure_reason(error.code());
        self.reply(chat_id, &capitalize(reason)).await
    }

    fn active_workspace(&self) -> AppResult<Workspace> {
        let Some(workspace_id) = self.context.active_workspace_id() else {
            return Err(if self.workspaces.list_registered()?.is_empty() {
                AppError::new(ErrorCode::NoWorkspaceRegistered, "no workspace registered")
            } else {
                AppError::new(ErrorCode::NoActiveWorkspace, "no active workspace")
            });
        };
        self.workspaces.find(&workspace_id).map_err(|_| {
            AppError::new(ErrorCode::NoActiveWorkspace, "active workspace was removed")
        })
    }

    fn provider_for(&self, workspace: &Workspace) -> ProviderType {
        self.context
            .provider_override(&workspace.id)
            .unwrap_or(workspace.default_provider)
    }

    async fn dispatch_text(&self, context: InboundContext, text: &str) -> AppResult<()> {
        let chat_id = context.chat_id;
        let input = parse_input(text);

        // Conversational /register: the next message is the path. An absolute
        // path starts with `/`, so anything but a known command counts.
        if self.context.registration_step() == Some(RegistrationStep::AwaitingPath) {
            if matches!(input, ParsedInput::Text(_) | ParsedInput::UnknownCommand(_)) {
                return self.ask_provider_for_path(chat_id, text).await;
            }
            self.context.set_registration_step(None);
        }

        match input {
            ParsedInput::Empty => Ok(()),
            ParsedInput::Command(BotCommand::Start | BotCommand::Help) => {
                self.reply(
                    chat_id,
                    &format!("{APP_NAME} is online.\n\n{MSG_HELP_BODY}"),
                )
                .await
            }
            ParsedInput::Command(BotCommand::Projects) => self.show_projects(chat_id).await,
            ParsedInput::Command(BotCommand::List) => self.list_projects(chat_id).await,
            ParsedInput::Command(BotCommand::Register(None)) => {
                self.context
                    .set_registration_step(Some(RegistrationStep::AwaitingPath));
                self.reply(chat_id, MSG_REGISTER_ASK_PATH).await
            }
            ParsedInput::Command(BotCommand::Register(Some(path))) => {
                self.ask_provider_for_path(chat_id, &path).await
            }
            ParsedInput::Command(BotCommand::New(prompt)) => {
                let workspace = self.active_workspace()?;
                match prompt {
                    Some(prompt) => {
                        self.start_task(workspace, prompt, TaskMode::NewSession, context)
                    }
                    None => {
                        self.context.arm_new_session();
                        self.reply(chat_id, MSG_NEW_SESSION_ARMED).await
                    }
                }
            }
            ParsedInput::Command(BotCommand::Ai(provider)) => {
                let workspace = self.active_workspace()?;
                self.context.set_provider_override(&workspace.id, provider);
                self.reply(
                    chat_id,
                    &format!("{MSG_PROVIDER_LABEL}{provider}{MSG_PROVIDER_SET_SUFFIX}"),
                )
                .await
            }
            ParsedInput::Text(text) => self.handle_task_text(context, text).await,
            ParsedInput::InvalidUsage(usage) => {
                self.reply(chat_id, &format!("{MSG_USAGE_PREFIX}{usage}"))
                    .await
            }
            ParsedInput::UnknownCommand(_) => self.reply(chat_id, MSG_UNKNOWN_COMMAND).await,
        }
    }

    /// Natural-language message: extra input for a running Task, otherwise a
    /// new Task continuing the latest session (L1 §5.2).
    async fn handle_task_text(&self, context: InboundContext, text: String) -> AppResult<()> {
        let workspace = self.active_workspace()?;
        if let Some(task) = self.engine.active_task_in_workspace(&workspace.id) {
            if matches!(
                task.state(),
                TaskState::Created | TaskState::Resolving | TaskState::Preparing
            ) {
                return self.reply(context.chat_id, MSG_TASK_STILL_STARTING).await;
            }
            self.engine.supplement(&task.id, &text).await?;
            return self.reply(context.chat_id, MSG_SUPPLEMENT_SENT).await;
        }
        let mode = if self.context.take_new_session_armed() {
            TaskMode::NewSession
        } else {
            TaskMode::ContinueLatest
        };
        self.start_task(workspace, text, mode, context)
    }

    fn start_task(
        &self,
        workspace: Workspace,
        prompt: String,
        mode: TaskMode,
        context: InboundContext,
    ) -> AppResult<()> {
        let provider = self.provider_for(&workspace);
        self.engine
            .start_task(TaskRequest {
                workspace,
                provider,
                prompt,
                mode,
                prompt_message_id: Some(context.message_id),
            })
            .map(|_| ())
    }

    async fn show_projects(&self, chat_id: i64) -> AppResult<()> {
        let workspaces = self.workspaces.list_registered()?;
        if workspaces.is_empty() {
            return self.reply(chat_id, &capitalize(REASON_NO_WORKSPACE)).await;
        }
        let active = self.context.active_workspace_id();
        let rows: Vec<Vec<InlineButton>> = workspaces
            .iter()
            .map(|workspace| {
                let mark = if active.as_deref() == Some(workspace.id.as_str()) {
                    ACTIVE_MARK
                } else {
                    ""
                };
                vec![InlineButton::new(
                    format!("{mark}{} ({})", workspace.name, workspace.alias),
                    CallbackAction::SelectWorkspace(workspace.id.clone()).encode(),
                )]
            })
            .collect();
        self.messenger
            .send_with_buttons(chat_id, MSG_CHOOSE_WORKSPACE, &rows)
            .await
            .map(|_| ())
    }

    /// Plain-text list: name (alias) · provider, then the folder path.
    async fn list_projects(&self, chat_id: i64) -> AppResult<()> {
        let workspaces = self.workspaces.list_registered()?;
        if workspaces.is_empty() {
            return self.reply(chat_id, &capitalize(REASON_NO_WORKSPACE)).await;
        }
        let active = self.context.active_workspace_id();
        let entries: Vec<String> = workspaces
            .iter()
            .map(|workspace| {
                let mark = if active.as_deref() == Some(workspace.id.as_str()) {
                    ACTIVE_MARK
                } else {
                    ""
                };
                format!(
                    "{mark}{} ({}) · {}\n{}",
                    workspace.name,
                    workspace.alias,
                    self.provider_for(workspace),
                    workspace.project_path
                )
            })
            .collect();
        let text = format!(
            "{MSG_WORKSPACE_LIST_HEADER} ({}):\n\n{}",
            workspaces.len(),
            entries.join("\n\n")
        );
        self.reply(chat_id, &truncate_chars(&text, TELEGRAM_TEXT_LIMIT))
            .await
    }

    async fn ask_provider_for_path(&self, chat_id: i64, raw_path: &str) -> AppResult<()> {
        let path = match self.workspaces.validate_path(raw_path) {
            Ok(path) => path,
            Err(error) => {
                self.context.set_registration_step(None);
                return Err(error);
            }
        };
        self.context
            .set_registration_step(Some(RegistrationStep::AwaitingProvider {
                path: path.clone(),
            }));
        let rows = vec![
            ProviderType::ALL
                .into_iter()
                .map(|provider| {
                    InlineButton::new(
                        provider.display_name(),
                        CallbackAction::RegisterWithProvider(provider).encode(),
                    )
                })
                .collect(),
        ];
        self.messenger
            .send_with_buttons(
                chat_id,
                &format!("{MSG_REGISTER_ASK_PROVIDER}{path}"),
                &rows,
            )
            .await
            .map(|_| ())
    }

    async fn dispatch_callback(&self, context: InboundContext, data: &str) -> AppResult<()> {
        let chat_id = context.chat_id;
        match CallbackAction::decode(data) {
            Some(CallbackAction::SelectWorkspace(workspace_id)) => {
                let workspace = self.workspaces.find(&workspace_id)?;
                self.context.set_active_workspace(&workspace.id);
                let provider = self.provider_for(&workspace);
                self.reply(
                    chat_id,
                    &format!(
                        "{MSG_ACTIVE_WORKSPACE_PREFIX}{} ({})\n{MSG_PROVIDER_LABEL}{provider}",
                        workspace.name, workspace.alias
                    ),
                )
                .await
            }
            Some(CallbackAction::Approval {
                approval_id,
                decision,
            }) => match self.engine.resolve_approval(&approval_id, decision).await {
                Ok(true) => Ok(()),
                Ok(false) => self.reply(chat_id, MSG_ACTION_ALREADY_HANDLED).await,
                Err(error) if error.code() == ErrorCode::ApprovalNotFound => {
                    self.reply(chat_id, MSG_ACTION_ALREADY_HANDLED).await
                }
                Err(error) => Err(error),
            },
            Some(CallbackAction::RegisterWithProvider(provider)) => {
                let Some(RegistrationStep::AwaitingProvider { path }) =
                    self.context.registration_step()
                else {
                    return self.reply(chat_id, MSG_ACTION_EXPIRED).await;
                };
                self.context.set_registration_step(None);
                let workspace = self.workspaces.register(&path, provider)?;
                self.context.set_active_workspace(&workspace.id);
                self.reply(
                    chat_id,
                    &format!(
                        "{MSG_REGISTERED_PREFIX}{} ({})\n{MSG_PROVIDER_LABEL}{provider}",
                        workspace.name, workspace.alias
                    ),
                )
                .await
            }
            None => self.reply(chat_id, MSG_ACTION_EXPIRED).await,
        }
    }
}

#[async_trait]
impl InboundHandler for CommandRouter {
    async fn handle_text(&self, context: InboundContext, text: &str) -> AppResult<()> {
        match self.dispatch_text(context, text).await {
            Ok(()) => Ok(()),
            Err(error) => self.reply_error(context.chat_id, error).await,
        }
    }

    async fn handle_callback(&self, context: InboundContext, data: &str) -> AppResult<()> {
        match self.dispatch_callback(context, data).await {
            Ok(()) => Ok(()),
            Err(error) => self.reply_error(context.chat_id, error).await,
        }
    }
}

/// Expected outcomes of user input (not worth an error-log line).
fn is_user_error(code: ErrorCode) -> bool {
    matches!(
        code,
        ErrorCode::InvalidInput
            | ErrorCode::NoActiveWorkspace
            | ErrorCode::NoWorkspaceRegistered
            | ErrorCode::WorkspaceNotFound
            | ErrorCode::WorkspacePathMissing
            | ErrorCode::WorkspaceAlreadyRegistered
            | ErrorCode::SessionUnavailable
    )
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests;
