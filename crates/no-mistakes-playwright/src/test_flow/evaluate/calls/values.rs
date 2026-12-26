use crate::test_flow::evaluate::Runtime;
use crate::test_flow::{ACTIONS, MATCHERS};

pub(in crate::test_flow::evaluate) fn is_keyboard_action(method: &str) -> bool {
    matches!(method, "down" | "up" | "press" | "type" | "insertText")
}

pub(in crate::test_flow::evaluate) fn is_mouse_action(method: &str) -> bool {
    matches!(method, "down" | "up" | "click" | "dblclick" | "wheel")
}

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
        || matches!(value, Runtime::Sequence(items) if items.iter().any(carries_fixture))
        || matches!(
            value,
            Runtime::Context | Runtime::Object(_) | Runtime::ContainerWithFixture { .. }
        )
}

pub(in crate::test_flow::evaluate) fn tracked_container_fixture(binding: &Runtime<'_>) -> bool {
    carries_fixture(binding) || matches!(binding, Runtime::Assertion(Some(_)))
}

pub(in crate::test_flow::evaluate) fn is_opaque(binding: &Runtime<'_>) -> bool {
    matches!(binding, Runtime::OpaqueFixture | Runtime::OpaqueAssertion)
}

pub(super) fn expect_value<'a>(arg: Option<&Runtime<'a>>) -> Runtime<'a> {
    if matches!(arg, Some(Runtime::OpaqueFixture)) {
        Runtime::OpaqueAssertion
    } else if arg.is_some_and(is_pending_or_awaited_callback) {
        Runtime::PendingAssertion
    } else {
        Runtime::Assertion(arg.and_then(assertion_subject))
    }
}

pub(super) fn any_opaque(args: &[Runtime<'_>]) -> bool {
    args.iter().any(has_opaque)
}

pub(in crate::test_flow::evaluate) fn check_thrown(
    value: &Runtime<'_>,
) -> Result<(), &'static str> {
    if carries_fixture(value) || has_opaque(value) || matches!(value, Runtime::UnknownEvent) {
        Err("could not follow a thrown Playwright fixture")
    } else {
        Ok(())
    }
}

pub(in crate::test_flow::evaluate) fn has_opaque(value: &Runtime<'_>) -> bool {
    match value {
        Runtime::OpaqueFixture => true,
        Runtime::Sequence(items) => items.iter().any(has_opaque),
        Runtime::Record(record) => record.any(has_opaque),
        _ => false,
    }
}

pub(super) fn record_user_action(
    effects: &mut crate::test_flow::evaluate::Effects,
    receiver: &Runtime<'_>,
    method: &str,
    args: &[Runtime<'_>],
    line: Option<u32>,
    helper: &Option<std::sync::Arc<str>>,
) {
    match crate::test_flow::evaluate::trial::trial_action(receiver, method, args) {
        Some(false) => effects.acts = true,
        Some(true) => {}
        None => {
            let reason = "could not resolve the Playwright trial option";
            let uncertain = line.map(|line| (line, reason, helper.clone()));
            effects.uncertain_action = effects.uncertain_action.take().or(uncertain);
        }
    }
}

pub(in crate::test_flow::evaluate) fn has_awaited_callback(value: &Runtime<'_>) -> bool {
    match value {
        Runtime::Callback(true)
        | Runtime::Options {
            awaited_callback: true,
            ..
        } => true,
        Runtime::Sequence(items) => items.iter().any(has_awaited_callback),
        Runtime::Record(record) => record.any(has_awaited_callback),
        _ => false,
    }
}

pub(in crate::test_flow::evaluate) fn is_pending_or_awaited_callback(value: &Runtime<'_>) -> bool {
    match value {
        Runtime::PendingCallback => true,
        Runtime::Sequence(items) => items.iter().any(is_pending_or_awaited_callback),
        Runtime::Record(record) => record.any(is_pending_or_awaited_callback),
        _ => has_awaited_callback(value),
    }
}

pub(in crate::test_flow::evaluate) fn is_pending_call(
    target: &Runtime<'_>,
    args: &[Runtime<'_>],
) -> bool {
    is_pending_or_awaited_callback(target) || args.iter().any(is_pending_or_awaited_callback)
}

pub(super) fn is_fixture_container(value: &Runtime<'_>) -> bool {
    matches!(value, Runtime::ContainerWithFixture { .. })
        || matches!(value, Runtime::Sequence(items) if items.iter().any(carries_fixture))
        || matches!(value, Runtime::Record(record) if record.any(carries_fixture))
}

pub(super) fn is_tracked(value: &Runtime<'_>) -> bool {
    !matches!(
        value,
        Runtime::Other
            | Runtime::Options { .. }
            | Runtime::Text(_)
            | Runtime::Number(_)
            | Runtime::Boolean(_)
            | Runtime::Absent
            | Runtime::Registrar
            | Runtime::Callback(_)
            | Runtime::PendingCallback
            | Runtime::OpaqueFixture
    )
}

pub(super) fn page_listener_callback(
    receiver: &Runtime<'_>,
    method: &str,
    args: &[Runtime<'_>],
) -> bool {
    use crate::test_flow::evaluate::handles::is_page_listener;
    use crate::test_flow::evaluate::helpers::HelperValue;
    let event = match args.first() {
        Some(Runtime::Text(text)) => Some(text.as_ref()),
        _ => None,
    };
    matches!(args.get(1), Some(Runtime::Callback(_)))
        && is_page_listener(receiver.handle(), method, event)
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
