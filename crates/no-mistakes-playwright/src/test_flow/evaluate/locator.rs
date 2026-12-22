use super::Runtime;
use crate::test_flow::LOCATORS;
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

pub(super) enum LocatorArg {
    Text(Arc<str>),
    Number(f64),
}

pub(super) enum LocatorChain {
    Locator(Location),
    FrameLocator(Location),
}

impl Location {
    pub(super) fn root(page: u32) -> Self {
        Self {
            page,
            frame: None,
            selector: None,
        }
    }

    pub(super) fn same_frame(&self, other: &Self) -> bool {
        self.page == other.page && self.frame == other.frame
    }

    pub(super) fn select(self, method: &'static str, args: &[Runtime<'_>]) -> Self {
        let arg = match args {
            [Runtime::Number(index)] => Some(LocatorArg::Number(*index)),
            [Runtime::Text(text)] => Some(LocatorArg::Text(text.clone())),
            _ => None,
        };
        self.select_arg(method, args.is_empty(), arg)
    }

    pub(super) fn select_arg(
        mut self,
        method: &'static str,
        empty_args: bool,
        arg: Option<LocatorArg>,
    ) -> Self {
        let (method, argument) = match (method, empty_args, arg) {
            ("first", true, _) => ("nth", Some(Argument::Index(0.0))),
            ("last", true, _) => ("nth", Some(Argument::Index(-1.0))),
            ("nth", false, Some(LocatorArg::Number(index))) => (method, Some(Argument::Index(index))),
            (_, false, Some(LocatorArg::Text(text))) => (method, Some(Argument::Text(text))),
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

pub(super) fn chain_location(
    location: Location,
    locator: bool,
    frame: bool,
    method: &str,
    empty_args: bool,
    arg: Option<LocatorArg>,
) -> Option<LocatorChain> {
    match method {
        "frameLocator" => Some(LocatorChain::FrameLocator(
            location.select_arg("locator", empty_args, arg).enter(),
        )),
        "contentFrame" if locator => Some(LocatorChain::FrameLocator(location.enter())),
        "owner" if frame => Some(LocatorChain::Locator(location.owner()?)),
        "describe" if locator => Some(LocatorChain::Locator(location)),
        _ => {
            let method = LOCATORS.iter().copied().find(|name| *name == method)?;
            if frame && matches!(method, "first" | "last" | "nth") {
                Some(LocatorChain::FrameLocator(
                    location.owner()?.select_arg(method, empty_args, arg).enter(),
                ))
            } else {
                Some(LocatorChain::Locator(
                    location.select_arg(method, empty_args, arg),
                ))
            }
        }
    }
}

pub(super) fn chain<'a>(
    receiver: &Runtime<'a>,
    method: &str,
    args: &[Runtime<'a>],
) -> Option<Runtime<'a>> {
    let location = match receiver {
        Runtime::Page(page) => Location::root(*page),
        Runtime::Locator(location) | Runtime::FrameLocator(location) => location.clone(),
        _ => return None,
    };
    let arg = match args {
        [Runtime::Number(index)] => Some(LocatorArg::Number(*index)),
        [Runtime::Text(text)] => Some(LocatorArg::Text(text.clone())),
        _ => None,
    };
    let chained = chain_location(
        location,
        matches!(receiver, Runtime::Locator(_)),
        matches!(receiver, Runtime::FrameLocator(_)),
        method,
        args.is_empty(),
        arg,
    )?;
    Some(match chained {
        LocatorChain::Locator(loc) => Runtime::Locator(loc),
        LocatorChain::FrameLocator(loc) => Runtime::FrameLocator(loc),
    })
}
