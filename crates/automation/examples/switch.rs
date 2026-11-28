//! Manual check of session switching: open a new empty session, then switch
//! back to the session titled <title>, and print the visible session.
//! `cargo run -p ai4wardman-automation --example switch -- <provider> <folder> <title>`

use ai4wardman_application::services::select_window;
use ai4wardman_automation::platform_automation;
use ai4wardman_domain::enums::ProviderType;

fn main() {
    let mut args = std::env::args().skip(1);
    let provider: ProviderType = args.next().unwrap_or_default().parse().expect("provider");
    let folder = args.next().expect("folder");
    let title = args.next().expect("title");
    let automation = platform_automation();
    let windows = automation.vscode.list_windows().expect("windows");
    let window = select_window(&windows, &folder)
        .expect("window")
        .window
        .clone();
    let chat = &automation.chat;
    println!("before:  {:?}", chat.visible_session(&window, provider));
    println!("create:  {:?}", chat.create_session(&window, provider));
    println!("empty:   {:?}", chat.visible_session(&window, provider));
    println!(
        "switch:  {:?}",
        chat.switch_session(&window, provider, &title)
    );
    println!("after:   {:?}", chat.visible_session(&window, provider));
    println!(
        "missing: {:?}",
        chat.switch_session(&window, provider, "no such session title 42")
    );
}
