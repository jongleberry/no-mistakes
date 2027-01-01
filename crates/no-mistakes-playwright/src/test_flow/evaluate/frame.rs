use super::{helpers::MAX_DEPTH, Effects, Frame, Modules, Object, Runtime, MAX_OBJECT_EXPANSIONS};
use crate::test_flow::evaluate::helpers::HelperValue;
use crate::test_flow::{ContainerFacts, Statement, Value};
use no_mistakes_ts_facts::fx::FxHashMap;
use std::rc::Rc;
mod args;
mod control_flow;
mod member;
mod refs;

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
            Value::Dynamic(reference) => {
                let (file, name) =
                    modules.dynamic(self.file, reference.as_ref().ok_or(super::NON_LITERAL)?)?;
                Runtime::Imported(file, name)
            }
            Value::Fallback(id, right) => {
                if !matches!(self.bindings.get(id), Some(Runtime::Absent)) {
                    return Err(super::OVERRIDE);
                }
                return self.value(right, line, modules, effects);
            }
            Value::RestItem(id, index) => super::helpers::rest_item(self.bindings.get(id), *index)?,
            Value::Binding(id) => self.bindings.get(id).cloned().unwrap_or(Runtime::Other),
            Value::Import(import) => self.import_value(import, modules),
            Value::This => self.object.clone().map_or(Runtime::Other, Runtime::Object),
            _ => self.eval_operation(value, line, modules, effects)?,
        })
    }

    fn eval_operation(
        &self,
        value: &Value,
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        Ok(match value {
            Value::Container(container) => {
                self.eval_container(container, line, modules, effects)?
            }
            Value::Callback(references, param_use) => self.eval_callback(references, *param_use)?,
            Value::OpaqueFixture => Runtime::OpaqueFixture,
            Value::PromiseAll(elements, _) => {
                self.eval_promise_all(elements, line, modules, effects)?
            }
            Value::Member(owner, name) => {
                let receiver = self.value(owner, line, modules, effects)?;
                self.member(receiver, name, line, modules, effects)?
            }
            Value::ConsoleLog(method, args) => {
                self.console_log(method, args, line, modules, effects)?
            }
            Value::Navigation(call) => {
                return self.call(
                    &call.callee,
                    &call.args,
                    (call.awaited, Some(call)),
                    line,
                    modules,
                    effects,
                )
            }
            Value::Call(callee, args, awaited) => {
                self.call(callee, args, (*awaited, None), line, modules, effects)?
            }
            Value::Await(inner) => self.eval_await(inner, line, modules, effects)?,
            Value::New(callee, args) => self.construct(callee, args, line, modules, effects)?,
            Value::Template(operations, _) => return self.template_value(operations),
            _ => Runtime::literal(value),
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
        let tracked = self.references_tracked(&container.references);
        if tracked || container.getter_may_act(&self.bindings) {
            return Ok(Runtime::ContainerWithFixture {
                trial,
                getter_only: !tracked,
            });
        }
        Ok(Runtime::Options {
            trial,
            callback: self.references_callback_kind(&container.references),
        })
    }

    fn eval_promise_all(
        &self,
        elements: &[Value],
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let navs_before = effects.navigations;
        let confirmations_before = effects.confirmations;
        let unchecked_before = effects.unchecked.len();
        let values = elements
            .iter()
            .map(|element| {
                if let Value::Callback(refs, usage) = element {
                    return Ok(self
                        .eval_callback(refs, *usage)
                        .unwrap_or(Runtime::Callback(
                            crate::test_flow::CallbackKind::ImmediateOp,
                        )));
                }
                self.value(element, line, modules, effects)
            })
            .collect::<Result<Vec<_>, _>>()?;
        if values.iter().any(super::contains_pending_callback) {
            return Err(super::handles::INLINE_CALLBACK);
        }
        if effects.navigations > navs_before && effects.confirmations > confirmations_before {
            effects.unchecked.truncate(unchecked_before);
            return Err(
                "could not establish the order of navigation and assertion inside Promise.all",
            );
        }
        Ok(Runtime::Sequence(values.into()))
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
