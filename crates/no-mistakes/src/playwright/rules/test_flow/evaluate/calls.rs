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
    ) -> Option<Runtime<'a>> {
        let Value::Member(owner, method) = callee else {
            let callee = self.value(callee, line, modules, effects)?;
            let args = self.arguments(args, line, modules, effects)?;
            return match callee {
                Runtime::Expect => {
                    Some(Runtime::Assertion(args.first().and_then(assertion_subject)))
                }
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
    ) -> Option<Runtime<'a>> {
        let (args, awaited) = invocation;
        if awaited && user_action(&receiver, method) {
            effects.acts |= !trial_action(&receiver, args);
            return Some(Runtime::Other);
        }
        match receiver {
            Runtime::Expect if method == "soft" => {
                return Some(Runtime::Assertion(args.first().and_then(assertion_subject)));
            }
            Runtime::Page(page) if method == "goto" && awaited => {
                effects.navigates = true;
                if let Some(previous) = effects.pending.insert(page, line?) {
                    effects.unchecked.push(previous);
                }
            }
            Runtime::Page(page) if method == "waitForURL" && awaited => {
                effects.pending.remove(&page);
            }
            Runtime::Page(page) | Runtime::Locator(page) if LOCATORS.contains(&method) => {
                return Some(Runtime::Locator(page));
            }
            Runtime::Context if method == "newPage" && awaited => {
                let id = effects.next_page;
                effects.next_page += 1;
                return Some(Runtime::Page(id));
            }
            Runtime::Assertion(Some((page, locator))) if awaited && web_first(method, locator) => {
                effects.pending.remove(&page);
            }
            Runtime::Object(object) => {
                let body = object.class.methods.get(method)?.as_ref()?;
                if !awaited || !args.is_empty() {
                    return None;
                }
                return self
                    .in_object(object, line, effects)?
                    .run(body, modules, effects);
            }
            _ => return unknown(args),
        }
        Some(Runtime::Other)
    }
}

fn trial_action(receiver: &Runtime<'_>, args: &[Runtime<'_>]) -> bool {
    matches!(receiver, Runtime::Page(_) | Runtime::Locator(_))
        && args.iter().any(|arg| matches!(arg, Runtime::Trial))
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
        | Runtime::Keyboard(page)
        | Runtime::Mouse(page) => Some(*page),
        _ => None,
    }
}

fn unknown<'a>(args: &[Runtime<'a>]) -> Option<Runtime<'a>> {
    args.iter()
        .all(|arg| page(arg).is_none() && !matches!(arg, Runtime::Object(_)))
        .then_some(Runtime::Other)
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
