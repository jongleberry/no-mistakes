use super::{NavCount, NavFrame, NavObject, NavPass, NavValue};
use crate::schema::ImportRef;
use crate::test_flow::{ContainerReferences, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use std::rc::Rc;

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
            Value::Text(text) => Ok((NavValue::Text(text.clone()), NavCount::Exact(0))),
            Value::This => Ok((
                frame
                    .object
                    .clone()
                    .map_or(NavValue::Other, NavValue::Object),
                NavCount::Exact(0),
            )),
            Value::Container(container) => {
                if frame.references_fixture(&container.operations) {
                    return Err(
                        "could not analyze Playwright operations inside an object or array",
                    );
                }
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
                Ok((eval_member(receiver, name)?, nav))
            }
            Value::Call(callee, args, awaited) => {
                self.eval_call(frame, callee, args, *awaited, line)
            }
            Value::New(import, args) => self.eval_new(frame, import.as_ref(), args, line),
            _ => Ok((NavValue::Other, NavCount::Exact(0))),
        }
    }

    fn eval_new(
        &mut self,
        frame: &NavFrame<'a>,
        import: Option<&ImportRef>,
        args: &[Value],
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let (args, nav) = self.eval_args(frame, args, line)?;
        if args.iter().any(|arg| matches!(arg, NavValue::UnknownEvent)) {
            return Err("could not resolve the Playwright event name");
        }
        if !args.iter().any(carries_fixture) {
            return Ok((NavValue::Other, nav));
        }
        let (file, class) = import
            .and_then(|import| self.modules.class(frame.file, import))
            .ok_or("could not resolve a supported page-object class or constructor")?;
        let properties = class
            .constructor_properties
            .iter()
            .map(|(name, index)| {
                (
                    name.as_str(),
                    args.get(*index).cloned().unwrap_or(NavValue::Other),
                )
            })
            .collect::<FxHashMap<_, _>>();
        if !properties.values().any(|p| matches!(p, NavValue::Page)) {
            return Err("could not bind the page fixture to a page-object constructor property");
        }
        Ok((
            NavValue::Object(Rc::new(NavObject {
                file,
                class,
                properties,
            })),
            nav,
        ))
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

impl<'a> NavFrame<'a> {
    pub(super) fn references_fixture(&self, references: &ContainerReferences) -> bool {
        (references.uses_this && self.object.is_some())
            || references
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(carries_fixture))
    }
}

fn eval_member<'a>(receiver: NavValue<'a>, name: &str) -> Result<NavValue<'a>, &'static str> {
    Ok(match receiver {
        NavValue::Object(object) => object
            .properties
            .get(name)
            .cloned()
            .unwrap_or(NavValue::Other),
        NavValue::ContainerWithFixture => {
            return Err("could not resolve a member of a container holding a Playwright fixture");
        }
        NavValue::UnknownEvent => NavValue::UnknownEvent,
        _ => NavValue::Other,
    })
}

fn carries_fixture(value: &NavValue<'_>) -> bool {
    matches!(
        value,
        NavValue::Page | NavValue::Context | NavValue::Object(_) | NavValue::ContainerWithFixture
    )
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
