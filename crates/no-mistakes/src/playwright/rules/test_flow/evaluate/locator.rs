use super::Runtime;
use crate::playwright::test_flow::LOCATORS;
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub(super) struct Location {
    pub(super) page: u32,
    frame: Option<Rc<FramePath>>,
}

struct FramePath {
    parent: Option<Rc<FramePath>>,
    selector: Option<std::sync::Arc<str>>,
}

impl PartialEq for FramePath {
    fn eq(&self, other: &Self) -> bool {
        // A binding preserves even an opaque traversal. Independent traversals
        // need literal selectors and the same parent chain.
        std::ptr::eq(self, other)
            || (self.selector.is_some()
                && self.selector == other.selector
                && self.parent == other.parent)
    }
}

pub(super) fn chain<'a>(
    receiver: &Runtime<'a>,
    method: &str,
    args: &[Runtime<'a>],
) -> Option<Runtime<'a>> {
    let mut location = match receiver {
        Runtime::Page(page) => Location {
            page: *page,
            frame: None,
        },
        Runtime::Locator(location) | Runtime::FrameLocator(location) => location.clone(),
        _ => return None,
    };
    let locator = matches!(receiver, Runtime::Locator(_));
    let frame = matches!(receiver, Runtime::FrameLocator(_));
    if method == "frameLocator" || (locator && method == "contentFrame") {
        let selector = match args {
            [Runtime::Text(text)] if !locator => Some(text.clone()),
            _ => None,
        };
        location.frame = Some(Rc::new(FramePath {
            parent: location.frame,
            selector,
        }));
        return Some(Runtime::FrameLocator(location));
    }
    match method {
        "first" | "last" | "nth" if frame => {
            location.frame = Some(Rc::new(FramePath {
                parent: location.frame?.parent.clone(),
                selector: None,
            }));
            Some(Runtime::FrameLocator(location))
        }
        "owner" if frame => {
            location.frame = location.frame?.parent.clone();
            Some(Runtime::Locator(location))
        }
        "describe" if locator => Some(Runtime::Locator(location)),
        _ if LOCATORS.contains(&method) => Some(Runtime::Locator(location)),
        _ => None,
    }
}
