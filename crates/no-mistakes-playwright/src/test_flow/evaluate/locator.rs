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

pub(super) enum LocatorReceiver {
    Page(u32),
    Locator(Location),
    FrameLocator(Location),
}

pub(super) trait LocatorValue: Sized {
    fn as_locator_receiver(&self) -> Option<LocatorReceiver>;
    fn as_locator_arg(&self) -> Option<LocatorArg>;
    fn from_locator_chain(chain: LocatorChain) -> Self;
}

macro_rules! impl_locator_value {
    ($ty:ty) => {
        impl $crate::test_flow::evaluate::locator::LocatorValue for $ty {
            fn as_locator_receiver(&self) -> Option<$crate::test_flow::evaluate::locator::LocatorReceiver> {
                match self {
                    Self::Page(page) => Some($crate::test_flow::evaluate::locator::LocatorReceiver::Page(*page)),
                    Self::Locator(loc) => Some($crate::test_flow::evaluate::locator::LocatorReceiver::Locator(loc.clone())),
                    Self::FrameLocator(loc) => Some($crate::test_flow::evaluate::locator::LocatorReceiver::FrameLocator(loc.clone())),
                    _ => None,
                }
            }
            fn as_locator_arg(&self) -> Option<$crate::test_flow::evaluate::locator::LocatorArg> {
                match self {
                    Self::Number(index) => Some($crate::test_flow::evaluate::locator::LocatorArg::Number(*index)),
                    Self::Text(text) => Some($crate::test_flow::evaluate::locator::LocatorArg::Text(text.clone())),
                    _ => None,
                }
            }
            fn from_locator_chain(chain: $crate::test_flow::evaluate::locator::LocatorChain) -> Self {
                match chain {
                    $crate::test_flow::evaluate::locator::LocatorChain::Locator(loc) => Self::Locator(loc),
                    $crate::test_flow::evaluate::locator::LocatorChain::FrameLocator(loc) => Self::FrameLocator(loc),
                }
            }
        }
    };
}
pub(super) use impl_locator_value;
impl_locator_value!(Runtime<'_>);

pub(super) fn chain<T: LocatorValue>(receiver: &T, method: &str, args: &[T]) -> Option<T> {
    let (location, is_locator, is_frame) = match receiver.as_locator_receiver()? {
        LocatorReceiver::Page(page) => (Location::root(page), false, false),
        LocatorReceiver::Locator(loc) => (loc, true, false),
        LocatorReceiver::FrameLocator(loc) => (loc, false, true),
    };
    let arg = match args {
        [single] => single.as_locator_arg(),
        _ => None,
    };
    chain_location(location, is_locator, is_frame, method, args.is_empty(), arg)
        .map(T::from_locator_chain)
}
