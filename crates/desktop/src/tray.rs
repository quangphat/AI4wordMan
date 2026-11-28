//! Menu bar item: the app keeps running in the background without a window
//! (L2 §4) and is reopened or quit from here.

use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::constants::tray::{MENU_OPEN_SETTINGS, MENU_QUIT, TRAY_ICON_SIZE, TRAY_TOOLTIP};
use crate::infrastructures::icon::tray_icon_rgba;

/// What the user picked in the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    OpenSettings,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    open_id: MenuId,
    quit_id: MenuId,
}

impl Tray {
    /// Must run on the main thread once the event loop is running.
    pub fn create() -> Result<Self, String> {
        let open = MenuItem::new(MENU_OPEN_SETTINGS, true, None);
        let quit = MenuItem::new(MENU_QUIT, true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit])
            .map_err(|error| error.to_string())?;
        let icon = Icon::from_rgba(tray_icon_rgba(), TRAY_ICON_SIZE, TRAY_ICON_SIZE)
            .map_err(|error| error.to_string())?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip(TRAY_TOOLTIP)
            .with_icon_templated(icon)
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            _icon: tray,
            open_id: open.id().clone(),
            quit_id: quit.id().clone(),
        })
    }

    /// Drains menu clicks since the last poll.
    pub fn poll(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.open_id {
                actions.push(TrayAction::OpenSettings);
            } else if event.id == self.quit_id {
                actions.push(TrayAction::Quit);
            }
        }
        actions
    }
}
