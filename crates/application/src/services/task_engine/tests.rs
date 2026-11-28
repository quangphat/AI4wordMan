//! Engine behaviour against fake VS Code / chat UI (L3 §14.1, §14.4).

use std::sync::Arc;
use std::sync::atomic::Ordering;

use ai4wardman_domain::enums::{
    ApprovalDecision, CallbackAction, ProviderType, TaskMode, TaskState,
};
use ai4wardman_domain::models::{AppConfig, TaskMetadataDocument, Workspace};
use tokio::sync::watch;

use super::*;
use crate::constants::messages::{
    REASON_APPROVAL_REJECTED, REASON_PROCESS_EXITED, REASON_RECOVERY, REASON_WORKSPACE_PATH_MISSING,
};
use crate::ports::{VscodeWindow, WindowRef};
use crate::services::notifier::Notifier;
use crate::test_support::{
    FakeChat, FakeVscode, FixedClock, InMemoryRepository, RecordingMessenger, eventually,
};

struct Harness {
    engine: Arc<TaskEngine>,
    chat: Arc<FakeChat>,
    vscode: Arc<FakeVscode>,
    messenger: Arc<RecordingMessenger>,
    notifier: Arc<Notifier>,
    config: Arc<InMemoryRepository<AppConfig>>,
    tasks: Arc<InMemoryRepository<TaskMetadataDocument>>,
    workspace: Workspace,
    window: WindowRef,
    _stop: watch::Sender<bool>,
}

impl Harness {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("ai4wardman-engine-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.to_string_lossy().to_string();
        let workspace = Workspace::new("App", "app", path.clone(), ProviderType::Claude).unwrap();
        let config = Arc::new(InMemoryRepository::with(AppConfig {
            workspaces: vec![workspace.clone()],
            ..AppConfig::default()
        }));
        let window = WindowRef {
            window_id: "w1".into(),
            pid: 7,
        };
        let vscode = Arc::new(FakeVscode::default());
        vscode.set_windows(vec![VscodeWindow {
            window: window.clone(),
            title: format!("main.rs — {}", dir.file_name().unwrap().to_string_lossy()),
            document_path: Some(format!("{path}/main.rs")),
        }]);
        let messenger = Arc::new(RecordingMessenger::default());
        let notifier = Notifier::new(Arc::new(FixedClock));
        notifier.set_target(Some(messenger.clone()), 42);
        let (stop, stop_rx) = watch::channel(false);
        tokio::spawn(notifier.clone().run_outbox(stop_rx));
        let mut harness = Self {
            engine: TaskEngine::new(TaskEngineDeps {
                config: config.clone(),
                tasks: Arc::new(InMemoryRepository::default()),
                vscode: vscode.clone(),
                chat: Arc::new(FakeChat::default()),
                notifier: notifier.clone(),
            }),
            chat: Arc::new(FakeChat::default()),
            vscode,
            messenger,
            notifier,
            config,
            tasks: Arc::new(InMemoryRepository::default()),
            workspace,
            window,
            _stop: stop,
        };
        harness.engine = harness.new_engine();
        harness
    }

    /// A fresh engine over the same storage and UI, like an app restart.
    fn new_engine(&self) -> Arc<TaskEngine> {
        TaskEngine::new(TaskEngineDeps {
            config: self.config.clone(),
            tasks: self.tasks.clone(),
            vscode: self.vscode.clone(),
            chat: self.chat.clone(),
            notifier: self.notifier.clone(),
        })
    }

    fn start(&self, prompt: &str, mode: TaskMode) -> String {
        self.engine
            .start_task(TaskRequest {
                workspace: self.workspace.clone(),
                provider: ProviderType::Claude,
                prompt: prompt.into(),
                mode,
                prompt_message_id: Some(1),
            })
            .unwrap()
    }

    fn state(&self, task_id: &str) -> Option<TaskState> {
        self.engine.task(task_id).map(|task| task.state())
    }

    async fn reaches(&self, task_id: &str, state: TaskState) -> bool {
        eventually(|| self.state(task_id) == Some(state)).await
    }

    async fn gone(&self, task_id: &str) -> bool {
        eventually(|| self.state(task_id).is_none()).await
    }

