//! Every way Playwright's types hand out a page, frame, context, browser,
//! element handle, or locator, and whether the check tracks what comes back.
//! Both evaluators read this table. An untracked route leaves a followed helper
//! `incomplete`; test bodies keep treating its result as unknown.

/// What a method is called on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Handle {
    Page,
    Context,
    Locator,
    FrameLocator,
    /// Anything the check does not track: a frame, element handle, browser,
    /// dialog, response, and so on.
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Tracked,
    Untracked,
}

use Handle::{Context, FrameLocator, Locator, Page, Unknown};
use Route::{Tracked, Untracked};

/// Locator getters that pages, locators, and frame locators share.
const GETTERS: &[&str] = &[
    "locator",
    "frameLocator",
    "getByAltText",
    "getByLabel",
    "getByPlaceholder",
    "getByRole",
    "getByTestId",
    "getByText",
    "getByTitle",
];

/// Listeners receive pages and frames in code the check does not follow.
const LISTENERS: &[&str] = &["on", "once", "addListener", "prependListener"];

const ROUTES: &[(Handle, &[&str], Route)] = &[
    (Page, GETTERS, Tracked),
    (Page, &["context"], Tracked),
    (
        Page,
        &[
            "$",
            "$$",
            "addLocatorHandler",
            "addScriptTag",
            "addStyleTag",
            "exposeBinding",
            "frame",
            "frames",
            "getByRef",
            "mainFrame",
            "opener",
            "pickLocator",
            "waitForSelector",
        ],
        Untracked,
    ),
    (Page, LISTENERS, Untracked),
    (Context, &["newPage"], Tracked),
    (
        Context,
        &[
            "backgroundPages",
            "browser",
            "exposeBinding",
            "pages",
            "waitForEvent",
        ],
        Untracked,
    ),
    (Context, LISTENERS, Untracked),
    (Locator, GETTERS, Tracked),
    (
        Locator,
        &[
            "and",
            "contentFrame",
            "describe",
            "filter",
            "first",
            "last",
            "nth",
            "or",
            "page",
        ],
        Tracked,
    ),
    (
        Locator,
        &[
            "all",
            "elementHandle",
            "elementHandles",
            "normalize",
            "visible",
            "within",
        ],
        Untracked,
    ),
    (FrameLocator, GETTERS, Tracked),
    (FrameLocator, &["first", "last", "nth", "owner"], Tracked),
    (
        Unknown,
        &[
            "childFrames",
            "contentFrame",
            "contexts",
            "element",
            "frame",
            "frames",
            "newContext",
            "newPage",
            "opener",
            "ownerFrame",
            "page",
            "pages",
            "parentFrame",
        ],
        Untracked,
    ),
];

pub(super) const UNTRACKED: &str =
    "the helper takes a page, frame, or locator the check does not track";

pub(super) fn untracked(handle: Option<Handle>, method: &str) -> bool {
    ROUTES.iter().any(|(receiver, methods, route)| {
        Some(*receiver) == handle && *route == Route::Untracked && methods.contains(&method)
    })
}

/// What `page.waitForEvent` resolves to, other than a popup.
pub(super) enum PageEvent {
    SamePage,
    Frame,
    Other,
}

pub(super) fn page_event(event: &str) -> PageEvent {
    match event {
        "close" | "crash" | "domcontentloaded" | "load" => PageEvent::SamePage,
        "frameattached" | "framedetached" | "framenavigated" => PageEvent::Frame,
        _ => PageEvent::Other,
    }
}
