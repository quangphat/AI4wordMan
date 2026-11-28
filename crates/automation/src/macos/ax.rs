//! Safe wrapper over the macOS Accessibility (AXUIElement) C API.

use std::ffi::c_void;

use ai4wardman_domain::enums::ErrorCode;
use ai4wardman_domain::{AppError, AppResult};
use core_foundation::array::{CFArray, CFArrayRef};
use core_foundation::base::{CFEqual, CFRelease, CFRetain, CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::number::CFNumber;
use core_foundation::string::{CFString, CFStringRef};

use crate::constants::ax::{
    ATTR_CHILDREN, ATTR_DESCRIPTION, ATTR_DOM_CLASSES, ATTR_DOM_ID, ATTR_ROLE, ATTR_SUBROLE,
    ATTR_TITLE, ATTR_VALUE, AX_ERROR_API_DISABLED, AX_SUCCESS, TRUSTED_CHECK_OPTION_PROMPT,
};
use crate::constants::timing::AX_MESSAGING_TIMEOUT_SECONDS;

type AxUiElementRef = CFTypeRef;
type AxError = i32;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: CFTypeRef) -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> AxUiElementRef;
    fn AXUIElementCopyAttributeValue(
        element: AxUiElementRef,
        attribute: CFStringRef,
        value: *mut CFTypeRef,
    ) -> AxError;
    fn AXUIElementCopyMultipleAttributeValues(
        element: AxUiElementRef,
        attributes: CFArrayRef,
        options: u32,
        values: *mut CFArrayRef,
    ) -> AxError;
    fn AXUIElementSetAttributeValue(
        element: AxUiElementRef,
        attribute: CFStringRef,
        value: CFTypeRef,
    ) -> AxError;
    fn AXUIElementPerformAction(element: AxUiElementRef, action: CFStringRef) -> AxError;
    fn AXUIElementSetMessagingTimeout(element: AxUiElementRef, timeout: f32) -> AxError;
    fn AXUIElementGetPid(element: AxUiElementRef, pid: *mut i32) -> AxError;
    /// Private but long-stable API: CGWindowID of a window element.
    fn _AXUIElementGetWindow(element: AxUiElementRef, window_id: *mut u32) -> AxError;
}

pub fn is_process_trusted() -> bool {
    // SAFETY: plain C call without arguments.
    unsafe { AXIsProcessTrusted() != 0 }
}

/// Shows the system "grant Accessibility" dialog when not yet trusted.
/// The user still grants the permission manually (L1 §5.1).
pub fn request_trust_prompt() -> bool {
    let options = CFDictionary::from_CFType_pairs(&[(
        CFString::new(TRUSTED_CHECK_OPTION_PROMPT).as_CFType(),
        CFBoolean::true_value().as_CFType(),
    )]);
    // SAFETY: valid CFDictionary for the duration of the call.
    unsafe { AXIsProcessTrustedWithOptions(options.as_CFTypeRef()) != 0 }
}

/// The attributes read for every visited node, in one IPC round trip.
const NODE_ATTRIBUTES: [&str; 7] = [
    ATTR_ROLE,
    ATTR_SUBROLE,
    ATTR_TITLE,
    ATTR_DESCRIPTION,
    ATTR_VALUE,
    ATTR_DOM_ID,
    ATTR_DOM_CLASSES,
];

/// Owned (+1 retained) AXUIElementRef.
pub struct AxElement(AxUiElementRef);

// SAFETY: AXUIElementRef is an immutable CF object; retain/release and AX IPC
// calls are thread-safe.
unsafe impl Send for AxElement {}
unsafe impl Sync for AxElement {}

impl Drop for AxElement {
    fn drop(&mut self) {
        // SAFETY: we own one reference.
        unsafe { CFRelease(self.0) }
    }
}

impl Clone for AxElement {
    fn clone(&self) -> Self {
        // SAFETY: valid CF object; the clone owns a new reference.
        unsafe { CFRetain(self.0) };
        Self(self.0)
    }
}

impl PartialEq for AxElement {
    fn eq(&self, other: &Self) -> bool {
        // SAFETY: both are valid CF objects.
        unsafe { CFEqual(self.0, other.0) != 0 }
    }
}

/// Cheap description of one node, used by selectors.
#[derive(Debug, Clone, Default)]
pub struct NodeInfo {
    pub role: String,
    pub subrole: String,
    pub title: String,
    pub description: String,
    pub value: String,
    pub dom_id: String,
    pub classes: Vec<String>,
}

impl NodeInfo {
    /// Accessible name: title, else description, else value.
    pub fn name(&self) -> &str {
        [&self.title, &self.description, &self.value]
            .into_iter()
            .find(|text| !text.is_empty())
            .map(String::as_str)
            .unwrap_or_default()
    }

    pub fn has_class(&self, class: &str) -> bool {
        self.classes.iter().any(|candidate| candidate == class)
    }

    pub fn has_class_prefix(&self, prefix: &str) -> bool {
        self.classes
            .iter()
            .any(|candidate| candidate.starts_with(prefix))
    }
}

fn ax_error(operation: &str, code: AxError) -> AppError {
    let error_code = if code == AX_ERROR_API_DISABLED {
        ErrorCode::AccessibilityPermissionMissing
    } else {
        ErrorCode::UiStateUnknown
    };
    AppError::new(
        error_code,
        format!("accessibility {operation} failed (AXError {code})"),
    )
}

fn cf_to_string(value: &CFType) -> Option<String> {
    if let Some(text) = value.downcast::<CFString>() {
        return Some(text.to_string());
    }
    if let Some(number) = value.downcast::<CFNumber>() {
        return number
            .to_i64()
            .map(|n| n.to_string())
            .or_else(|| number.to_f64().map(|n| n.to_string()));
    }
    value
        .downcast::<CFBoolean>()
        .map(|flag| bool::from(flag).to_string())
}

