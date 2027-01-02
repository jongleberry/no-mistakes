use super::{
    args::returned_value, expr::carries_fixture, NavCount, NavFrame, NavObject, NavPass, NavValue,
};
use crate::test_flow::evaluate::helpers::{self, MAX_DEPTH};
use crate::test_flow::evaluate::MAX_OBJECT_EXPANSIONS;
use crate::test_flow::Value;
use std::rc::Rc;

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_member(
        &mut self,
        frame: &NavFrame<'a>,
        receiver: NavValue<'a>,
        name: &str,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        Ok(match receiver {
            NavValue::Absent => return Err(crate::test_flow::evaluate::expr_ops::ABSENT_MEMBER),
            NavValue::Object(object) => {
                if let Some(value) = object.properties.borrow().get(name) {
                    return Ok((value.clone(), NavCount::Exact(0)));
                }
                let (key, field) = object
                    .class
                    .fields
                    .get_key_value(name)
                    .ok_or("could not resolve the page-object field")?;
                let mut child = self.in_object(frame, Rc::clone(&object), line)?;
                child.bindings.extend(object.params.clone());
                let (value, nav) = self.eval_value(&child, field, line)?;
                if matches!(value, NavValue::FrameLocator(_) | NavValue::Locator(_)) {
                    object
                        .properties
                        .borrow_mut()
                        .insert(key.as_str(), value.clone());
                }
                (value, nav)
            }
            NavValue::ContainerWithFixture { .. } => {
                return Err(
                    "could not resolve a member of a container holding a Playwright fixture",
                );
            }
            NavValue::Sequence(items) if items.iter().any(carries_fixture) => {
                return Err(
                    "could not resolve a member of a container holding a Playwright fixture",
                );
            }
            NavValue::CallbackContainer(kind) => {
                (NavValue::CallbackContainer(kind), NavCount::Exact(0))
            }
            NavValue::PendingCallback => (NavValue::PendingCallback, NavCount::Exact(0)),
            NavValue::Record(record) => {
                let value = record.get(name).unwrap_or_else(|| {
                    match record.max_callback_kind(super::expr::callback_kind) {
                        crate::test_flow::CallbackKind::Safe
                            if crate::test_flow::evaluate::expr_ops::is_missing_plain_field(
                                &record, name,
                            ) =>
                        {
                            NavValue::Absent
                        }
                        crate::test_flow::CallbackKind::Safe => NavValue::Other,
                        kind => NavValue::CallbackContainer(kind),
                    }
                });
                (value, NavCount::Exact(0))
            }
            NavValue::UnknownEvent => (NavValue::UnknownEvent, NavCount::Exact(0)),
            NavValue::Page(id) if name == "keyboard" => {
                (NavValue::Keyboard(id), NavCount::Exact(0))
            }
            NavValue::Page(id) if name == "mouse" => (NavValue::Mouse(id), NavCount::Exact(0)),
            NavValue::OpaqueFixture => (NavValue::OpaqueFixture, NavCount::Exact(0)),
            NavValue::Assertion if name == "not" => (NavValue::Assertion, NavCount::Exact(0)),
            NavValue::PendingAssertion if name == "not" => {
                (NavValue::PendingAssertion, NavCount::Exact(0))
            }
            NavValue::PendingAssertion if matches!(name, "toThrow" | "toThrowError") => {
                return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
            }
            NavValue::PendingAssertion => (NavValue::PendingCallback, NavCount::Exact(0)),
            _ => (NavValue::Other, NavCount::Exact(0)),
        })
    }

    pub(super) fn eval_new(
        &mut self,
        frame: &NavFrame<'a>,
        callee: &Value,
        raw_args: &[Value],
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        let import = match callee {
            Value::Import(import) => Some(import),
            _ => None,
        };
        let (target, t_nav) = self.eval_value(frame, callee, line)?;
        let (args, nav) = self.expand_args(frame, raw_args, false, line)?;
        let nav = t_nav.add(nav);
        let Some(constructed) =
            helpers::resolve_object(self.modules, frame.file, import, &args, |value| {
                matches!(value, NavValue::Page(_))
            })?
        else {
            if super::expr::is_immediate_call(&target, &args.evaluated) {
                return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
            }
            let value = if super::expr::is_pending_call(&target, &args.evaluated) {
                NavValue::PendingCallback
            } else {
                NavValue::Other
            };
            return Ok((value, nav));
        };
        Ok((
            NavValue::Object(Rc::new(NavObject {
                file: constructed.file,
                class: constructed.class,
                properties: constructed.properties.into(),
                params: constructed.params,
            })),
            nav,
        ))
    }

    pub(super) fn in_object(
        &mut self,
        frame: &NavFrame<'a>,
        object: Rc<NavObject<'a>>,
        line: u32,
    ) -> Result<NavFrame<'a>, &'static str> {
        if frame.depth >= MAX_DEPTH {
            return Err("exceeded the page-object nesting limit");
        }
        if self.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the page-object expansion limit");
        }
        self.object_expansions += 1;
        let bindings = self
            .modules
            .file_facts(object.file)
            .map(|facts| &facts.static_values)
            .into_iter()
            .flatten()
            .map(|(&id, val)| (id, helpers::static_to_value(val)))
            .collect();
        Ok(NavFrame {
            file: object.file,
            bindings,
            object: Some(object),
            call_line: Some(line),
            depth: frame.depth + 1,
            helper: frame.helper.clone(),
        })
    }

    pub(super) fn eval_object_call(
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
        if super::expr::is_pending_or_awaited_callback(&returned) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok((returned, outcome.counts.max_any()))
    }

    pub(super) fn eval_pending_assertion(
        &mut self,
        method: &str,
        args: &[NavValue<'a>],
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        super::expr::check_unknown_args(args)
            .inspect_err(|_| self.note_call(Some(&method.into())))?;
        if matches!(method, "toThrow" | "toThrowError" | "toPass") {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok((NavValue::Other, NavCount::Exact(0)))
    }
}
