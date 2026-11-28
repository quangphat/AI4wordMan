//! End-to-end check against a real VS Code window (manual validation, L3 §14.3).
//! `cargo run -p ai4wardman-automation --example e2e -- <claude|copilot> <sandbox folder>`
//! Opens the folder in VS Code, creates a session, sends a harmless prompt,
//! waits for completion and copies the answer through the clipboard.

use std::thread::sleep;
use std::time::{Duration, Instant};

use ai4wardman_application::services::select_window;
use ai4wardman_automation::platform_automation;
use ai4wardman_domain::enums::{GenerationState, ProviderType};
use ai4wardman_domain::utils::fingerprint::session_fingerprint;

const MARKER: &str = "AI4WARDMAN E2E OK";

fn main() {
    let mut args = std::env::args().skip(1);
    let provider: ProviderType = args.next().unwrap_or_default().parse().expect("provider");
    let folder = args.next().expect("sandbox folder");
    let prompt =
        format!("Reply with exactly this text and nothing else, without using any tools: {MARKER}");
    let automation = platform_automation();
    let (vscode, chat) = (&automation.vscode, &automation.chat);
    vscode.ensure_permissions().expect("accessibility");

    let started = Instant::now();
    let window = loop {
        let windows = vscode.list_windows().expect("windows");
        if let Some(found) = select_window(&windows, &folder) {
            break found.window.clone();
        }
        if started.elapsed() < Duration::from_secs(1) {
            vscode.launch_workspace(&folder).expect("launch");
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "window did not appear"
        );
        sleep(Duration::from_secs(1));
    };
    println!("window: {window:?} after {:?}", started.elapsed());

    let step = |name: &str, result: Result<(), ai4wardman_domain::AppError>| {
        println!(
            "{name}: {}",
            match &result {
                Ok(()) => "ok".into(),
                Err(e) => e.to_string(),
            }
        );
        result.is_ok()
    };
    if !step("locate_panel", chat.locate_panel(&window, provider)) {
        return;
    }
    if !step("create_session", chat.create_session(&window, provider)) {
        return;
    }
    println!(
        "visible after create: {:?}",
        chat.visible_session(&window, provider)
    );
    if !step(
        "submit_prompt",
        chat.submit_prompt(&window, provider, &prompt),
    ) {
        return;
    }

    let started = Instant::now();
    let mut seen_generating = false;
    loop {
        sleep(Duration::from_secs(2));
        if let Ok(Some(permission)) = chat.permission_prompt(&window, provider) {
            println!("permission requested: {}", permission.summary);
            break;
        }
        let state = chat.generation_state(&window, provider);
        println!("{:>5.1}s state: {state:?}", started.elapsed().as_secs_f32());
        match state {
            Ok(GenerationState::Generating) => seen_generating = true,
            Ok(GenerationState::Idle)
                if seen_generating || started.elapsed() > Duration::from_secs(8) =>
            {
                break;
            }
            Err(_) => break,
            _ => {}
        }
        if started.elapsed() > Duration::from_secs(180) {
            println!("timeout");
            break;
        }
    }

    let visible = chat.visible_session(&window, provider);
    println!("visible session: {visible:?}");
    println!(
        "fingerprint matches prompt: {}",
        visible.as_ref().ok().and_then(|v| v.fingerprint.clone()) == session_fingerprint(&prompt)
    );
    match chat.copy_last_response(&window, provider) {
        Ok(text) => println!(
            "copied ({} chars): {:?} -> contains marker: {}",
            text.len(),
            text.chars().take(200).collect::<String>(),
            text.contains(MARKER)
        ),
        Err(error) => println!("copy_last_response: {error}"),
    }
}
