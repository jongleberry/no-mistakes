use super::super::{helpers::MAX_DEPTH, MAX_OBJECT_EXPANSIONS};
use super::{Effects, Frame, Modules, Object, Runtime};
use crate::test_flow::evaluate::calls::carries_fixture;
use no_mistakes_ts_facts::fx::FxHashMap;
use std::rc::Rc;

impl<'a> Frame<'a> {
    pub(super) fn member(
        &self,
        receiver: Runtime<'a>,
        name: &str,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        Ok(match receiver {
            Runtime::Absent => return self.execution.on_absent_member(),
            Runtime::Object(object) => {
                return self.object_member(object, name, line, modules, effects);
            }
            Runtime::ContainerWithFixture { .. } => {
                return Err(
                    "could not resolve a member of a container holding a Playwright fixture",
                );
            }
            Runtime::Sequence(items) if items.iter().any(carries_fixture) => {
                return Err(
                    "could not resolve a member of a container holding a Playwright fixture",
                );
            }
            Runtime::Options { callback, .. }
                if callback != crate::test_flow::CallbackKind::Safe =>
            {
                Runtime::Options {
                    trial: None,
                    callback,
                }
            }
            Runtime::PendingCallback => Runtime::PendingCallback,
            Runtime::Record(record) => record.get(name).unwrap_or_else(|| {
                match record.max_callback_kind(crate::test_flow::evaluate::calls::callback_kind) {
                    crate::test_flow::CallbackKind::Safe
                        if super::super::expr_ops::is_missing_plain_field(&record, name) =>
                    {
                        Runtime::Absent
                    }
                    crate::test_flow::CallbackKind::Safe => Runtime::Other,
                    callback => Runtime::Options {
                        trial: None,
                        callback,
                    },
                }
            }),
            Runtime::UnknownEvent => Runtime::UnknownEvent,
            Runtime::Page(id) if name == "keyboard" => Runtime::Keyboard(id),
            Runtime::Page(id) if name == "mouse" => Runtime::Mouse(id),
            Runtime::OpaqueFixture => Runtime::OpaqueFixture,
            Runtime::OpaqueAssertion if name == "not" => Runtime::OpaqueAssertion,
            assertion @ Runtime::Assertion(_) if name == "not" => assertion,
            Runtime::PendingAssertion => return pending_assertion_member(name),
            _ => Runtime::Other,
        })
    }

    fn object_member(
        &self,
        object: Rc<Object<'a>>,
        name: &str,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        if let Some(value) = object.properties.borrow().get(name) {
            return Ok(value.clone());
        }
        let (key, field) = object
            .class
            .fields
            .get_key_value(name)
            .ok_or("could not resolve the page-object field")?;
        let mut frame = self.in_object(Rc::clone(&object), line, effects)?;
        frame.bindings.clone_from(&object.params);
        let value = frame.value(field, line, modules, effects)?;
        // Locator fields are initialized once per instance. Never cache an object
        // here, since a field can reference its own receiver.
        if matches!(value, Runtime::FrameLocator(_) | Runtime::Locator(_)) {
            object
                .properties
                .borrow_mut()
                .insert(key.as_str(), value.clone());
        }
        Ok(value)
    }

    pub(in crate::test_flow::evaluate) fn call_object(
        &self,
        object: Rc<Object<'a>>,
        method: &str,
        invocation: (&[Runtime<'a>], bool),
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let (args, awaited) = invocation;
        let body = object
            .class
            .methods
            .get(method)
            .and_then(Option::as_ref)
            .filter(|body| !super::super::policy::contains_control_flow(body))
            .ok_or("could not resolve a supported page-object method")?;
        if !awaited || !args.is_empty() {
            return Err("the page-object method must be awaited and called without arguments");
        }
        let result = self
            .in_object(object, line, effects)?
            .run(body, modules, effects)
            .map_err(|(_, reason)| reason)?;
        if crate::test_flow::evaluate::calls::is_pending_or_awaited_callback(&result) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(result)
    }

    pub(in crate::test_flow::evaluate) fn call_pending_assertion(
        &self,
        method: &str,
        args: &[Runtime<'a>],
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        crate::test_flow::evaluate::calls::unknown(args)
            .inspect_err(|_| effects.note_call(Some(&method.into())))?;
        if matches!(method, "toThrow" | "toThrowError" | "toPass") {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(Runtime::Other)
    }
}

fn pending_assertion_member<'a>(name: &str) -> Result<Runtime<'a>, &'static str> {
    if name == "not" {
        Ok(Runtime::PendingAssertion)
    } else if matches!(name, "toThrow" | "toThrowError") {
        Err(super::super::handles::INLINE_CALLBACK)
    } else {
        Ok(Runtime::PendingCallback)
    }
}

impl<'a> Frame<'a> {
    pub(in crate::test_flow::evaluate) fn in_object(
        &self,
        object: Rc<Object<'a>>,
        line: Option<u32>,
        effects: &mut Effects,
    ) -> Result<Self, &'static str> {
        if self.depth >= MAX_DEPTH {
            return Err("exceeded the page-object nesting limit");
        }
        if effects.object_expansions >= MAX_OBJECT_EXPANSIONS {
            return Err("exceeded the page-object expansion limit");
        }
        effects.object_expansions += 1;
        Ok(Self {
            file: object.file,
            bindings: FxHashMap::default(),
            object: Some(object),
            call_line: line,
            depth: self.depth + 1,
            helper: self.helper.clone(),
            execution: self.execution,
        })
    }
}
