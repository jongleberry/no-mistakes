use super::{
    args::is_tracked,
    expr::{
        bind_callback_kind, carries_fixture, check_unknown_args, expect_value,
        has_awaited_callback, is_awaited_callback_call, is_fixture_container, is_pending_call,
        is_pending_or_awaited_callback, nav_locator_chain, nav_user_action, page_listener_callback,
        pending_call_result,
    },
    NavCount, NavFrame, NavPass, NavValue,
};
use crate::test_flow::evaluate::handles::{
    page_event, untracked, PageEvent, INLINE_CALLBACK, UNTRACKED,
};
use crate::test_flow::evaluate::helpers::{HelperValue, OPAQUE_SPREAD};
use crate::test_flow::Value;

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
            let (expanded, a_nav) = self.expand_args(frame, values, awaited, line)?;
            let (result, call_nav) = match callee_val {
                NavValue::Expect => {
                    if expanded.opaque_spread {
                        return Err(OPAQUE_SPREAD);
                    }
                    (
                        expect_value(expanded.evaluated.first(), false),
                        NavCount::Exact(0),
                    )
                }
                NavValue::OpaqueFixture => {
                    check_unknown_args(&expanded.evaluated)?;
                    (NavValue::OpaqueFixture, NavCount::Exact(0))
                }
                _ if expanded.evaluated.iter().any(carries_fixture) => {
                    self.call_function(frame, callee, expanded, line)?
                }
                _ if awaited && is_awaited_callback_call(&callee_val, &expanded.evaluated) => {
                    return Err(INLINE_CALLBACK)
                }
                _ => {
                    check_unknown_args(&expanded.evaluated)?;
                    let val = pending_call_result(&callee_val, &expanded.evaluated, false)?;
                    (val, NavCount::Exact(0))
                }
            };
            return Ok((result, c_nav.add(a_nav).add(call_nav)));
        };
        let (receiver, r_nav) = self.eval_value(frame, owner, line)?;
        let (mut expanded, a_nav) = self.expand_args(frame, values, false, line)?;
        expanded.member(&receiver, method, awaited, has_awaited_callback)?;
        if expanded.opaque_spread && is_tracked(&receiver) {
            return Err(OPAQUE_SPREAD);
        }
        let (result, call_nav) =
            self.dispatch_member_call(frame, receiver, method, &expanded.evaluated, awaited, line)?;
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
        if frame.helper.is_some() && untracked(receiver.handle(), method) {
            return Err(UNTRACKED);
        }
        if page_listener_callback(&receiver, method, args)
            || (method == "forEach" && is_pending_call(&receiver, args))
            || (awaited
                && !matches!(receiver, NavValue::PendingAssertion)
                && is_pending_or_awaited_callback(&receiver))
        {
            return Err(INLINE_CALLBACK);
        }
        if awaited && nav_user_action(&receiver, method) {
            return Ok((NavValue::Other, NavCount::Exact(0)));
        }
        if let Some(locator) = nav_locator_chain(&receiver, method, args) {
            return Ok((locator, NavCount::Exact(0)));
        }
        match receiver {
            NavValue::Locator(loc) if method == "page" => {
                Ok((NavValue::Page(loc.page), NavCount::Exact(0)))
            }
            NavValue::Locator(loc) if matches!(method, "and" | "or") => {
                if !matches!(args, [NavValue::Locator(o)] if loc.same_frame(o)) {
                    return Err(
                        "could not establish a shared page and frame for composed locators",
                    );
                }
                let next = loc.select_arg("composition", args.is_empty(), None);
                Ok((NavValue::Locator(next), NavCount::Exact(0)))
            }
            NavValue::Page(page) => self.eval_page_call(frame, (page, method), args, awaited, line),
            NavValue::Expect if matches!(method, "soft" | "poll") => Ok((
                expect_value(args.first(), method == "poll"),
                NavCount::Exact(0),
            )),
            NavValue::Registrar if method == "step" => {
                Err("could not analyze Playwright operations inside test.step")
            }
            NavValue::OpaqueFixture => {
                check_unknown_args(args)?;
                Ok((NavValue::OpaqueFixture, NavCount::Exact(0)))
            }
            NavValue::Assertion if args.iter().any(|a| matches!(a, NavValue::UnknownEvent)) => {
                Err("could not resolve the Playwright event name")
            }
            NavValue::Assertion => Ok((NavValue::Other, NavCount::Exact(0))),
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
            NavValue::Callback(kind) if method == "bind" => {
                check_unknown_args(args).inspect_err(|_| self.note_call(Some(&method.into())))?;
                Ok((
                    NavValue::Callback(bind_callback_kind(kind, args)),
                    NavCount::Exact(0),
                ))
            }
            receiver if is_fixture_container(&receiver) => {
                Err("could not resolve a call on a container holding a Playwright fixture")
            }
            NavValue::PendingAssertion => self.eval_pending_assertion(method, args),
            receiver => {
                if let NavValue::Record(ref record) = receiver {
                    record.escape();
                }
                check_unknown_args(args).inspect_err(|_| self.note_call(Some(&method.into())))?;
                Ok((
                    pending_call_result(&receiver, args, awaited)?,
                    NavCount::Exact(0),
                ))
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
        let zero = NavCount::Exact(0);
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
            "context" => Ok((NavValue::Context, zero)),
            "mainFrame" => Err("could not analyze navigation or actions through a main frame"),
            "waitForURL" if awaited => Ok((NavValue::Other, zero)),
            "waitForEvent" => match args.first() {
                Some(NavValue::Text(ev)) if ev.as_ref() == "popup" && awaited => {
                    Ok((self.new_page(), zero))
                }
                Some(NavValue::Text(ev)) if ev.as_ref() == "popup" => {
                    Err("could not establish when the popup promise completes")
                }
                Some(NavValue::Text(ev)) => match (page_event(ev), frame.helper.is_some()) {
                    (PageEvent::SamePage, true) => Ok((NavValue::Page(page), zero)),
                    (PageEvent::Frame, true) => Err(UNTRACKED),
                    _ => Ok((NavValue::Other, zero)),
                },
                _ => Ok((NavValue::UnknownEvent, zero)),
            },
            _ => {
                check_unknown_args(args).inspect_err(|_| self.note_call(Some(&method.into())))?;
                Ok((pending_call_result(&NavValue::Other, args, awaited)?, zero))
            }
        }
    }
}
