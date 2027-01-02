use super::super::calls::{
    callback_kind, has_unproven_closure, is_opaque, is_pending_or_awaited_callback,
    tracked_container_fixture,
};
use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::{evaluate::helpers, BindingTarget, Value};
use crate::test_flow::{CallbackKind, ContainerFacts, ContainerReferences};
use std::rc::Rc;

impl<'a> Frame<'a> {
    pub(super) fn check_container_operations(
        &self,
        container: &ContainerFacts,
    ) -> Result<(), &'static str> {
        container.check_operations(
            &self.bindings,
            self.touches_fixture(&container.operations),
            tracked_container_fixture,
        )
    }

    pub(super) fn references_tracked(&self, refs: &ContainerReferences) -> bool {
        (refs.uses_this && self.object.is_some())
            || refs
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(tracked_container_fixture))
    }

    pub(in crate::test_flow::evaluate) fn references_fixture_op(
        &self,
        refs: &ContainerReferences,
    ) -> bool {
        refs.invokes_callback(&self.bindings) || self.touches_fixture(refs)
    }

    fn touches_fixture(&self, refs: &ContainerReferences) -> bool {
        self.references_tracked(refs)
            || refs.active_hook_object
            || refs.active_bindings.iter().any(|id| {
                self.bindings
                    .get(id)
                    .is_some_and(|value| is_opaque(value) || is_pending_or_awaited_callback(value))
            })
    }

    pub(super) fn references_fixture(&self, refs: &ContainerReferences) -> bool {
        self.references_tracked(refs)
            || refs.uses_hook_object
            || refs
                .bindings
                .iter()
                .any(|id| self.bindings.get(id).is_some_and(is_opaque))
    }

    pub(super) fn references_callback_kind(&self, refs: &ContainerReferences) -> CallbackKind {
        refs.bindings
            .iter()
            .filter_map(|id| self.bindings.get(id).map(callback_kind))
            .max()
            .unwrap_or(CallbackKind::Safe)
    }

    pub(super) fn check_test_return(&self, value: &Runtime<'_>) -> Result<(), &'static str> {
        if self.helper.is_none() && self.object.is_none() && is_pending_or_awaited_callback(value) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(())
    }

    pub(super) fn eval_callback(
        &self,
        references: &ContainerReferences,
        param_use: crate::test_flow::CallbackParamUse,
        definition: Option<&std::sync::Arc<crate::test_flow::Function>>,
    ) -> Result<Runtime<'a>, &'static str> {
        let captures = self.references_callback_kind(references);
        let captures_fixture = self.references_fixture(references);
        if let Some(function) =
            definition.filter(|_| super::super::closure::executable_refs(references))
        {
            return Ok(Runtime::Closure(Rc::new(
                super::super::closure::CallbackClosure {
                    file: self.file,
                    function: function.clone(),
                    kind: super::super::closure::closure_kind(
                        param_use,
                        captures,
                        captures_fixture,
                    ),
                    captures_fixture,
                    unproven: super::super::closure::unproven(
                        param_use,
                        captures,
                        captures_fixture,
                    ),
                    captures: super::super::closure::capture_values(&self.bindings, references),
                },
            )));
        }
        if param_use.unawaited
            || (param_use.is_async && captures != CallbackKind::Safe)
            || captures_fixture
        {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(Runtime::Callback(param_use.kind.max(captures)))
    }

    pub(super) fn eval_await(
        &self,
        inner: &crate::test_flow::Value,
        line: Option<u32>,
        modules: &dyn super::Modules<'a>,
        effects: &mut super::Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let value = self.value(inner, line, modules, effects)?;
        if !matches!(value, Runtime::Sequence(_)) && is_pending_or_awaited_callback(&value) {
            return Err(super::super::handles::INLINE_CALLBACK);
        }
        Ok(value)
    }

    pub(in crate::test_flow::evaluate) fn eval_binding(
        &self,
        target: &BindingTarget,
        value: &Value,
        line: u32,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        if let Value::Callback(references, usage, definition) = value {
            // Binding a function defers its effects until invocation.
            return Ok(
                match self.eval_callback(references, *usage, definition.as_ref()) {
                    Ok(Runtime::Closure(closure)) if closure.unproven => {
                        Runtime::Closure(super::super::closure::bound_closure(&closure))
                    }
                    result => result.unwrap_or(Runtime::Callback(CallbackKind::ImmediateOp)),
                },
            );
        }
        let result = self.value(value, Some(line), modules, effects)?;
        if let (BindingTarget::Object(_) | BindingTarget::Name(_), Value::Container(container)) =
            (target, value)
        {
            if !tracked_container_fixture(&result) {
                if let Some(properties) = &container.record {
                    let record = helpers::eval_record(properties, result, &mut |field| {
                        self.value(field, Some(line), modules, effects)
                    })?;
                    if has_unproven_closure(&record) {
                        return Err(super::super::handles::INLINE_CALLBACK);
                    }
                    return Ok(record);
                }
            }
        }
        Ok(result)
    }
}
