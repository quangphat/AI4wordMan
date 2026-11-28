//! Full Task engine against real VS Code (manual validation, L3 §14.3).
//! Telegram is replaced by console output; everything else is real.
//! `cargo run -p ai4wardman-desktop --example engine_e2e -- <provider> <folder>`

use std::sync::Arc;
use std::time::{Duration, Instant};

use ai4wardman_application::ports::DocumentRepository;
use ai4wardman_application::ports::{ChatMessenger, InlineButton};
use ai4wardman_application::services::{Notifier, TaskEngine, TaskEngineDeps, TaskRequest};
use ai4wardman_automation::platform_automation;
use ai4wardman_domain::AppResult;
use ai4wardman_domain::enums::{ProviderType, TaskMode};
use ai4wardman_domain::models::{AppConfig, TaskMetadataDocument, Workspace};
use ai4wardman_infrastructure::clock::SystemClock;
use ai4wardman_infrastructure::persistence::{AppPaths, JsonFileStore};
use async_trait_shim::ConsoleMessenger;

mod async_trait_shim {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct ConsoleMessenger {
        pub texts: Mutex<Vec<String>>,
    }

    impl ConsoleMessenger {
        fn record(&self, text: String) -> AppResult<i64> {
            println!("--- telegram ---\n{text}\n----------------");
            let mut texts = self.texts.lock().unwrap();
            texts.push(text);
            Ok(texts.len() as i64)
        }
    }

    #[ai4wardman_application::async_trait]
    impl ChatMessenger for ConsoleMessenger {
        async fn send_text(&self, _chat: i64, text: &str) -> AppResult<i64> {
            self.record(text.to_string())
        }
        async fn send_with_buttons(
            &self,
            _chat: i64,
            text: &str,
            rows: &[Vec<InlineButton>],
        ) -> AppResult<i64> {
            self.record(format!(
                "{text}\n[buttons: {}]",
                rows.iter()
                    .flatten()
                    .map(|b| b.text.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        }
        async fn edit_text(&self, _chat: i64, id: i64, text: &str) -> AppResult<()> {
            self.record(format!("(edit #{id}) {text}")).map(|_| ())
        }
        async fn send_document(
            &self,
            _chat: i64,
            name: &str,
            content: &[u8],
            caption: &str,
        ) -> AppResult<()> {
            self.record(format!(
                "[document {name}, {} bytes] {caption}",
                content.len()
            ))
            .map(|_| ())
        }
    }
}

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let provider: ProviderType = args.next().unwrap_or_default().parse().expect("provider");
    let folder = args.next().expect("folder");
    let data = std::env::temp_dir().join(format!("ai4wardman-engine-e2e-{}", std::process::id()));
    let paths = AppPaths::from_dir(&data);
    paths.ensure_data_dir().unwrap();

    let workspace = Workspace::new("e2e-sandbox", "sandbox", folder, provider).unwrap();
    let config = Arc::new(JsonFileStore::<AppConfig>::new(&paths));
    config
        .save(&AppConfig {
            workspaces: vec![workspace.clone()],
            ..AppConfig::default()
        })
        .unwrap();

    let messenger = Arc::new(ConsoleMessenger::default());
    let notifier = Notifier::new(Arc::new(SystemClock));
    notifier.set_target(Some(messenger.clone()), 1);
    let (stop_tx, stop) = tokio::sync::watch::channel(false);
    tokio::spawn(notifier.clone().run_outbox(stop.clone()));

    let automation = platform_automation();
    let engine = TaskEngine::new(TaskEngineDeps {
        config,
        tasks: Arc::new(JsonFileStore::<TaskMetadataDocument>::new(&paths)),
        vscode: automation.vscode,
        chat: automation.chat,
        notifier,
    });
    tokio::spawn(
        engine
            .clone()
            .run_monitor(Duration::from_secs(5), stop.clone()),
    );
    tokio::spawn(engine.clone().run_lifecycle_watch(stop.clone()));

    let task = engine
        .start_task(TaskRequest {
            workspace,
            provider,
            prompt: "This is an automated end-to-end check of a remote-control tool. Please do not use any tools, \
do not read or edit files, and do not ask questions. Reply with exactly this text and nothing else: AI4WARDMAN ENGINE OK"
                .into(),
            mode: TaskMode::NewSession,
            prompt_message_id: None,
        })
        .unwrap();
    println!("task {task} started; tasks.json at {}", data.display());

    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(240) {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let texts = messenger.texts.lock().unwrap().clone();
        if texts.iter().any(|t| t.contains("📝") || t.contains("❌")) {
            break;
        }
    }
    let _ = stop_tx.send(true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    println!(
        "tasks.json now: {}",
        std::fs::read_to_string(data.join("tasks.json")).unwrap_or_default()
    );
    let _ = std::fs::remove_dir_all(&data);
}
