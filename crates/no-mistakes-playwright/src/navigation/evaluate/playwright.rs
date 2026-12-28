//! Playwright objects cannot be URL arguments. Keep their origin through
//! chains without assuming that a new page uses the project's base URL.
use super::{Arguments, Evaluator, Site, Value, Values};
use Handle::{
    ApiResponse, Browser, BrowserType, Client, Context, Frame, FrameLocator, Locator, Namespace,
    Page, Request, RequestFactory, Response,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Handle {
    Page,
    Context,
    Browser,
    BrowserType,
    Frame,
    Locator,
    FrameLocator,
    Request,
    Response,
    Client,
    ApiResponse,
    RequestFactory,
    Expect,
    Namespace,
}

pub(super) fn is_page(value: Value) -> bool {
    matches!(
        value,
        Value::Page | Value::UnknownBase | Value::Playwright(Handle::Page)
    )
}

impl Handle {
    fn receiver(value: Value) -> Option<Self> {
        match value {
            Value::Page | Value::UnknownBase => Some(Page),
            Value::Playwright(handle) => Some(handle),
            _ => None,
        }
    }

    pub(super) fn property(value: Value, name: &str) -> Value {
        match (Self::receiver(value), name) {
            (Some(Page | Context), "request") => Value::Playwright(Client),
            (Some(Namespace), "chromium" | "firefox" | "webkit") => Value::Playwright(BrowserType),
            (Some(Namespace), "request") => Value::Playwright(RequestFactory),
            _ => Value::Unknown,
        }
    }

    fn method(self, name: &str) -> Option<Self> {
        Some(match (self, name) {
            (Page, "context")
            | (Browser, "newContext")
            | (BrowserType, "launchPersistentContext") => Context,
            (Context, "browser") | (BrowserType, "launch" | "connect" | "connectOverCDP") => {
                Browser
            }
            (Browser | Context, "newPage") | (Page, "opener") | (Frame | Locator, "page") => Page,
            (Page, "frame" | "mainFrame")
            | (Frame, "parentFrame")
            | (Request | Response, "frame") => Frame,
            (
                Page | Frame | Locator | FrameLocator,
                "locator" | "getByAltText" | "getByLabel" | "getByPlaceholder" | "getByRole"
                | "getByTestId" | "getByText" | "getByTitle",
            ) => Locator,
            (Locator, "first" | "last" | "nth" | "filter" | "and" | "or")
            | (FrameLocator, "owner") => Locator,
            (Page | Frame | Locator | FrameLocator, "frameLocator")
            | (Locator, "contentFrame")
            | (FrameLocator, "first" | "last" | "nth") => FrameLocator,
            (Page, "waitForRequest")
            | (Response, "request")
            | (Request, "redirectedFrom" | "redirectedTo") => Request,
            (Page, "waitForResponse") | (Request, "response") => Response,
            (RequestFactory, "newContext") => Client,
            (Client, "get" | "put" | "post" | "patch" | "delete" | "head" | "fetch") => ApiResponse,
            _ => return None,
        })
    }
}

impl Evaluator<'_> {
    pub(super) fn playwright_call(
        &mut self,
        site: Site,
        objects: &Values,
        name: &str,
        arguments: &Arguments,
    ) -> Option<Values> {
        let mut results = Values::default();
        for object in objects.iter() {
            // A user-defined receiver with the same method could return a URL.
            let receiver = Handle::receiver(object)?;
            let item = match (receiver, name) {
                (Page, "frames") | (Frame, "childFrames") => Some(Frame),
                (Context, "pages") => Some(Page),
                (Browser, "contexts") => Some(Context),
                (Locator, "all") => Some(Locator),
                _ => None,
            };
            if let Some(item) = item {
                results.extend(&self.new_array(site, &Values::one(Value::Playwright(item))));
            } else if name == "waitForEvent" {
                for event in arguments.given.first()?.iter() {
                    let Value::Text(id) = event else { return None };
                    let handle = match (receiver, self.texts[id as usize].as_str()) {
                        (Page, "popup") | (Context, "page") => Page,
                        (Page, "frameattached" | "framedetached" | "framenavigated") => Frame,
                        (Page | Context, "request" | "requestfailed" | "requestfinished") => {
                            Request
                        }
                        (Page | Context, "response") => Response,
                        _ => return None,
                    };
                    results.insert(Value::Playwright(handle));
                }
            } else {
                results.insert(Value::Playwright(receiver.method(name)?));
            }
        }
        if results.is_empty() {
            return None;
        }
        // Event predicates and other callbacks remain reachable.
        self.escape_arguments(arguments);
        Some(results)
    }
}
