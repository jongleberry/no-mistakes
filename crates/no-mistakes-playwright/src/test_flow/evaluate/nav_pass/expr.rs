use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::calls::{is_keyboard_action, is_mouse_action};
use crate::test_flow::evaluate::locator::{chain_location, Location, LocatorArg, LocatorChain};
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
                let val = if frame.references_fixture(&container.references) {
                    NavValue::ContainerWithFixture
                } else {
                    NavValue::Other
                };
                Ok((val, NavCount::Exact(0)))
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
    )
}

fn container_fixture(value: &NavValue<'_>) -> bool {
    carries_fixture(value) || matches!(value, NavValue::Assertion)
}

pub(super) fn check_unknown_args(args: &[NavValue<'_>]) -> Result<(), &'static str> {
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

pub(super) fn nav_locator_chain<'a>(
    receiver: &NavValue<'a>,
    method: &str,
    args: &[NavValue<'a>],
) -> Option<NavValue<'a>> {
    let location = match receiver {
        NavValue::Page(page) => Location::root(*page),
        NavValue::Locator(location) | NavValue::FrameLocator(location) => location.clone(),
        _ => return None,
    };
    let arg = match args {
        [NavValue::Number(index)] => Some(LocatorArg::Number(*index)),
        [NavValue::Text(text)] => Some(LocatorArg::Text(text.clone())),
        _ => None,
    };
    let chained = chain_location(
        location,
        matches!(receiver, NavValue::Locator(_)),
        matches!(receiver, NavValue::FrameLocator(_)),
        method,
        args.is_empty(),
        arg,
    )?;
    Some(match chained {
        LocatorChain::Locator(loc) => NavValue::Locator(loc),
        LocatorChain::FrameLocator(loc) => NavValue::FrameLocator(loc),
    })
}