fn cf_to_strings(value: &CFType) -> Vec<String> {
    let Some(array) = value.downcast::<CFArray>() else {
        return Vec::new();
    };
    array
        .get_all_values()
        .into_iter()
        // SAFETY: elements of a CFArray are valid CF objects for the array's lifetime.
        .filter_map(|item| unsafe { CFType::wrap_under_get_rule(item) }.downcast::<CFString>())
        .map(|text| text.to_string())
        .collect()
}

impl AxElement {
    /// Takes ownership of a +1 reference.
    fn from_create(raw: AxUiElementRef) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw))
    }

    /// Retains a borrowed reference.
    fn from_get(raw: *const c_void) -> Option<Self> {
        if raw.is_null() {
            return None;
        }
        // SAFETY: non-null CF object borrowed from a container we hold.
        unsafe { CFRetain(raw) };
        Some(Self(raw))
    }

    pub fn application(pid: i32) -> Option<Self> {
        // SAFETY: creates a new element (+1).
        let element = Self::from_create(unsafe { AXUIElementCreateApplication(pid) })?;
        // SAFETY: valid element.
        unsafe { AXUIElementSetMessagingTimeout(element.0, AX_MESSAGING_TIMEOUT_SECONDS) };
        Some(element)
    }

    fn copy_attribute(&self, name: &str) -> Result<CFType, AxError> {
        let attribute = CFString::new(name);
        let mut value: CFTypeRef = std::ptr::null();
        // SAFETY: valid element and attribute; on success `value` is +1.
        let code = unsafe {
            AXUIElementCopyAttributeValue(self.0, attribute.as_concrete_TypeRef(), &mut value)
        };
        if code != AX_SUCCESS || value.is_null() {
            return Err(code);
        }
        // SAFETY: we own the returned reference.
        Ok(unsafe { CFType::wrap_under_create_rule(value) })
    }

    pub fn string(&self, name: &str) -> Option<String> {
        self.copy_attribute(name)
            .ok()
            .as_ref()
            .and_then(cf_to_string)
    }

    pub fn element(&self, name: &str) -> Option<AxElement> {
        let value = self.copy_attribute(name).ok()?;
        Self::from_get(value.as_CFTypeRef())
    }

    pub fn elements(&self, name: &str) -> Vec<AxElement> {
        let Ok(value) = self.copy_attribute(name) else {
            return Vec::new();
        };
        let Some(array) = value.downcast::<CFArray>() else {
            return Vec::new();
        };
        array
            .get_all_values()
            .into_iter()
            .filter_map(Self::from_get)
            .collect()
    }

    pub fn children(&self) -> Vec<AxElement> {
        self.elements(ATTR_CHILDREN)
    }

    /// Reads role, names, DOM id and classes in a single IPC call.
    pub fn info(&self) -> NodeInfo {
        let names: Vec<CFString> = NODE_ATTRIBUTES
            .iter()
            .map(|name| CFString::new(name))
            .collect();
        let names = CFArray::from_CFTypes(&names);
        let mut values: CFArrayRef = std::ptr::null();
        // SAFETY: valid element and attribute array; on success `values` is +1.
        let code = unsafe {
            AXUIElementCopyMultipleAttributeValues(
                self.0,
                names.as_concrete_TypeRef(),
                0,
                &mut values,
            )
        };
        if code != AX_SUCCESS || values.is_null() {
            return NodeInfo::default();
        }
        // SAFETY: we own the returned array.
        let values: CFArray = unsafe { CFArray::wrap_under_create_rule(values) };
        let items: Vec<CFType> = values
            .get_all_values()
            .into_iter()
            // SAFETY: valid elements of the owned array.
            .map(|item| unsafe { CFType::wrap_under_get_rule(item) })
            .collect();
        // Missing attributes come back as AXValue errors, which convert to None.
        let text = |index: usize| items.get(index).and_then(cf_to_string).unwrap_or_default();
        NodeInfo {
            role: text(0),
            subrole: text(1),
            title: text(2),
            description: text(3),
            value: text(4),
            dom_id: text(5),
            classes: items.get(6).map(cf_to_strings).unwrap_or_default(),
        }
    }

    pub fn set_bool(&self, name: &str, value: bool) -> AppResult<()> {
        let attribute = CFString::new(name);
        let flag = CFBoolean::from(value);
        // SAFETY: valid element, attribute and value.
        let code = unsafe {
            AXUIElementSetAttributeValue(
                self.0,
                attribute.as_concrete_TypeRef(),
                flag.as_CFTypeRef(),
            )
        };
        if code == AX_SUCCESS {
            Ok(())
        } else {
            Err(ax_error(name, code))
        }
    }

    pub fn perform(&self, action: &str) -> AppResult<()> {
        let action_name = CFString::new(action);
        // SAFETY: valid element and action name.
        let code = unsafe { AXUIElementPerformAction(self.0, action_name.as_concrete_TypeRef()) };
        if code == AX_SUCCESS {
            Ok(())
        } else {
            Err(ax_error(action, code))
        }
    }

    pub fn pid(&self) -> Option<i32> {
        let mut pid = 0;
        // SAFETY: valid element and out pointer.
        (unsafe { AXUIElementGetPid(self.0, &mut pid) } == AX_SUCCESS).then_some(pid)
    }

    /// CGWindowID: stable for the window's lifetime.
    pub fn window_id(&self) -> Option<u32> {
        let mut id = 0;
        // SAFETY: valid element and out pointer.
        (unsafe { _AXUIElementGetWindow(self.0, &mut id) } == AX_SUCCESS && id != 0).then_some(id)
    }
}
