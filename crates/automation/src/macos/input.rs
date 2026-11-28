//! Window activation, focus and synthetic key presses.

use std::thread::sleep;
use std::time::Duration;

use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::{AppError, AppResult};
use core_foundation::base::{CFType, TCFType};
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;
use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation, CGKeyCode};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::window::{
    copy_window_info, kCGNullWindowID, kCGWindowLayer, kCGWindowListExcludeDesktopElements,
    kCGWindowListOptionOnScreenOnly, kCGWindowOwnerPID,
};

use super::ax::AxElement;
use crate::constants::ax::{
    ACTION_RAISE, ATTR_FOCUSED, ATTR_FOCUSED_ELEMENT, ATTR_FRONTMOST, ATTR_MAIN,
};
use crate::constants::keys::{KEY_ESCAPE, KEY_RETURN, KEY_V};
use crate::constants::timing::{
    FOCUS_WAIT_ATTEMPTS, FOCUS_WAIT_MILLIS, KEY_EVENT_GAP_MILLIS, PASTE_SETTLE_MILLIS,
};

fn pause(millis: u64) {
    sleep(Duration::from_millis(millis));
}

/// Owner of the front-most normal window.
///
/// The system-wide `AXFocusedApplication` query fails with
/// kAXErrorCannotComplete while Electron apps are focused, so the on-screen
/// window list (ordered front to back) is used instead.
pub fn frontmost_pid() -> Option<i32> {
    let windows = copy_window_info(
        kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements,
        kCGNullWindowID,
    )?;
    // SAFETY: framework-provided constant keys.
    let (layer_key, owner_key) = unsafe {
        (
            CFString::wrap_under_get_rule(kCGWindowLayer),
            CFString::wrap_under_get_rule(kCGWindowOwnerPID),
        )
    };
    let number = |dictionary: &CFDictionary<CFString, CFType>, key: &CFString| {
        dictionary
            .find(key)
            .and_then(|value| value.downcast::<CFNumber>())
            .and_then(|value| value.to_i64())
    };
    windows.get_all_values().into_iter().find_map(|item| {
        // SAFETY: every element of the window list is a CFDictionary.
        let dictionary: CFDictionary<CFString, CFType> =
            unsafe { CFDictionary::wrap_under_get_rule(item as CFDictionaryRef) };
        (number(&dictionary, &layer_key) == Some(0))
            .then(|| number(&dictionary, &owner_key))
            .flatten()
            .and_then(|pid| i32::try_from(pid).ok())
    })
}

fn is_frontmost(app: &AxElement, window: &AxElement) -> bool {
    app.string(ATTR_FRONTMOST).as_deref() == Some("true")
        && window.string(ATTR_MAIN).as_deref() == Some("true")
}

/// Brings the VS Code window to the front so key events reach it.
pub fn activate_window(app: &AxElement, window: &AxElement, pid: i32) -> AppResult<()> {
    app.set_bool(ATTR_FRONTMOST, true)?;
    let _ = window.perform(ACTION_RAISE);
    let _ = window.set_bool(ATTR_MAIN, true);
    for _ in 0..FOCUS_WAIT_ATTEMPTS {
        if is_frontmost(app, window) && frontmost_pid().is_none_or(|front| front == pid) {
            return Ok(());
        }
        pause(FOCUS_WAIT_MILLIS);
    }
    Err(AppError::new(
        ErrorCode::UiStateUnknown,
        "VS Code did not become frontmost",
    ))
}

/// Gives the previous app its focus back after a short UI operation.
pub fn restore_frontmost(previous: Option<i32>, current: i32) {
    if let Some(pid) = previous.filter(|pid| *pid != current)
        && let Some(app) = AxElement::application(pid)
    {
        let _ = app.set_bool(ATTR_FRONTMOST, true);
    }
}

/// Focuses an element and waits until the app reports it as focused.
pub fn focus(app: &AxElement, element: &AxElement) -> AppResult<()> {
    element.set_bool(ATTR_FOCUSED, true)?;
    for _ in 0..FOCUS_WAIT_ATTEMPTS {
        if app.element(ATTR_FOCUSED_ELEMENT).as_ref() == Some(element) {
            return Ok(());
        }
        pause(FOCUS_WAIT_MILLIS);
    }
    Err(AppError::new(
        ErrorCode::UiStateUnknown,
        "chat input did not take focus",
    ))
}

fn post_key(code: CGKeyCode, flags: CGEventFlags) -> AppResult<()> {
    let keyboard_error =
        || AppError::new(ErrorCode::UiStateUnknown, "cannot create keyboard event");
    let source =
        CGEventSource::new(CGEventSourceStateID::HIDSystemState).map_err(|_| keyboard_error())?;
    for key_down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.clone(), code, key_down)
            .map_err(|_| keyboard_error())?;
        event.set_flags(flags);
        event.post(CGEventTapLocation::HID);
        pause(KEY_EVENT_GAP_MILLIS);
    }
    Ok(())
}

/// ⌘V then Return in the focused input.
pub fn paste_and_send() -> AppResult<()> {
    post_key(KEY_V, CGEventFlags::CGEventFlagCommand)?;
    pause(PASTE_SETTLE_MILLIS);
    post_key(KEY_RETURN, CGEventFlags::CGEventFlagNull)
}

/// Closes an open menu or quick pick.
pub fn press_escape() -> AppResult<()> {
    post_key(KEY_ESCAPE, CGEventFlags::CGEventFlagNull)
}

/// Opens the focused list row.
pub fn press_return() -> AppResult<()> {
    post_key(KEY_RETURN, CGEventFlags::CGEventFlagNull)
}
