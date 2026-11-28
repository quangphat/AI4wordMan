//! Declarative element search over the Accessibility tree. Every provider
//! driver is written in terms of these selectors.

use super::ax::{AxElement, NodeInfo};
use crate::constants::ax::ROLE_STATIC_TEXT;
use crate::constants::timing::MAX_SEARCH_NODES;

/// All set fields must match.
#[derive(Debug, Clone, Copy, Default)]
pub struct Selector<'a> {
    pub role: Option<&'a str>,
    pub subrole: Option<&'a str>,
    pub dom_id: Option<&'a str>,
    pub class: Option<&'a str>,
    pub class_prefix: Option<&'a str>,
    pub description: Option<&'a str>,
    pub description_prefix: Option<&'a str>,
    pub name: Option<&'a str>,
    pub name_prefix: Option<&'a str>,
}

impl Selector<'_> {
    pub fn matches(&self, node: &NodeInfo) -> bool {
        self.role.is_none_or(|role| node.role == role)
            && self.subrole.is_none_or(|subrole| node.subrole == subrole)
            && self.dom_id.is_none_or(|id| node.dom_id == id)
            && self.class.is_none_or(|class| node.has_class(class))
            && self
                .class_prefix
                .is_none_or(|prefix| node.has_class_prefix(prefix))
            && self.description.is_none_or(|text| node.description == text)
            && self
                .description_prefix
                .is_none_or(|prefix| node.description.starts_with(prefix))
            && self.name.is_none_or(|text| node.name() == text)
            && self
                .name_prefix
                .is_none_or(|prefix| node.name().starts_with(prefix))
    }
}

/// Depth-first visit (document order). `visit` returns `false` to stop.
pub fn walk(root: &AxElement, mut visit: impl FnMut(&AxElement, &NodeInfo) -> bool) {
    let mut stack = vec![root.clone()];
    let mut visited = 0;
    while let Some(element) = stack.pop() {
        visited += 1;
        if visited > MAX_SEARCH_NODES {
            return;
        }
        let info = element.info();
        if !visit(&element, &info) {
            return;
        }
        let mut children = element.children();
        children.reverse();
        stack.extend(children);
    }
}

pub fn find_first(root: &AxElement, selector: &Selector<'_>) -> Option<AxElement> {
    let mut found = None;
    walk(root, |element, info| {
        if selector.matches(info) {
            found = Some(element.clone());
            return false;
        }
        true
    });
    found
}

pub fn find_all(root: &AxElement, selector: &Selector<'_>) -> Vec<(AxElement, NodeInfo)> {
    let mut found = Vec::new();
    walk(root, |element, info| {
        if selector.matches(info) {
            found.push((element.clone(), info.clone()));
        }
        true
    });
    found
}

pub fn find_last(root: &AxElement, selector: &Selector<'_>) -> Option<AxElement> {
    find_all(root, selector).pop().map(|(element, _)| element)
}

/// Visible text under an element (static texts joined by spaces).
pub fn text_content(root: &AxElement, max_chars: usize) -> String {
    let mut text = String::new();
    walk(root, |_, info| {
        if info.role == ROLE_STATIC_TEXT && !info.value.trim().is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(info.value.trim());
        }
        text.chars().count() < max_chars
    });
    text
}

/// Accessible name, falling back to the element's text content.
pub fn label_of(element: &AxElement, info: &NodeInfo) -> String {
    let name = info.name().trim();
    if name.is_empty() {
        text_content(element, 200)
    } else {
        name.to_string()
    }
}
