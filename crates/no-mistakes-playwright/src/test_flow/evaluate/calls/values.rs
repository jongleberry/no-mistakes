use crate::test_flow::evaluate::Runtime;
use crate::test_flow::{ACTIONS, MATCHERS};

pub(in crate::test_flow::evaluate) fn is_keyboard_action(method: &str) -> bool {
    matches!(method, "down" | "up" | "press" | "type" | "insertText")
}

pub(in crate::test_flow::evaluate) fn is_mouse_action(method: &str) -> bool {
    matches!(method, "down" | "up" | "click" | "dblclick" | "wheel")
}

/// Calls whose result is a page or frame the check does not track.
pub(in crate::test_flow::evaluate) fn untracked_page(context: bool, method: &str) -> bool {
    if context {
        matches!(method, "pages" | "waitForEvent")
    } else {
        matches!(method, "opener" | "frame" | "frames")
    }
}

pub(in crate::test_flow::evaluate) const UNTRACKED_PAGE: &str =
    "the helper takes a page or frame the check does not track";

pub(in crate::test_flow::evaluate) fn user_action(receiver: &Runtime<'_>, method: &str) -> bool {
    match receiver {
        Runtime::Page(_) | Runtime::Locator(_) => ACTIONS.contains(&method),
        Runtime::Keyboard(_) => is_keyboard_action(method),
        Runtime::Mouse(_) => is_mouse_action(method),
        _ => false,
    }
}

fn page(value: &Runtime<'_>) -> Option<u32> {
    match value {
        Runtime::Page(page) | Runtime::Keyboard(page) | Runtime::Mouse(page) => Some(*page),
        Runtime::Locator(location) | Runtime::FrameLocator(location) => Some(location.page),
        _ => None,
    }
}

pub(in crate::test_flow::evaluate) fn carries_fixture(value: &Runtime<'_>) -> bool {
    page(value).is_some()
        || matches!(value, Runtime::Record(record) if record.any(carries_fixture))
        || matches!(
            value,
            Runtime::Context | Runtime::Object(_) | Runtime::ContainerWithFixture { .. }
        )
}

pub(in crate::test_flow::evaluate) fn container_fixture(binding: &Runtime<'_>) -> bool {
    carries_fixture(binding) || matches!(binding, Runtime::Assertion(Some(_)))
}

pub(in crate::test_flow::evaluate) fn unknown<'a>(
    args: &[Runtime<'a>],
) -> Result<Runtime<'a>, &'static str> {
    for arg in args {
        if let Runtime::Record(record) = arg {
            record.escape();
        }
    }
    if args.iter().any(|arg| matches!(arg, Runtime::UnknownEvent)) {
        return Err("could not resolve the Playwright event name");
    }
    args.iter()
        .all(|arg| !carries_fixture(arg))
        .then_some(Runtime::Other)
        .ok_or("a Playwright fixture, locator, or page object was passed to an unrecognized call")
}

pub(in crate::test_flow::evaluate) fn assertion_subject(
    value: &Runtime<'_>,
) -> Option<(u32, bool)> {
    match value {
        Runtime::Page(page) => Some((*page, false)),
        Runtime::Locator(location) => Some((location.page, true)),
        _ => None,
    }
}

pub(in crate::test_flow::evaluate) fn web_first(method: &str, locator: bool) -> bool {
    matches!(method, "toHaveScreenshot" | "toMatchAriaSnapshot")
        || if locator {
            MATCHERS.contains(&method)
        } else {
            matches!(method, "toHaveURL" | "toHaveTitle")
        }
}
