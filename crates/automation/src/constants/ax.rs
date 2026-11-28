//! macOS Accessibility attribute, action and role names.

pub const ATTR_ROLE: &str = "AXRole";
pub const ATTR_SUBROLE: &str = "AXSubrole";
pub const ATTR_TITLE: &str = "AXTitle";
pub const ATTR_DESCRIPTION: &str = "AXDescription";
pub const ATTR_VALUE: &str = "AXValue";
pub const ATTR_DOM_ID: &str = "AXDOMIdentifier";
pub const ATTR_DOM_CLASSES: &str = "AXDOMClassList";
pub const ATTR_CHILDREN: &str = "AXChildren";
pub const ATTR_PARENT: &str = "AXParent";
pub const ATTR_WINDOWS: &str = "AXWindows";
pub const ATTR_DOCUMENT: &str = "AXDocument";
pub const ATTR_FOCUSED: &str = "AXFocused";
pub const ATTR_FOCUSED_ELEMENT: &str = "AXFocusedUIElement";
pub const ATTR_FRONTMOST: &str = "AXFrontmost";
pub const ATTR_MAIN: &str = "AXMain";
/// Electron/Chromium only builds the web accessibility tree when this is set.
pub const ATTR_MANUAL_ACCESSIBILITY: &str = "AXManualAccessibility";
pub const TRUSTED_CHECK_OPTION_PROMPT: &str = "AXTrustedCheckOptionPrompt";

pub const ACTION_PRESS: &str = "AXPress";
pub const ACTION_RAISE: &str = "AXRaise";
/// Opens the element's context menu.
pub const ACTION_SHOW_MENU: &str = "AXShowMenu";

pub const ROLE_BUTTON: &str = "AXButton";
pub const ROLE_GROUP: &str = "AXGroup";
pub const ROLE_HEADING: &str = "AXHeading";
pub const ROLE_STATIC_TEXT: &str = "AXStaticText";
pub const ROLE_TEXT_AREA: &str = "AXTextArea";
pub const ROLE_MENU_ITEM: &str = "AXMenuItem";
pub const ROLE_RADIO_BUTTON: &str = "AXRadioButton";
pub const SUBROLE_TAB_BUTTON: &str = "AXTabButton";
/// AXValue of a selected tab.
pub const VALUE_SELECTED: &str = "1";
/// Activity-bar items carry this class; view tabs in side bars and editors do not.
pub const ACTIVITY_BAR_ITEM_CLASS: &str = "icon";
pub const SUBROLE_STANDARD_WINDOW: &str = "AXStandardWindow";
pub const SUBROLE_DOCUMENT_ARTICLE: &str = "AXDocumentArticle";

/// AXError values with special meaning.
pub const AX_SUCCESS: i32 = 0;
pub const AX_ERROR_API_DISABLED: i32 = -25211;
