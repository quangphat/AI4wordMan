//! In-memory fakes of the ports, for unit tests only.

use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use ai4wardman_domain::base::VersionedDocument;
use ai4wardman_domain::enums::{
    ApprovalDecision, ErrorCode, GenerationState, ProviderType, SecretKey,
};
use ai4wardman_domain::utils::fingerprint::session_fingerprint;
use ai4wardman_domain::{AppError, AppResult};
use async_trait::async_trait;

use crate::ports::{
    ChatAutomation, ChatMessenger, Clock, DocumentRepository, InlineButton, PermissionPrompt,
    SecretStore, VisibleSession, VscodeController, VscodeWindow, WindowRef,
};

// ---------------------------------------------------------------- messenger

#[derive(Default)]
pub struct RecordingMessenger {
    sent: Mutex<Vec<(i64, String)>>,
    buttons: Mutex<Vec<(String, Vec<Vec<InlineButton>>)>>,
    edits: Mutex<Vec<(i64, String)>>,
    documents: Mutex<Vec<(String, String)>>,
    next_id: AtomicUsize,
}

impl RecordingMessenger {
    pub fn sent(&self) -> Vec<(i64, String)> {
        self.sent.lock().unwrap().clone()
    }
    pub fn texts(&self) -> Vec<String> {
        self.sent().into_iter().map(|(_, text)| text).collect()
    }
    pub fn buttons(&self) -> Vec<(String, Vec<Vec<InlineButton>>)> {
        self.buttons.lock().unwrap().clone()
    }
    pub fn edits(&self) -> Vec<(i64, String)> {
        self.edits.lock().unwrap().clone()
    }
    pub fn documents(&self) -> Vec<(String, String)> {
        self.documents.lock().unwrap().clone()
    }
    fn id(&self) -> i64 {
        self.next_id.fetch_add(1, Ordering::SeqCst) as i64 + 100
    }
}

#[async_trait]
impl ChatMessenger for RecordingMessenger {
    async fn send_text(&self, chat_id: i64, text: &str) -> AppResult<i64> {
        self.sent.lock().unwrap().push((chat_id, text.to_string()));
        Ok(self.id())
    }

    async fn send_with_buttons(
        &self,
        _chat_id: i64,
        text: &str,
        rows: &[Vec<InlineButton>],
    ) -> AppResult<i64> {
        self.buttons
            .lock()
            .unwrap()
            .push((text.to_string(), rows.to_vec()));
        Ok(self.id())
    }

    async fn edit_text(&self, _chat_id: i64, message_id: i64, text: &str) -> AppResult<()> {
        self.edits
            .lock()
            .unwrap()
            .push((message_id, text.to_string()));
        Ok(())
    }

    async fn send_document(
        &self,
        _chat_id: i64,
        file_name: &str,
        content: &[u8],
        _caption: &str,
    ) -> AppResult<()> {
        self.documents.lock().unwrap().push((
            file_name.to_string(),
            String::from_utf8_lossy(content).to_string(),
        ));
        Ok(())
    }
}

// ---------------------------------------------------------------- storage

pub struct InMemoryRepository<T> {
    document: Mutex<Option<T>>,
}

impl<T> Default for InMemoryRepository<T> {
    fn default() -> Self {
        Self {
            document: Mutex::new(None),
        }
    }
}

impl<T: VersionedDocument + Clone> InMemoryRepository<T> {
    pub fn with(document: T) -> Self {
        Self {
            document: Mutex::new(Some(document)),
        }
    }
}

impl<T: VersionedDocument + Clone> DocumentRepository<T> for InMemoryRepository<T> {
    fn load(&self) -> AppResult<Option<T>> {
        Ok(self.document.lock().unwrap().clone())
    }

    fn save(&self, document: &T) -> AppResult<()> {
        document.validate()?;
        *self.document.lock().unwrap() = Some(document.clone());
        Ok(())
    }

    fn update(&self, mutate: &mut dyn FnMut(&mut T) -> AppResult<()>) -> AppResult<T> {
        let mut guard = self.document.lock().unwrap();
        let mut document = guard.clone().unwrap_or_default();
        mutate(&mut document)?;
        document.validate()?;
        *guard = Some(document.clone());
        Ok(document)
    }
}

#[derive(Default)]
pub struct InMemorySecretStore {
    values: Mutex<HashMap<&'static str, String>>,
}

impl InMemorySecretStore {
    pub fn get(&self, key: SecretKey) -> Option<String> {
        self.values.lock().unwrap().get(key.account()).cloned()
    }
}

