//! Automation constants. Provider selectors were taken from the real
//! Accessibility trees of VS Code 1.146 + Claude Code 2.1.332 + built-in
//! Copilot Chat (see docs/decisions/0005). They are the first thing to update
//! when a VS Code or extension release changes its UI.

pub mod ax;
pub mod claude;
pub mod copilot;
pub mod keys;
pub mod timing;
pub mod vscode;
