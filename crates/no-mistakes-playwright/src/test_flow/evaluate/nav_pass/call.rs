use super::{
    expr::{carries_fixture, check_unknown_args, nav_locator_chain, nav_user_action},
    BlockOutcome, NavCount, NavFrame, NavObject, NavPass, NavValue, ReturnValue,
};
use crate::test_flow::evaluate::handles::{page_event, untracked, Handle, PageEvent, UNTRACKED};
use crate::test_flow::Value;
use std::rc::Rc;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_call(
        &mut self,
        frame: &NavFrame<'a>,
        callee: &Value,
        values: &[Value],
        awaited: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let Value::Member(owner, method) = callee else {
            let (callee_val, c_nav) = self.eval_value(frame, callee, line)?;
            let (args, a_nav) = self.eval_args(frame, values, line)?;
            if matches!(callee_val, NavValue::Expect) {
                return Ok((NavValue::Assertion, c_nav.add(a_nav)));
            }
            let (result, call_nav) = if args.iter().any(carries_fixture) {
                let args = crate::test_flow::evaluate::helpers::Arguments {
                    values,
                    evaluated: args,
                    awaited,
                };
                self.call_function(frame, callee, args, line)?
            } else {
                check_unknown_args(&args)?;
                (NavValue::Other, NavCount::Exact(0))
            };
            return Ok((result, c_nav.add(a_nav).add(call_nav)));
        };
        let (receiver, r_nav) = self.eval_value(frame, owner, line)?;
        let (args, a_nav) = self.eval_args(frame, values, line)?;
        let (result, call_nav) =
            self.dispatch_member_call(frame, receiver, method, &args, awaited, line)?;
        Ok((result, r_nav.add(a_nav).add(call_nav)))
    }

    fn dispatch_member_call(
        &mut self,
        frame: &NavFrame<'a>,
        receiver: NavValue<'a>,
        method: &str,
        args: &[NavValue<'a>],
        awaited: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let handle = match &receiver {
            NavValue::Page(_) => Some(Handle::Page),
            NavValue::Context => Some(Handle::Context),
            NavValue::Locator(_) => Some(Handle::Locator),
            NavValue::FrameLocator(_) => Some(Handle::FrameLocator),
            NavValue::Other => Some(Handle::Unknown),
            _ => None,
        };
        if frame.helper.is_some() && handle.is_some_and(|handle| untracked(handle, method)) {
            return Err(UNTRACKED);
        }
        if awaited && nav_user_action(&receiver, method) {
            return Ok((NavValue::Other, NavCount::Exact(0)));
        }
        if let Some(locator) = nav_locator_chain(&receiver, method, args) {
            return Ok((locator, NavCount::Exact(0)));
        }
        match receiver {
            NavValue::Locator(location) if method == "page" => {
                Ok((NavValue::Page(location.page), NavCount::Exact(0)))
            }
            NavValue::Locator(location) if matches!(method, "and" | "or") => {
                if matches!(args, [NavValue::Locator(other)] if location.same_frame(other)) {
                    Ok((
                        NavValue::Locator(location.select_arg(
                            "composition",
                            args.is_empty(),
                            None,
                        )),
                        NavCount::Exact(0),
                    ))
                } else {
                    Err("could not establish a shared page and frame for composed locators")
                }
            }
            NavValue::Page(page) => self.eval_page_call(frame, (page, method), args, awaited, line),
            NavValue::Expect if matches!(method, "soft" | "poll") => {
                Ok((NavValue::Assertion, NavCount::Exact(0)))
            }
            NavValue::Assertion => {
                if args.iter().any(|arg| matches!(arg, NavValue::UnknownEvent)) {
                    return Err("could not resolve the Playwright event name");
                }
                Ok((NavValue::Other, NavCount::Exact(0)))
            }
            NavValue::UnknownEvent => Err("could not resolve the Playwright event name"),
            NavValue::Context if method == "newPage" => {
                if !awaited {
                    return Err("could not establish when the new page promise completes");
                }
                Ok((self.new_page(), NavCount::Exact(0)))
            }
            NavValue::Object(object) => {
                self.eval_object_call(frame, object, method, args, awaited, line)
            }
            NavValue::ContainerWithFixture => {
                Err("could not resolve a call on a container holding a Playwright fixture")
            }
            NavValue::Record(record) if record.any(carries_fixture) => {
                Err("could not resolve a call on a container holding a Playwright fixture")
            }
            receiver => {
                if let NavValue::Record(record) = receiver {
                    record.escape();
                }
                check_unknown_args(args).inspect_err(|_| self.note_call(Some(&method.into())))?;
                Ok((NavValue::Other, NavCount::Exact(0)))
            }
        }
    }

    fn eval_page_call(
        &mut self,
        frame: &NavFrame<'a>,
        (page, method): (u32, &str),
        args: &[NavValue<'a>],
        awaited: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        match method {
            "goto" | "reload" => {
                if !awaited {
                    return Err("could not establish when the navigation promise completes");
                }
                if method == "goto" && !self.policy.disallowed_navigation_targets.is_empty() {
                    self.check_goto_target(args.first(), line, frame.helper.as_ref());
                }
                Ok((NavValue::Other, NavCount::Exact(1)))
            }
            "context" => Ok((NavValue::Context, NavCount::Exact(0))),
            "mainFrame" => Err("could not analyze navigation or actions through a main frame"),
            "waitForURL" if awaited => Ok((NavValue::Other, NavCount::Exact(0))),
            "waitForEvent" => match args.first() {
                Some(NavValue::Text(ev)) if ev.as_ref() == "popup" => {
                    if !awaited {
                        return Err("could not establish when the popup promise completes");
                    }
                    Ok((self.new_page(), NavCount::Exact(0)))
                }
                Some(NavValue::Text(event)) => {
                    let value = match page_event(event) {
                        PageEvent::SamePage if frame.helper.is_some() => NavValue::Page(page),
                        PageEvent::Frame if frame.helper.is_some() => return Err(UNTRACKED),
                        _ => NavValue::Other,
                    };
                    Ok((value, NavCount::Exact(0)))
                }
                _ => Ok((NavValue::UnknownEvent, NavCount::Exact(0))),
            },
            _ => {
                check_unknown_args(args).inspect_err(|_| self.note_call(Some(&method.into())))?;
                Ok((NavValue::Other, NavCount::Exact(0)))
            }
        }
    }

    fn eval_object_call(
        &mut self,
        frame: &NavFrame<'a>,
        object: Rc<NavObject<'a>>,
        method: &str,
        args: &[NavValue<'a>],
        awaited: bool,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let body = object
            .class
            .methods
            .get(method)
            .and_then(Option::as_ref)
            .ok_or("could not resolve a supported page-object method")?;
        if !awaited || !args.is_empty() {
            return Err("the page-object method must be awaited and called without arguments");
        }
        let mut child = self.in_object(frame, object, line)?;
        let outcome = self.run_block(&mut child, body).map_err(|(_, r)| r)?;
        let returned = returned_value(&outcome).map_err(|_| {
            "could not resolve a consistent return value from the page-object method"
        })?;
        Ok((returned, outcome.counts.max_any()))
    }
}

/// What a call of this body evaluates to. When its paths disagree, the error says
/// whether any of their values matters to the check.
pub(super) fn returned_value<'a>(outcome: &BlockOutcome<'a>) -> Result<NavValue<'a>, bool> {
    let returned = outcome.returned_value.clone();
    let effective = if outcome.counts.continuing.is_some() {
        returned.join(ReturnValue::Value(NavValue::Other))
    } else {
        returned
    };
    match effective {
        ReturnValue::Value(value) => Ok(value),
        ReturnValue::None => Ok(NavValue::Other),
        ReturnValue::Ambiguous(matters) => Err(matters),
    }
}