impl SecretStore for InMemorySecretStore {
    fn read(&self, key: SecretKey) -> AppResult<Option<String>> {
        Ok(self.get(key))
    }

    fn write(&self, key: SecretKey, value: &str) -> AppResult<()> {
        self.values
            .lock()
            .unwrap()
            .insert(key.account(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: SecretKey) -> AppResult<()> {
        self.values.lock().unwrap().remove(key.account());
        Ok(())
    }
}

// ---------------------------------------------------------------- clock

pub struct FixedClock;

impl Clock for FixedClock {
    fn now_display(&self) -> String {
        "27 Nov 2026 at 21:00:00".to_string()
    }
}

// ---------------------------------------------------------------- VS Code

#[derive(Default)]
pub struct FakeVscode {
    windows: Mutex<Vec<VscodeWindow>>,
    known_paths: Mutex<Vec<String>>,
    dead_pids: Mutex<HashSet<u32>>,
    closed_windows: Mutex<HashSet<String>>,
    pub launches: Mutex<Vec<String>>,
}

impl FakeVscode {
    pub fn set_windows(&self, windows: Vec<VscodeWindow>) {
        *self.windows.lock().unwrap() = windows;
    }
    pub fn set_known_paths(&self, paths: Vec<String>) {
        *self.known_paths.lock().unwrap() = paths;
    }
    pub fn kill(&self, pid: u32) {
        self.dead_pids.lock().unwrap().insert(pid);
    }
    pub fn close_window(&self, window_id: &str) {
        self.closed_windows
            .lock()
            .unwrap()
            .insert(window_id.to_string());
    }
}

impl VscodeController for FakeVscode {
    fn ensure_permissions(&self) -> AppResult<()> {
        Ok(())
    }
    fn list_windows(&self) -> AppResult<Vec<VscodeWindow>> {
        Ok(self.windows.lock().unwrap().clone())
    }
    fn known_workspace_paths(&self) -> AppResult<Vec<String>> {
        Ok(self.known_paths.lock().unwrap().clone())
    }
    fn launch_workspace(&self, project_path: &str) -> AppResult<()> {
        self.launches.lock().unwrap().push(project_path.to_string());
        Ok(())
    }
    fn is_process_alive(&self, pid: u32) -> bool {
        !self.dead_pids.lock().unwrap().contains(&pid)
    }
    fn window_exists(&self, window: &WindowRef) -> AppResult<bool> {
        Ok(!self
            .closed_windows
            .lock()
            .unwrap()
            .contains(&window.window_id))
    }
    fn is_provider_installed(&self, _provider: ProviderType) -> bool {
        true
    }
}

// ---------------------------------------------------------------- chat UI

#[derive(Default, Clone)]
struct FakeSession {
    fingerprint: Option<String>,
    title: Option<String>,
}

#[derive(Default)]
struct FakePanel {
    visible: usize,
    sessions: Vec<FakeSession>,
    generating: bool,
    permission: Option<String>,
    response: Option<String>,
}

impl FakePanel {
    fn visible_mut(&mut self) -> &mut FakeSession {
        if self.sessions.is_empty() {
            self.sessions.push(FakeSession::default());
        }
        &mut self.sessions[self.visible]
    }
}

/// Scriptable chat UI that also detects overlapping UI / clipboard operations.
#[derive(Default)]
pub struct FakeChat {
    panels: Mutex<HashMap<String, FakePanel>>,
    pub calls: Mutex<Vec<String>>,
    in_flight_windows: Mutex<HashMap<String, usize>>,
    in_flight_clipboard: AtomicUsize,
    pub overlaps: AtomicUsize,
}

impl FakeChat {
    fn panel<R>(&self, window: &WindowRef, change: impl FnOnce(&mut FakePanel) -> R) -> R {
        let mut panels = self.panels.lock().unwrap();
        change(panels.entry(window.window_id.clone()).or_default())
    }

    fn record(&self, call: String) {
        self.calls.lock().unwrap().push(call);
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }

    /// Simulates a slow UI operation and records overlaps on one window.
    fn ui_op(&self, window: &WindowRef, uses_clipboard: bool) {
        {
            let mut in_flight = self.in_flight_windows.lock().unwrap();
            let count = in_flight.entry(window.window_id.clone()).or_default();
            *count += 1;
            if *count > 1 {
                self.overlaps.fetch_add(1, Ordering::SeqCst);
            }
        }
        if uses_clipboard && self.in_flight_clipboard.fetch_add(1, Ordering::SeqCst) > 0 {
            self.overlaps.fetch_add(1, Ordering::SeqCst);
        }
        std::thread::sleep(Duration::from_millis(15));
        if uses_clipboard {
            self.in_flight_clipboard.fetch_sub(1, Ordering::SeqCst);
        }
        *self
            .in_flight_windows
            .lock()
            .unwrap()
            .get_mut(&window.window_id)
            .unwrap() -= 1;
    }

    pub fn set_generating(&self, window: &WindowRef, generating: bool) {
        self.panel(window, |panel| panel.generating = generating);
    }
    pub fn set_permission(&self, window: &WindowRef, summary: Option<&str>) {
        self.panel(window, |panel| {
            panel.permission = summary.map(str::to_string)
        });
    }
    pub fn set_response(&self, window: &WindowRef, response: Option<&str>) {
        self.panel(window, |panel| {
            panel.response = response.map(str::to_string)
        });
    }
    /// Provider generates a title for the visible session.
    pub fn title_visible(&self, window: &WindowRef, title: &str) {
        self.panel(window, |panel| {
            panel.visible_mut().title = Some(title.to_string())
        });
    }
    pub fn visible_fingerprint(&self, window: &WindowRef) -> Option<String> {
        self.panel(window, |panel| panel.visible_mut().fingerprint.clone())
    }
}

impl ChatAutomation for FakeChat {
    fn locate_panel(&self, window: &WindowRef, _provider: ProviderType) -> AppResult<()> {
        self.ui_op(window, false);
        Ok(())
    }

    fn create_session(&self, window: &WindowRef, _provider: ProviderType) -> AppResult<()> {
        self.ui_op(window, false);
        self.record(format!("create:{}", window.window_id));
        self.panel(window, |panel| {
            panel.sessions.push(FakeSession::default());
            panel.visible = panel.sessions.len() - 1;
        });
        Ok(())
    }

    fn submit_prompt(
        &self,
        window: &WindowRef,
        _provider: ProviderType,
        prompt: &str,
    ) -> AppResult<()> {
        self.ui_op(window, true);
        self.record(format!("submit:{}", window.window_id));
        self.panel(window, |panel| {
            let session = panel.visible_mut();
            if session.fingerprint.is_none() {
                session.fingerprint = session_fingerprint(prompt);
            }
            panel.generating = true;
        });
        Ok(())
    }

    fn visible_session(
        &self,
        window: &WindowRef,
        _provider: ProviderType,
    ) -> AppResult<VisibleSession> {
        self.ui_op(window, false);
        Ok(self.panel(window, |panel| {
            let session = panel.visible_mut().clone();
            VisibleSession {
                fingerprint: session.fingerprint,
                title: session.title,
            }
        }))
    }

    fn switch_session(
        &self,
        window: &WindowRef,
        _provider: ProviderType,
        title: &str,
    ) -> AppResult<bool> {
        self.ui_op(window, false);
        self.record(format!("switch:{title}"));
        Ok(self.panel(window, |panel| {
            match panel
                .sessions
                .iter()
                .position(|session| session.title.as_deref() == Some(title))
            {
                Some(index) => {
                    panel.visible = index;
                    true
                }
                None => false,
            }
        }))
    }

    fn generation_state(
        &self,
        window: &WindowRef,
        _provider: ProviderType,
    ) -> AppResult<GenerationState> {
        self.ui_op(window, false);
        Ok(self.panel(window, |panel| {
            if panel.generating {
                GenerationState::Generating
            } else {
                GenerationState::Idle
            }
        }))
    }

    fn permission_prompt(
        &self,
        window: &WindowRef,
        _provider: ProviderType,
    ) -> AppResult<Option<PermissionPrompt>> {
        self.ui_op(window, false);
        Ok(self.panel(window, |panel| {
            panel
                .permission
                .clone()
                .map(|summary| PermissionPrompt { summary })
        }))
    }

    fn answer_permission(
        &self,
        window: &WindowRef,
        _provider: ProviderType,
        decision: ApprovalDecision,
    ) -> AppResult<()> {
        self.ui_op(window, false);
        self.record(format!("answer:{decision:?}"));
        self.panel(window, |panel| panel.permission = None);
        Ok(())
    }

    fn copy_last_response(&self, window: &WindowRef, _provider: ProviderType) -> AppResult<String> {
        self.ui_op(window, true);
        self.panel(window, |panel| panel.response.clone())
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::ResultUnavailable,
                    "copy button did not change the clipboard",
                )
            })
    }
}

/// Polls `condition` for up to two seconds.
pub async fn eventually(mut condition: impl FnMut() -> bool) -> bool {
    for _ in 0..200 {
        if condition() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    condition()
}
