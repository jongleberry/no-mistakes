use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::calls::{is_keyboard_action, is_mouse_action};
use crate::test_flow::evaluate::locator::{chain, impl_locator_value};
use crate::test_flow::{ContainerFacts, ContainerReferences, Value, ACTIONS};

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
                let val = if frame.references_fixture(&container.references) {
                    NavValue::ContainerWithFixture
                } else {
                    NavValue::Other
                };
                Ok((val, NavCount::Exact(0)))
            }
            Value::Callback(references) => {
                if frame.references_fixture(references)
                    || references
                        .bindings
                        .iter()
                        .any(|id| frame.custom_fixtures.contains(id))
                {
                    return Err(
                        "could not analyze Playwright operations inside an inline callback",
                    );
                }
                Ok((NavValue::Other, NavCount::Exact(0)))
            }
            Value::PromiseAll(elements, awaited) => {
                let (values, nav) = self.eval_args(frame, elements, line)?;
                let value = if *awaited {
                    NavValue::Sequence(values.into())
                } else {
                    NavValue::Other
                };
                Ok((value, nav))
            }
            Value::Template(operations, parts) => {
                if frame.references_fixture(operations) {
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

impl NavFrame<'_> {
    /// A helper's condition may read the page; a test's may not touch it at all.
    pub(super) fn refuses(&self, condition: &ContainerReferences) -> bool {
        let opaque = || {
            condition.calls_other
                || condition.read_roots.iter().any(|id| {
                    !matches!(
                        self.bindings.get(id),
                        Some(NavValue::Page(_) | NavValue::Locator(_) | NavValue::FrameLocator(_))
                    )
                })
        };
        (self.helper.is_none() || opaque()) && self.references_fixture(condition)
    }

    fn check_container_operations(&self, container: &ContainerFacts) -> Result<(), &'static str> {
        if self.references_fixture(&container.operations)
            || container.locator_receivers.iter().any(|receiver| {
                self.bindings.get(receiver).is_some_and(|binding| {
                    container_fixture(binding)
                        && !matches!(binding, NavValue::Page(_) | NavValue::Locator(_))
                })
            })
        {
            return Err("could not analyze Playwright operations inside an object or array");
        }
        Ok(())
    }

    pub(super) fn references_fixture(&self, references: &ContainerReferences) -> bool {
        (references.uses_this && self.object.is_some())
            || references
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(container_fixture))
    }
}

pub(super) fn carries_fixture(value: &NavValue<'_>) -> bool {
    matches!(
        value,
        NavValue::Page(_)
            | NavValue::Keyboard(_)
            | NavValue::Mouse(_)
            | NavValue::Locator(_)
            | NavValue::FrameLocator(_)
            | NavValue::Context
            | NavValue::Object(_)
            | NavValue::ContainerWithFixture
    ) || matches!(value, NavValue::Record(record) if record.any(carries_fixture))
        || matches!(value, NavValue::Sequence(items) if items.iter().any(carries_fixture))
}

fn container_fixture(value: &NavValue<'_>) -> bool {
    carries_fixture(value) || matches!(value, NavValue::Assertion)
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
