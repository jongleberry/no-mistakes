use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::calls::{is_keyboard_action, is_mouse_action};
use crate::test_flow::evaluate::helpers::HelperValue;
use crate::test_flow::evaluate::locator::{chain, impl_locator_value};
use crate::test_flow::{Value, ACTIONS};

mod compound;
mod refs;
pub(super) use refs::{
    bind_callback_kind, callback_kind, carries_fixture, has_awaited_callback,
    is_awaited_callback_call, is_fixture_container, is_immediate_call, is_pending_call,
    is_pending_or_awaited_callback, pending_call_result,
};

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_value(
        &mut self,
        frame: &NavFrame<'a>,
        value: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        match value {
            Value::Dynamic(reference) => {
                let (file, name) = self.modules.dynamic(
                    frame.file,
                    reference.as_ref().ok_or(super::super::NON_LITERAL)?,
                )?;
                Ok((NavValue::Imported(file, name), NavCount::Exact(0)))
            }
            Value::Fallback(id, right) => {
                if !matches!(frame.bindings.get(id), Some(NavValue::Absent)) {
                    return Err(super::super::OVERRIDE);
                }
                self.eval_value(frame, right, line)
            }
            Value::UrlPredicate(page, import) => {
                if !self.modules.expect(frame.file, import)
                    || !matches!(frame.bindings.get(page), Some(NavValue::Page(_)))
                {
                    return Err("could not establish a Playwright page URL assertion");
                }
                Ok((NavValue::Other, NavCount::Exact(0)))
            }
            Value::NavigationStatus(page, reply) => Ok((
                super::super::helpers::navigation_status(&frame.bindings, *page, *reply)?,
                NavCount::Exact(0),
            )),
            Value::RestItem(id, index) => Ok((
                super::super::helpers::rest_item(frame.bindings.get(id), *index)?,
                NavCount::Exact(0),
            )),
            Value::Binding(id) => Ok((
                frame.bindings.get(id).cloned().unwrap_or(NavValue::Other),
                NavCount::Exact(0),
            )),
            Value::Import(import) if self.modules.expect(frame.file, import) => {
                Ok((NavValue::Expect, NavCount::Exact(0)))
            }
            Value::Import(import) if self.modules.registrar(frame.file, import) == Ok(true) => {
                Ok((NavValue::Registrar, NavCount::Exact(0)))
            }
            Value::This => Ok((
                frame
                    .object
                    .clone()
                    .map_or(NavValue::Other, NavValue::Object),
                NavCount::Exact(0),
            )),
            _ => self.eval_operation(frame, value, line),
        }
    }

    fn eval_operation(
        &mut self,
        frame: &NavFrame<'a>,
        value: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        match value {
            Value::Container(container) => self.eval_container(frame, container, line),
            Value::Callback(references, param_use) => {
                self.eval_callback(frame, references, *param_use)
            }
            Value::OpaqueFixture => Ok((NavValue::OpaqueFixture, NavCount::Exact(0))),
            Value::PromiseAll(elements, _) => self.eval_promise_all(frame, elements, line),
            Value::Template(operations, parts) => {
                if frame.references_fixture_op(operations) {
                    return Err(
                        "could not analyze Playwright operations inside a template substitution",
                    );
                }
                Ok((frame.eval_template(parts), NavCount::Exact(0)))
            }
            Value::Member(owner, name) => {
                let (receiver, nav) = self.eval_value(frame, owner, line)?;
                let (member, m_nav) = self.eval_member(frame, receiver, name, line)?;
                Ok((member, nav.add(m_nav)))
            }
            Value::ConsoleLog(method, args) => {
                let (args, nav) = self.expand_args(frame, args, false, line)?;
                super::super::check_logged(
                    &args.evaluated,
                    |value| matches!(value, NavValue::ContainerWithFixture { getter_only: true }),
                    check_unknown_args,
                )
                .inspect_err(|_| self.note_call(Some(method)))?;
                if args
                    .evaluated
                    .iter()
                    .any(super::super::contains_pending_callback)
                {
                    return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
                }
                Ok((NavValue::Other, nav))
            }
            Value::Navigation(call) => self.eval_call(
                frame,
                &call.callee,
                &call.args,
                (call.awaited, Some(call)),
                line,
            ),
            Value::Call(callee, args, awaited) => {
                self.eval_call(frame, callee, args, (*awaited, None), line)
            }
            Value::Await(inner) => self.eval_await(frame, inner, line),
            Value::New(callee, args) => self.eval_new(frame, callee, args, line),
            _ => Ok((NavValue::literal(value), NavCount::Exact(0))),
        }
    }
}

pub(super) fn expect_value<'a>(arg: Option<&NavValue<'a>>, poll: bool) -> NavValue<'a> {
    if arg.is_some_and(is_pending_or_awaited_callback) {
        if poll {
            NavValue::PendingCallback
        } else {
            NavValue::PendingAssertion
        }
    } else {
        NavValue::Assertion
    }
}

pub(super) fn check_thrown(value: &NavValue<'_>) -> Result<(), &'static str> {
    if carries_fixture(value) || matches!(value, NavValue::OpaqueFixture | NavValue::UnknownEvent) {
        Err("could not follow a thrown Playwright fixture")
    } else {
        Ok(())
    }
}

pub(super) fn check_unknown_args(args: &[NavValue<'_>]) -> Result<(), &'static str> {
    for arg in args {
        if let NavValue::Record(record) = arg {
            record.escape();
        }
    }
    if args.iter().any(|arg| matches!(arg, NavValue::UnknownEvent)) {
        return Err("could not resolve the Playwright event name");
    }
    args.iter()
        .all(|arg| !carries_fixture(arg))
        .then_some(())
        .ok_or("a Playwright fixture, locator, or page object was passed to an unrecognized call")
}

pub(super) fn nav_user_action(receiver: &NavValue<'_>, method: &str) -> bool {
    match receiver {
        NavValue::Page(_) | NavValue::Locator(_) => ACTIONS.contains(&method),
        NavValue::Keyboard(_) => is_keyboard_action(method),
        NavValue::Mouse(_) => is_mouse_action(method),
        _ => false,
    }
}

impl_locator_value!(NavValue<'_>);

pub(super) fn nav_locator_chain<'a>(
    receiver: &NavValue<'a>,
    method: &str,
    args: &[NavValue<'a>],
) -> Option<NavValue<'a>> {
    chain(receiver, method, args)
}

pub(super) fn page_listener_callback(
    receiver: &NavValue<'_>,
    method: &str,
    args: &[NavValue<'_>],
) -> bool {
    use crate::test_flow::evaluate::handles::is_page_listener;
    use crate::test_flow::evaluate::helpers::HelperValue;
    let event = match args.first() {
        Some(NavValue::Text(text)) => Some(text.as_ref()),
        _ => None,
    };
    matches!(args.get(1), Some(NavValue::Callback(_)))
        && is_page_listener(receiver.handle(), method, event)
}
