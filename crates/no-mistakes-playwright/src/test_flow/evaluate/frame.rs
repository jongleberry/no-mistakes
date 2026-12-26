use super::helpers::MAX_DEPTH;
use super::{Effects, Frame, Modules, Object, Runtime, MAX_OBJECT_EXPANSIONS};
use crate::test_flow::{ContainerFacts, Statement, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use std::rc::Rc;
mod args;
mod control_flow;
mod member;
mod refs;

impl Effects {
    pub(super) fn new_page<'a>(&mut self) -> Runtime<'a> {
        let id = self.next_page;
        self.next_page += 1;
        Runtime::Page(id)
    }
}

impl<'a> Frame<'a> {
    pub(super) fn run(
        &mut self,
        statements: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, (u32, &'static str)> {
        match self.run_flow(statements, modules, effects)? {
            control_flow::RunFlow::Return(value) => Ok(value),
            control_flow::RunFlow::Continue
            | control_flow::RunFlow::MayReturn(_)
            | control_flow::RunFlow::Throw => Ok(Runtime::Other),
        }
    }

    // A pending result can no longer be checked by a later await or return.
    pub(super) fn discard(
        &self,
        value: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<(), &'static str> {
        match self.value(value, line, modules, effects)? {
            Runtime::PendingCallback => Err(super::handles::INLINE_CALLBACK),
            _ => Ok(()),
        }
    }

    pub(super) fn value(
        &self,
        value: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        Ok(match value {
            Value::Binding(id) => self.bindings.get(id).cloned().unwrap_or(Runtime::Other),
            Value::Import(import) if modules.expect(self.file, import) => Runtime::Expect,
            Value::Import(import) if modules.registrar(self.file, import) == Ok(true) => {
                Runtime::Registrar
            }
            Value::Boolean(value) => Runtime::Boolean(*value),
            Value::Text(text) => Runtime::Text(text.clone()),
            Value::Number(number) => Runtime::Number(*number),
            Value::This => self.object.clone().map_or(Runtime::Other, Runtime::Object),
            Value::Container(container) => {
                self.eval_container(container, line, modules, effects)?
            }
            Value::Callback(references, param_use) => self.eval_callback(references, *param_use)?,
            Value::OpaqueFixture => Runtime::OpaqueFixture,
            Value::PromiseAll(elements, awaited) => {
                self.eval_promise_all(elements, *awaited, line, modules, effects)?
            }
            Value::Member(owner, name) => {
                let receiver = self.value(owner, line, modules, effects)?;
                self.member(receiver, name, line, modules, effects)?
            }
            Value::ConsoleLog(method, args) => {
                let args = self.expand_args(args, false, line, modules, effects)?;
                super::calls::unknown(&args.evaluated)
                    .inspect_err(|_| effects.note_call(Some(method)))?;
                if args
                    .evaluated
                    .iter()
                    .any(|v| matches!(v, Runtime::PendingCallback))
                {
                    return Err(super::handles::INLINE_CALLBACK);
                }
                Runtime::Other
            }
            Value::Call(callee, args, awaited) => {
                self.call(callee, args, *awaited, line, modules, effects)?
            }
            Value::Await(inner) => self.eval_await(inner, line, modules, effects)?,
            Value::New(callee, args) => self.construct(callee, args, line, modules, effects)?,
            Value::Template(operations, _) => {
                if self.references_fixture_op(operations) {
                    return Err(
                        "could not analyze Playwright operations inside a template substitution",
                    );
                }
                Runtime::Other
            }
            _ => Runtime::Other,
        })
    }

    fn eval_container(
        &self,
        container: &ContainerFacts,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        self.check_container_operations(container)?;
        if let Some(elements) = &container.elements {
            let values = elements
                .iter()
                .map(|element| self.value(element, line, modules, effects))
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Runtime::Sequence(values.into()));
        }
        let trial = super::trial::resolve_trial(&self.bindings, container.trial);
        Ok(if self.references_tracked(&container.references) {
            Runtime::ContainerWithFixture { trial }
        } else {
            Runtime::Options {
                trial,
                callback: self.references_callback_kind(&container.references),
            }
        })
    }

    fn eval_promise_all(
        &self,
        elements: &[Value],
        awaited: bool,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let navs_before = effects.navigations;
        let confirmations_before = effects.confirmations;
        let unchecked_before = effects.unchecked.len();
        let values = elements
            .iter()
            .map(|element| self.value(element, line, modules, effects))
            .collect::<Result<Vec<_>, _>>()?;
        if awaited
            && values
                .iter()
                .any(super::calls::is_pending_or_awaited_callback)
        {
            return Err(super::handles::INLINE_CALLBACK);
        }
        if !awaited
            && values.iter().any(|v| {
                super::calls::callback_kind(v) >= crate::test_flow::CallbackKind::PendingOp
            })
        {
            return Ok(Runtime::PendingCallback);
        }
        if effects.navigations > navs_before && effects.confirmations > confirmations_before {
            effects.unchecked.truncate(unchecked_before);
            return Err(
                "could not establish the order of navigation and assertion inside Promise.all",
            );
        }
        Ok(if awaited {
            Runtime::Sequence(values.into())
        } else {
            Runtime::Other
        })
    }

    pub(super) fn in_object(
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
        })
    }
}
