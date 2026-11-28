use std::sync::Arc;

use ai4wardman_domain::enums::{CallbackAction, ProviderType};
use ai4wardman_domain::models::{AppConfig, TaskMetadataDocument};

use super::*;
use crate::constants::messages::{MSG_REGISTER_ASK_PATH, MSG_UNKNOWN_COMMAND};
use crate::services::notifier::Notifier;
use crate::services::task_engine::TaskEngineDeps;
use crate::test_support::{
    FakeChat, FakeVscode, FixedClock, InMemoryRepository, RecordingMessenger,
};

const CONTEXT: InboundContext = InboundContext {
    chat_id: 42,
    user_id: 42,
    message_id: 1,
};

struct Harness {
    router: CommandRouter,
    messenger: Arc<RecordingMessenger>,
    context: Arc<UserContext>,
}

fn harness() -> Harness {
    let config = Arc::new(InMemoryRepository::<AppConfig>::default());
    let vscode = Arc::new(FakeVscode::default());
    let messenger = Arc::new(RecordingMessenger::default());
    let notifier = Notifier::new(Arc::new(FixedClock));
    notifier.set_target(Some(messenger.clone()), 42);
    let engine = TaskEngine::new(TaskEngineDeps {
        config: config.clone(),
        tasks: Arc::new(InMemoryRepository::<TaskMetadataDocument>::default()),
        vscode: vscode.clone(),
        chat: Arc::new(FakeChat::default()),
        notifier,
    });
    let context = Arc::new(UserContext::default());
    let router = CommandRouter::new(
        Arc::new(WorkspaceService::new(config, vscode)),
        engine,
        context.clone(),
        messenger.clone(),
    );
    Harness {
        router,
        messenger,
        context,
    }
}

fn last_text(h: &Harness) -> String {
    h.messenger.texts().pop().unwrap_or_default()
}

#[tokio::test]
async fn help_unknown_and_usage() {
    let h = harness();
    h.router.handle_text(CONTEXT, "/help").await.unwrap();
    assert!(last_text(&h).contains("/projects"));
    h.router.handle_text(CONTEXT, "/deploy").await.unwrap();
    assert_eq!(last_text(&h), MSG_UNKNOWN_COMMAND);
    h.router.handle_text(CONTEXT, "/ai gpt").await.unwrap();
    assert!(last_text(&h).starts_with("Usage:"));
}

#[tokio::test]
async fn task_without_workspace_explains_what_to_do() {
    let h = harness();
    h.router.handle_text(CONTEXT, "Fix the bug").await.unwrap();
    assert!(last_text(&h).contains("/register"));
}

#[tokio::test]
async fn conversational_registration_selects_the_new_workspace() {
    let h = harness();
    let dir = std::env::temp_dir().join(format!("ai4wardman-router-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    h.router.handle_text(CONTEXT, "/register").await.unwrap();
    assert_eq!(last_text(&h), MSG_REGISTER_ASK_PATH);
    h.router
        .handle_text(CONTEXT, &dir.to_string_lossy())
        .await
        .unwrap();
    let (_, rows) = h.messenger.buttons().pop().unwrap();
    assert_eq!(rows[0].len(), 2);

    let callback = CallbackAction::RegisterWithProvider(ProviderType::Copilot).encode();
    h.router.handle_callback(CONTEXT, &callback).await.unwrap();
    assert!(last_text(&h).starts_with("Workspace registered"));
    assert!(h.context.active_workspace_id().is_some());

    // /projects marks the active workspace; /ai overrides the provider.
    h.router.handle_text(CONTEXT, "/projects").await.unwrap();
    let (_, rows) = h.messenger.buttons().pop().unwrap();
    assert!(rows[0][0].text.starts_with("✓ "));
    h.router.handle_text(CONTEXT, "/list").await.unwrap();
    let listing = last_text(&h);
    assert!(listing.contains("✓ "));
    assert!(listing.contains(dir.to_string_lossy().as_ref()));
    h.router.handle_text(CONTEXT, "/ai claude").await.unwrap();
    let workspace_id = h.context.active_workspace_id().unwrap();
    assert_eq!(
        h.context.provider_override(&workspace_id),
        Some(ProviderType::Claude)
    );
}

#[tokio::test]
async fn invalid_path_and_stale_buttons() {
    let h = harness();
    h.router
        .handle_text(CONTEXT, "/register /definitely/not/here")
        .await
        .unwrap();
    assert!(last_text(&h).contains("no longer exists"));
    let stale = CallbackAction::RegisterWithProvider(ProviderType::Claude).encode();
    h.router.handle_callback(CONTEXT, &stale).await.unwrap();
    assert_eq!(
        last_text(&h),
        crate::constants::messages::MSG_ACTION_EXPIRED
    );
    let approval = CallbackAction::Approval {
        approval_id: "missing".into(),
        decision: ai4wardman_domain::enums::ApprovalDecision::Approve,
    }
    .encode();
    h.router.handle_callback(CONTEXT, &approval).await.unwrap();
    assert_eq!(
        last_text(&h),
        crate::constants::messages::MSG_ACTION_ALREADY_HANDLED
    );
}
