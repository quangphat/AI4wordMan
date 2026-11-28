//! Probe of the live VS Code UI: no keys or clipboard use. The only UI change
//! is selecting a provider's tab when its panel is hidden behind another tab.
//! `cargo run -p ai4wardman-automation --example probe [-- claude|copilot]`

use ai4wardman_automation::platform_automation;
use ai4wardman_domain::enums::ProviderType;

fn main() {
    let only: Option<ProviderType> = std::env::args().nth(1).and_then(|arg| arg.parse().ok());
    let providers: Vec<ProviderType> = ProviderType::ALL
        .into_iter()
        .filter(|provider| only.is_none_or(|only| only == *provider))
        .collect();
    let automation = platform_automation();
    if let Err(error) = automation.vscode.ensure_permissions() {
        eprintln!("{error}");
        return;
    }
    for provider in ProviderType::ALL {
        println!(
            "{} installed: {}",
            provider.as_str(),
            automation.vscode.is_provider_installed(provider)
        );
    }
    println!(
        "known workspace paths: {:?}",
        automation.vscode.known_workspace_paths()
    );
    let windows = automation.vscode.list_windows().unwrap_or_default();
    for window in windows {
        println!(
            "\nwindow {} pid {} title {:?}",
            window.window.window_id, window.window.pid, window.title
        );
        println!("  document: {:?}", window.document_path);
        for provider in providers.iter().copied() {
            let chat = &automation.chat;
            let panel = chat.locate_panel(&window.window, provider);
            print!(
                "  [{}] panel: {}",
                provider.as_str(),
                match &panel {
                    Ok(()) => "ok".to_string(),
                    Err(error) => error.to_string(),
                }
            );
            if panel.is_ok() {
                let visible = chat.visible_session(&window.window, provider);
                let state = chat.generation_state(&window.window, provider);
                let permission = chat.permission_prompt(&window.window, provider);
                print!(
                    " | state: {:?} | session: {:?} | permission: {:?}",
                    state.map_err(|e| e.to_string()),
                    visible
                        .map(|v| (v.fingerprint, v.title))
                        .map_err(|e| e.to_string()),
                    permission.map(|p| p.is_some()).map_err(|e| e.to_string()),
                );
            }
            println!();
        }
    }
}
