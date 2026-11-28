//! Window UI and Clipboard locks (L2 §7, L3 §7.1).
//!
//! The only way to get the Clipboard lock is through a held Window UI guard,
//! so every code path acquires them in the same order: Window UI → Clipboard.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

#[derive(Default)]
pub struct AutomationLocks {
    windows: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    clipboard: Arc<AsyncMutex<()>>,
}

/// Serializes every AI4WardMan UI operation on one VS Code window.
pub struct WindowUiGuard {
    window_id: String,
    _guard: OwnedMutexGuard<()>,
}

/// Serializes AI4WardMan's own clipboard critical sections (global).
pub struct ClipboardGuard {
    _guard: OwnedMutexGuard<()>,
}

impl WindowUiGuard {
    pub fn window_id(&self) -> &str {
        &self.window_id
    }
}

impl AutomationLocks {
    pub async fn window(&self, window_id: &str) -> WindowUiGuard {
        let lock = {
            let mut windows = self
                .windows
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            windows
                .entry(window_id.to_string())
                .or_insert_with(|| Arc::new(AsyncMutex::new(())))
                .clone()
        };
        WindowUiGuard {
            window_id: window_id.to_string(),
            _guard: lock.lock_owned().await,
        }
    }

    /// Requires the Window UI guard as proof of lock ordering.
    pub async fn clipboard(&self, _held: &WindowUiGuard) -> ClipboardGuard {
        ClipboardGuard {
            _guard: self.clipboard.clone().lock_owned().await,
        }
    }

    pub async fn window_and_clipboard(&self, window_id: &str) -> (WindowUiGuard, ClipboardGuard) {
        let window = self.window(window_id).await;
        let clipboard = self.clipboard(&window).await;
        (window, clipboard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn same_window_is_serialized_and_other_windows_are_not() {
        let locks = Arc::new(AutomationLocks::default());
        let first = locks.window("w1").await;
        assert_eq!(first.window_id(), "w1");

        // A different window is free.
        let other = tokio::time::timeout(Duration::from_millis(50), locks.window("w2")).await;
        assert!(other.is_ok());

        // The same window waits until the first guard is dropped.
        let pending = {
            let locks = locks.clone();
            tokio::spawn(async move { locks.window("w1").await.window_id().to_string() })
        };
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(!pending.is_finished());
        drop(first);
        assert_eq!(pending.await.unwrap(), "w1");
    }

    #[tokio::test]
    async fn clipboard_is_global() {
        let locks = Arc::new(AutomationLocks::default());
        let (_window, _clipboard) = locks.window_and_clipboard("w1").await;
        let other_window = locks.window("w2").await;
        let blocked =
            tokio::time::timeout(Duration::from_millis(50), locks.clipboard(&other_window)).await;
        assert!(blocked.is_err());
    }
}
