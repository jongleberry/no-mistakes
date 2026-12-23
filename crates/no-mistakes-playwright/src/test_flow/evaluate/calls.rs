mod values;
use super::handles::{page_event, untracked, Handle, PageEvent, UNTRACKED};
use super::trial::trial_action;
use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::Value;
use values::{assertion_subject, user_action, web_first};
pub(super) use values::{carries_fixture, container_fixture, unknown};
pub(super) use values::{is_keyboard_action, is_mouse_action};

impl<'a> Frame<'a> {
    pub(super) fn call(
        &self,
        callee: &Value,
        args: &[Value],
        awaited: bool,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let Value::Member(owner, method) = callee else {
            let target = self.value(callee, line, modules, effects)?;
            let evaluated = self.arguments(args, line, modules, effects)?;
            return match target {
                Runtime::Expect => Ok(Runtime::Assertion(
                    evaluated.first().and_then(assertion_subject),
                )),
                _ if evaluated.iter().any(carries_fixture) => {
                    let args = super::helpers::Arguments {
                        values: args,
                        evaluated,
                        awaited,
                    };
                    self.call_function(callee, args, line, modules, effects)
                }
                _ => unknown(&evaluated),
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
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let (args, awaited) = invocation;
        let handle = match &receiver {
            Runtime::Page(_) => Some(Handle::Page),
            Runtime::Context => Some(Handle::Context),
            Runtime::Locator(_) => Some(Handle::Locator),
            Runtime::FrameLocator(_) => Some(Handle::FrameLocator),
            Runtime::Other => Some(Handle::Unknown),
            _ => None,
        };
        if self.helper.is_some() && handle.is_some_and(|handle| untracked(handle, method)) {
            return Err(UNTRACKED);
        }
        if awaited && user_action(&receiver, method) {
            match trial_action(&receiver, method, args) {
                Some(false) => effects.acts = true,
                Some(true) => {}
                None => {
                    let uncertain = line.map(|line| {
                        let reason = "could not resolve the Playwright trial option";
                        (line, reason, self.helper.clone())
                    });
                    effects.uncertain_action = effects.uncertain_action.take().or(uncertain);
                }
            }
            return Ok(Runtime::Other);
        }
        if let Some(locator) = super::locator::chain(&receiver, method, args) {
            return Ok(locator);
        }
        match receiver {
            Runtime::Locator(location) if matches!(method, "and" | "or") => {
                return if matches!(args, [Runtime::Locator(other)] if location.same_frame(other)) {
                    Ok(Runtime::Locator(location.select("composition", args)))
                } else {
                    Err("could not establish a shared page and frame for composed locators")
                };
            }
            Runtime::Locator(location) if method == "page" => {
                return Ok(Runtime::Page(location.page));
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
                effects.navigations += 1;
                let navigation = (line, self.helper.clone());
                if let Some(previous) = effects.pending.insert(page, navigation) {
                    effects.unchecked.push(previous);
                }
            }
            Runtime::Page(page) if method == "waitForURL" && awaited => {
                effects.pending.remove(&page);
            }
            Runtime::Page(page) if method == "waitForEvent" => {
                let Some(Runtime::Text(event)) = args.first() else {
                    return Ok(Runtime::UnknownEvent);
                };
                if event.as_ref() != "popup" {
                    return match page_event(event) {
                        PageEvent::SamePage if self.helper.is_some() => Ok(Runtime::Page(page)),
                        PageEvent::Frame if self.helper.is_some() => Err(UNTRACKED),
                        _ => Ok(Runtime::Other),
                    };
                }
                if !awaited {
                    return Err("could not establish when the popup promise completes");
                }
                return Ok(effects.new_page());
            }
            Runtime::UnknownEvent => return Err("could not resolve the Playwright event name"),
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
                    .filter(|body| !super::policy::contains_control_flow(body))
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
            Runtime::Record(record) if record.any(carries_fixture) => {
                return Err("could not resolve a call on a container holding a Playwright fixture");
            }
            receiver => {
                if let Runtime::Record(record) = receiver {
                    record.escape();
                }
                return unknown(args).inspect_err(|_| effects.note_call(Some(&method.into())));
            }
        }
        Ok(Runtime::Other)
    }
}
