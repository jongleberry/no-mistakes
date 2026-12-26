use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::calls::{is_keyboard_action, is_mouse_action};
use crate::test_flow::evaluate::locator::{chain, impl_locator_value};
use crate::test_flow::{Value, ACTIONS};

mod refs;
pub(super) use refs::{
    carries_fixture, has_awaited_callback, is_fixture_container, is_pending_call,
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
            Value::Text(text) => Ok((NavValue::Text(text.clone()), NavCount::Exact(0))),
            Value::Number(number) => Ok((NavValue::Number(*number), NavCount::Exact(0))),
            Value::This => Ok((
                frame
                    .object
                    .clone()
                    .map_or(NavValue::Other, NavValue::Object),
                NavCount::Exact(0),
            )),
            Value::Container(container) => {
                frame.check_container_operations(container)?;
                if let Some(elements) = &container.elements {
                    let (values, nav) = self.eval_args(frame, elements, line)?;
                    return Ok((NavValue::Sequence(values.into()), nav));
                }
                let val = if frame.references_tracked(&container.references) {
                    NavValue::ContainerWithFixture
                } else if frame.references_awaited_callback(&container.references) {
                    NavValue::CallbackContainer
                } else {
                    NavValue::Other
                };
                Ok((val, NavCount::Exact(0)))
            }
            Value::Callback(references, param_use) => {
                let captures_awaited = frame.references_awaited_callback(references);
                if param_use.unawaited
                    || (param_use.is_async && captures_awaited)
                    || frame.references_fixture(references)
                {
                    return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
                }
                Ok((
                    NavValue::Callback(param_use.awaited || captures_awaited),
                    NavCount::Exact(0),
                ))
            }
            Value::OpaqueFixture => Ok((NavValue::OpaqueFixture, NavCount::Exact(0))),
            Value::PromiseAll(elements, awaited) => {
                let (values, nav) = self.eval_args(frame, elements, line)?;
                if values.iter().any(is_pending_or_awaited_callback) {
                    return if *awaited {
                        Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK)
                    } else {
                        Ok((NavValue::PendingCallback, nav))
                    };
                }
                let value = if *awaited {
                    NavValue::Sequence(values.into())
                } else {
                    NavValue::Other
                };
                Ok((value, nav))
            }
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
            Value::Call(callee, args, awaited) => {
                self.eval_call(frame, callee, args, *awaited, line)
            }
            Value::Await(inner) => {
                let (value, nav) = self.eval_value(frame, inner, line)?;
                if is_pending_or_awaited_callback(&value) {
                    return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
                }
                Ok((value, nav))
            }
            Value::New(import, args) => self.eval_new(frame, import.as_ref(), args, line),
            _ => Ok((NavValue::Other, NavCount::Exact(0))),
        }
    }

    pub(super) fn eval_args(
        &mut self,
        frame: &NavFrame<'a>,
        args: &[Value],
        line: u32,
    ) -> Result<(Vec<NavValue<'a>>, NavCount), &'static str> {
        let mut out = Vec::with_capacity(args.len());
        let mut total = NavCount::Exact(0);
        for arg in args {
            let (val, nav) = self.eval_value(frame, arg, line)?;
            out.push(val);
            total = total.add(nav);
        }
        Ok((out, total))
    }
}

pub(super) fn expect_value<'a>(arg: Option<&NavValue<'a>>) -> NavValue<'a> {
    if arg.is_some_and(is_pending_or_awaited_callback) {
        NavValue::PendingCallback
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