    async fn says(&self, needle: &str) -> bool {
        eventually(|| {
            self.messenger
                .texts()
                .iter()
                .any(|text| text.contains(needle))
        })
        .await
    }

    async fn complete(&self, task_id: &str, answer: &str) {
        self.chat.set_generating(&self.window, false);
        self.chat.set_response(&self.window, Some(answer));
        self.engine.check_all_panels().await;
        assert!(
            self.gone(task_id).await,
            "task should be finished and removed"
        );
    }
}

#[tokio::test]
async fn happy_path_completes_with_the_answer_only() {
    let h = Harness::new("happy");
    let task = h.start("Fix the parser", TaskMode::NewSession);
    assert!(h.reaches(&task, TaskState::Submitted).await);
    assert!(h.says("Session: new").await);

    h.chat.set_generating(&h.window, true);
    h.engine.check_all_panels().await;
    assert_eq!(h.state(&task), Some(TaskState::Running));
    assert!(*h.engine.subscribe_busy().borrow());

    h.complete(&task, "Parser fixed.").await;
    assert!(h.says("Parser fixed.").await);
    assert!(eventually(|| !*h.engine.subscribe_busy().borrow()).await);
    // Only "started" and "completed": no Git changes report (ADR 0008).
    assert_eq!(h.messenger.texts().len(), 2);
    assert!(h.messenger.documents().is_empty());
}

#[tokio::test]
async fn continuation_reuses_the_latest_session() {
    let h = Harness::new("continue");
    let first = h.start("Write the README", TaskMode::NewSession);
    assert!(h.reaches(&first, TaskState::Submitted).await);
    h.complete(&first, "done").await;

    let second = h.start("Now add a license section", TaskMode::ContinueLatest);
    assert!(h.reaches(&second, TaskState::Submitted).await);
    assert!(h.says("Session: continued").await);
    let creates = h
        .chat
        .calls()
        .iter()
        .filter(|call| call.starts_with("create:"))
        .count();
    assert_eq!(creates, 1, "continuation must not open a new session");
}

#[tokio::test]
async fn same_window_tasks_never_overlap_and_are_checked_lifo() {
    let h = Harness::new("lifo");
    let first = h.start("First task", TaskMode::NewSession);
    assert!(h.reaches(&first, TaskState::Submitted).await);
    h.chat.title_visible(&h.window, "first");
    h.engine.check_all_panels().await; // records the generated title

    let second = h.start("Second task", TaskMode::NewSession);
    let third_window_op = h.start("Third task", TaskMode::NewSession);
    assert!(h.reaches(&second, TaskState::Submitted).await);
    assert!(h.reaches(&third_window_op, TaskState::Submitted).await);
    assert_eq!(
        h.chat.overlaps.load(Ordering::SeqCst),
        0,
        "UI/clipboard ops overlapped"
    );

    // The newest session is visible and is finished first.
    let visible = h.chat.visible_fingerprint(&h.window);
    let newest = [&second, &third_window_op]
        .into_iter()
        .find(|id| h.engine.task(id).unwrap().session_id == visible)
        .unwrap()
        .clone();
    h.complete(&newest, "newest done").await;
    assert!(h.state(&first).is_some(), "older session waits its turn");

    // Older sessions are reached by switching to them by title.
    let other = if newest == second {
        &third_window_op
    } else {
        &second
    };
    h.engine
        .fail_task(other, AppError::new(ErrorCode::SessionClosed, "test"))
        .await;
    h.complete(&first, "first done").await;
    assert!(h.chat.calls().contains(&"switch:first".to_string()));
}

