use super::Runtime;
use crate::playwright::test_flow::LOCATORS;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Location {
    pub(super) page: u32,
    frame: Option<Rc<FramePath>>,
    selector: Option<Rc<Selector>>,
}

#[derive(PartialEq)]
struct FramePath {
    parent: Option<Rc<FramePath>>,
    owner: Option<Rc<Selector>>,
}

struct Selector {
    parent: Option<Rc<Selector>>,
    method: &'static str,
    argument: Option<Argument>,
}

#[derive(PartialEq)]
enum Argument {
    Text(Arc<str>),
    Index(f64),
}

impl PartialEq for Selector {
    fn eq(&self, other: &Self) -> bool {
        // A binding preserves even an opaque selector. Independent traversals
        // need static arguments and the same parent chain.
        std::ptr::eq(self, other)
            || (self.method == other.method
                && self.argument.is_some()
                && self.argument == other.argument
                && self.parent == other.parent)
    }
}

impl Location {
    pub(super) fn same_frame(&self, other: &Self) -> bool {
        self.page == other.page && self.frame == other.frame
    }

    pub(super) fn select(mut self, method: &'static str, args: &[Runtime<'_>]) -> Self {
        let (method, argument) = match (method, args) {
            ("first", []) => ("nth", Some(Argument::Index(0.0))),
            ("last", []) => ("nth", Some(Argument::Index(-1.0))),
            ("nth", [Runtime::Number(index)]) => (method, Some(Argument::Index(*index))),
            (_, [Runtime::Text(text)]) => (method, Some(Argument::Text(text.clone()))),
            _ => (method, None),
        };
        self.selector = Some(Rc::new(Selector {
            parent: self.selector,
            method,
            argument,
        }));
        self
    }

    fn enter(mut self) -> Self {
        self.frame = Some(Rc::new(FramePath {
            parent: self.frame,
            owner: self.selector.take(),
        }));
        self
    }

    fn owner(mut self) -> Option<Self> {
        let frame = self.frame?;
        self.frame = frame.parent.clone();
        self.selector = frame.owner.clone();
        Some(self)
    }
}

pub(super) fn chain<'a>(
    receiver: &Runtime<'a>,
    method: &str,
    args: &[Runtime<'a>],
) -> Option<Runtime<'a>> {
    let location = match receiver {
        Runtime::Page(page) => Location {
            page: *page,
            frame: None,
            selector: None,
        },
        Runtime::Locator(location) | Runtime::FrameLocator(location) => location.clone(),
        _ => return None,
    };
    let locator = matches!(receiver, Runtime::Locator(_));
    let frame = matches!(receiver, Runtime::FrameLocator(_));
    match method {
        "frameLocator" => Some(Runtime::FrameLocator(
            location.select("locator", args).enter(),
        )),
        "contentFrame" if locator => Some(Runtime::FrameLocator(location.enter())),
        "owner" if frame => Some(Runtime::Locator(location.owner()?)),
        "describe" if locator => Some(Runtime::Locator(location)),
        _ => {
            let method = LOCATORS.iter().copied().find(|name| *name == method)?;
            if frame && matches!(method, "first" | "last" | "nth") {
                Some(Runtime::FrameLocator(
                    location.owner()?.select(method, args).enter(),
                ))
            } else {
                Some(Runtime::Locator(location.select(method, args)))
            }
        }
    }
}
