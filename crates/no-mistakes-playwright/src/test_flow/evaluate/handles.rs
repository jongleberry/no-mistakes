//! The ways Playwright's types hand out a page, frame, context, browser,
//! element handle, or locator that the check does not track.
//! Both evaluators read this table. An untracked route leaves a followed helper
//! `incomplete`; test bodies treat its result as unknown, except `mainFrame`
//! and `popup`/`page` listeners with a callback, which they refuse.

/// What a method is called on.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Handle {
    Page,
    Context,
    Locator,
    /// Anything the check does not track: a frame, element handle, browser,
    /// dialog, response, and so on.
    Unknown,
}

use Handle::{Context, Locator, Page, Unknown};

/// Listeners receive pages and frames in code the check does not follow.
const LISTENERS: &[&str] = &["on", "once", "addListener", "prependListener"];

const UNTRACKED_ROUTES: &[(Handle, &[&str])] = &[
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
    ),
    (Page, LISTENERS),
    (
        Context,
        &[
            "backgroundPages",
            "browser",
            "exposeBinding",
            "pages",
            "waitForEvent",
        ],
    ),
    (Context, LISTENERS),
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
    ),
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
    ),
];

const TRACKED_HANDLE_PRODUCERS: &[&str] = &["context"];

/// Whether `method` is a Node/Playwright event listener registration method.
pub(in crate::test_flow) fn is_listener(method: &str) -> bool {
    LISTENERS.contains(&method)
}

/// Whether `method` is treated as handing out a Playwright handle. The table it
/// reads also holds methods that return none, such as `exposeBinding`.
pub(in crate::test_flow) fn is_handle_producer(method: &str) -> bool {
    !LISTENERS.contains(&method)
        && (TRACKED_HANDLE_PRODUCERS.contains(&method)
            || UNTRACKED_ROUTES
                .iter()
                .any(|(_, methods)| methods.contains(&method)))
}

pub(super) const UNTRACKED: &str =
    "the helper takes a page, frame, or locator the check does not track";
pub(super) const INLINE_CALLBACK: &str =
    "could not analyze Playwright operations inside an inline callback";

pub(super) fn is_page_listener(handle: Option<Handle>, method: &str, event: Option<&str>) -> bool {
    LISTENERS.contains(&method)
        && matches!(
            (handle, event),
            (Some(Page), Some("popup")) | (Some(Context), Some("page"))
        )
}

pub(super) fn untracked(handle: Option<Handle>, method: &str) -> bool {
    UNTRACKED_ROUTES
        .iter()
        .any(|(receiver, methods)| Some(*receiver) == handle && methods.contains(&method))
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
