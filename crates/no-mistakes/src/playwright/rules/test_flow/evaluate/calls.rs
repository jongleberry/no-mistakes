use super::trial::trial_action;
use super::{Effects, Frame, Modules, Runtime};
use crate::playwright::test_flow::{Value, ACTIONS, LOCATORS, MATCHERS};

impl<'a> Frame<'a> {
    pub(super) fn call(
        &self,
        callee: &Value,
        args: &[Value],
        awaited: bool,
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let Value::Member(owner, method) = callee else {
            let callee = self.value(callee, line, modules, effects)?;
            let args = self.arguments(args, line, modules, effects)?;
            return match callee {
                Runtime::Expect => Ok(Runtime::Assertion(args.first().and_then(assertion_subject))),
                _ => unknown(&args),
            };
        };
        let receiver = self.value(owner, line, modules, effects)?;
        let args = self.arguments(args, line, modules, effects)?;
        self.call_member(receiver, method, (&args, awaited), line, modules, effects)
    }

    fn call_member(
        &self,
        receiver: Runtime<'a>,
        method: &str,
        invocation: (&[Runtime<'a>], bool),
        line: Option<u32>,
        modules: &Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let (args, awaited) = invocation;
        if awaited && user_action(&receiver, method) {
            match trial_action(&receiver, method, args) {
                Some(false) => effects.acts = true,
                Some(true) => {}
                None => effects.uncertain_action = effects.uncertain_action.or(line),
            }
            return Ok(Runtime::Other);
        }
        if let Some(locator) = locator_chain(&receiver, method) {
            return Ok(locator);
        }
        match receiver {
            Runtime::Locator(page) if matches!(method, "and" | "or") => {
                return if matches!(args, [Runtime::Locator(other)] if *other == page) {
                    Ok(Runtime::Locator(page))
                } else {
                    Err("could not establish a shared page for composed locators")
                };
            }
            Runtime::Page(_) if method == "context" => return Ok(Runtime::Context),
            Runtime::Page(_) if method == "mainFrame" => {
                return Err("could not analyze navigation or actions through a main frame");
            }
            Runtime::Expect if method == "soft" => {
                return Ok(Runtime::Assertion(args.first().and_then(assertion_subject)));
            }
            Runtime::Page(page) if matches!(method, "goto" | "reload") => {
                if !awaited {
                    return Err("could not establish when the navigation promise completes");
                }
                let line = line.ok_or("the navigation location is unavailable")?;
                effects.navigates = true;
                if let Some(previous) = effects.pending.insert(page, line) {
                    effects.unchecked.push(previous);
                }
            }
            Runtime::Page(page) if method == "waitForURL" && awaited => {
                effects.pending.remove(&page);
            }
            Runtime::Page(_)
                if method == "waitForEvent"
                    && matches!(args.first(), Some(Runtime::PopupEvent)) =>
            {
                if !awaited {
                    return Err("could not establish when the popup promise completes");
                }
                return Ok(effects.new_page());
            }
            Runtime::Context if method == "newPage" => {
                if !awaited {
                    return Err("could not establish when the new page promise completes");
                }
                return Ok(effects.new_page());
            }
            Runtime::Assertion(Some((page, locator))) if awaited && web_first(method, locator) => {
                effects.pending.remove(&page);
            }
            Runtime::Object(object) => {
                let body = object
                    .class
                    .methods
                    .get(method)
                    .and_then(Option::as_ref)
                    .ok_or("could not resolve a supported page-object method")?;
                if !awaited || !args.is_empty() {
                    return Err(
                        "the page-object method must be awaited and called without arguments",
                    );
                }
                return self
                    .in_object(object, line, effects)?
                    .run(body, modules, effects)
                    .map_err(|(_, reason)| reason);
            }
            Runtime::ContainerWithFixture { .. } => {
                return Err("could not resolve a call on a container holding a Playwright fixture");
            }
            _ => return unknown(args),
        }
        Ok(Runtime::Other)
    }
}

fn locator_chain<'a>(receiver: &Runtime<'a>, method: &str) -> Option<Runtime<'a>> {
    let page = match receiver {
        Runtime::Page(page) | Runtime::Locator(page) | Runtime::FrameLocator(page) => *page,
        _ => return None,
    };
    match method {
        "frameLocator" => Some(Runtime::FrameLocator(page)),
        "contentFrame" if matches!(receiver, Runtime::Locator(_)) => {
            Some(Runtime::FrameLocator(page))
        }
        "first" | "last" | "nth" if matches!(receiver, Runtime::FrameLocator(_)) => {
            Some(Runtime::FrameLocator(page))
        }
        "owner" if matches!(receiver, Runtime::FrameLocator(_)) => Some(Runtime::Locator(page)),
        "describe" if matches!(receiver, Runtime::Locator(_)) => Some(Runtime::Locator(page)),
        _ if LOCATORS.contains(&method) => Some(Runtime::Locator(page)),
        _ => None,
    }
}

fn user_action(receiver: &Runtime<'_>, method: &str) -> bool {
    match receiver {
        Runtime::Page(_) | Runtime::Locator(_) => ACTIONS.contains(&method),
        Runtime::Keyboard(_) => matches!(method, "down" | "up" | "press" | "type" | "insertText"),
        Runtime::Mouse(_) => matches!(method, "down" | "up" | "click" | "dblclick" | "wheel"),
        _ => false,
    }
}

fn page(value: &Runtime<'_>) -> Option<u32> {
    match value {
        Runtime::Page(page)
        | Runtime::Locator(page)
        | Runtime::FrameLocator(page)
        | Runtime::Keyboard(page)
        | Runtime::Mouse(page) => Some(*page),
        _ => None,
    }
}

pub(super) fn carries_fixture(value: &Runtime<'_>) -> bool {
    page(value).is_some()
        || matches!(
            value,
            Runtime::Context | Runtime::Object(_) | Runtime::ContainerWithFixture { .. }
        )
}

pub(super) fn container_fixture(binding: &Runtime<'_>) -> bool {
    carries_fixture(binding) || matches!(binding, Runtime::Assertion(Some(_)))
}

fn unknown<'a>(args: &[Runtime<'a>]) -> Result<Runtime<'a>, &'static str> {
    args.iter()
        .all(|arg| !carries_fixture(arg))
        .then_some(Runtime::Other)
        .ok_or("a Playwright fixture, locator, or page object was passed to an unrecognized call")
}

fn assertion_subject(value: &Runtime<'_>) -> Option<(u32, bool)> {
    match value {
        Runtime::Page(page) => Some((*page, false)),
        Runtime::Locator(page) => Some((*page, true)),
        _ => None,
    }
}

fn web_first(method: &str, locator: bool) -> bool {
    matches!(method, "toHaveScreenshot" | "toMatchAriaSnapshot")
        || if locator {
            MATCHERS.contains(&method)
        } else {
            matches!(method, "toHaveURL" | "toHaveTitle")
        }
}
