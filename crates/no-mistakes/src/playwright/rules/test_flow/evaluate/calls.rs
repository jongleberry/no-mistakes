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
        let args = self.arguments(args, line, modules, effects)?;
        let Value::Member(owner, method) = callee else {
            return match self.value(callee, line, modules, effects)? {
                Runtime::Expect => {
                    Some(Runtime::Assertion(args.first().and_then(assertion_subject)))
                }
                _ => unknown(&args),
            };
        };
        let receiver = self.value(owner, line, modules, effects)?;
        let method = method.as_str();
        match receiver {
            Runtime::Expect if method == "soft" => {
                return Some(Runtime::Assertion(args.first().and_then(assertion_subject)));
            }
            Runtime::Keyboard(_)
                if awaited && matches!(method, "down" | "up" | "press" | "type" | "insertText") =>
            {
                effects.acts = true;
            }
            Runtime::Mouse(_)
                if awaited && matches!(method, "down" | "up" | "click" | "dblclick" | "wheel") =>
            {
                effects.acts = true;
            }
            Runtime::Page(page) if method == "goto" && awaited => {
                effects.navigates = true;
                if let Some(previous) = effects.pending.insert(page, line?) {
                    effects.unchecked.push(previous);
                }
            }
            Runtime::Page(page) | Runtime::Locator(page) if LOCATORS.contains(&method) => {
                return Some(Runtime::Locator(page));
            }
            Runtime::Page(_) | Runtime::Locator(_) if ACTIONS.contains(&method) && awaited => {
                effects.acts |= !args.iter().any(|arg| matches!(arg, Runtime::Trial));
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
                return self.in_object(object, line)?.run(body, modules, effects);
            }
            _ => return unknown(&args),
        }
        Some(Runtime::Other)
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