#[tokio::test]
async fn approval_first_action_wins() {
    let h = Harness::new("approve");
    let task = h.start("Run the migrations", TaskMode::NewSession);
    assert!(h.reaches(&task, TaskState::Submitted).await);

    h.chat
        .set_permission(&h.window, Some("Allow Bash: cargo test"));
    h.engine.check_all_panels().await;
    assert_eq!(h.state(&task), Some(TaskState::AwaitingApproval));
    let (text, rows) = h.messenger.buttons().pop().unwrap();
    assert!(text.contains("Allow Bash: cargo test"));
    let Some(CallbackAction::Approval { approval_id, .. }) =
        CallbackAction::decode(&rows[0][0].callback_data)
    else {
        panic!("approve button expected");
    };

    // Still waiting on the next tick: no timeout, no auto decision.
    h.engine.check_all_panels().await;
    assert_eq!(h.state(&task), Some(TaskState::AwaitingApproval));

    let first = h
        .engine
        .resolve_approval(&approval_id, ApprovalDecision::Approve);
    let second = h
        .engine
        .resolve_approval(&approval_id, ApprovalDecision::Reject);
    let (first, second) = tokio::join!(first, second);
    assert!(first.unwrap() ^ second.unwrap(), "exactly one click wins");
    let answers: Vec<String> = h
        .chat
        .calls()
        .into_iter()
        .filter(|call| call.starts_with("answer:"))
        .collect();
    assert_eq!(answers.len(), 1);
    assert!(eventually(|| h.messenger.edits().len() == 1).await);
}

#[tokio::test]
async fn rejection_fails_the_task() {
    let h = Harness::new("reject");
    let task = h.start("Delete the cache", TaskMode::NewSession);
    assert!(h.reaches(&task, TaskState::Submitted).await);
    h.chat.set_permission(&h.window, Some("Allow rm?"));
    h.engine.check_all_panels().await;
    let approval_id = h.engine.task(&task).unwrap().approval_id.unwrap();
    assert!(
        h.engine
            .resolve_approval(&approval_id, ApprovalDecision::Reject)
            .await
            .unwrap()
    );
    assert!(h.gone(&task).await);
    assert!(h.says(REASON_APPROVAL_REJECTED).await);
}

#[tokio::test]
async fn vscode_exit_fails_attached_tasks() {
    let h = Harness::new("exit");
    let task = h.start("Long job", TaskMode::NewSession);
    assert!(h.reaches(&task, TaskState::Submitted).await);
    h.vscode.kill(7);
    h.engine.check_lifecycle().await;
    assert!(h.gone(&task).await);
    assert!(h.says(REASON_PROCESS_EXITED).await);
}

#[tokio::test]
async fn closed_window_fails_attached_tasks() {
    let h = Harness::new("closed");
    let task = h.start("Long job", TaskMode::NewSession);
    assert!(h.reaches(&task, TaskState::Submitted).await);
    h.vscode.close_window("w1");
    h.engine.check_lifecycle().await;
    assert!(h.gone(&task).await);
    assert!(
        h.says(crate::constants::messages::REASON_WINDOW_CLOSED)
            .await
    );
}

#[tokio::test]
async fn missing_workspace_folder_fails_without_touching_vscode() {
    let h = Harness::new("missing");
    std::fs::remove_dir_all(&h.workspace.project_path).unwrap();
    let task = h.start("Anything", TaskMode::NewSession);
    assert!(h.gone(&task).await);
    assert!(h.says(REASON_WORKSPACE_PATH_MISSING).await);
    assert!(h.chat.calls().is_empty());
}

#[tokio::test]
async fn unavailable_result_is_reported_without_retry() {
    let h = Harness::new("noresult");
    let task = h.start("Explain this", TaskMode::NewSession);
    assert!(h.reaches(&task, TaskState::Submitted).await);
    h.chat.set_generating(&h.window, false);
    h.chat.set_response(&h.window, None);
    h.engine.check_all_panels().await;
    assert!(h.gone(&task).await);
    assert!(h.says("could not be copied").await);
}

#[tokio::test]
async fn restart_resumes_identifiable_tasks_and_fails_pending_approvals() {
    let h = Harness::new("recover");
    let running = h.start("Keep working", TaskMode::NewSession);
    assert!(h.reaches(&running, TaskState::Submitted).await);

    let restarted = h.new_engine();
    restarted.recover().await;
    assert!(h.says("resumed monitoring").await);
    assert_eq!(
        restarted.task(&running).map(|task| task.state()),
        Some(TaskState::Submitted)
    );

    // An approval pending at crash time is cancelled and its Task failed.
    h.chat.set_permission(&h.window, Some("Allow?"));
    restarted.check_all_panels().await;
    assert_eq!(
        restarted.task(&running).map(|task| task.state()),
        Some(TaskState::AwaitingApproval)
    );
    let again = h.new_engine();
    again.recover().await;
    assert!(eventually(|| again.task(&running).is_none()).await);
    assert!(h.says(REASON_RECOVERY).await);
}
