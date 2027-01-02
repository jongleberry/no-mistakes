use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::evaluate::calls::{
    has_opaque, is_opaque, is_pending_or_awaited_callback, tracked_container_fixture,
};
use crate::test_flow::evaluate::helpers;
use crate::test_flow::{BindingTarget, ContainerReferences, SwitchCase, Value};

impl<'a> Frame<'a> {
    pub(super) fn run_path_return(
        &self,
        value: &Value,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        returned_opaque: &mut bool,
    ) -> Result<(), &'static str> {
        let value = self.value(value, self.call_line, modules, effects)?;
        if tracked_container_fixture(&value) || is_pending_or_awaited_callback(&value) {
            return Err("could not establish which value the helper returns");
        }
        // Dropped branch values must still report an unresolved event.
        if matches!(value, Runtime::UnknownEvent) {
            return Err("could not resolve the Playwright event name");
        }
        if is_opaque(&value) || has_opaque(&value) {
            *returned_opaque = true;
        }
        Ok(())
    }

    pub(super) fn run_path_loop(
        &self,
        (header, source, binding): (
            &ContainerReferences,
            &ContainerReferences,
            Option<&BindingTarget>,
        ),
        body: &[crate::test_flow::Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        returned_opaque: &mut bool,
    ) -> Result<bool, &'static str> {
        if self.references_fixture_op(source) {
            return Err("could not analyze Playwright operations inside a loop header");
        }
        self.check_condition(header)?;
        // Non-literal `for...of` bindings are treated as untracked fixtures so calls on them stay incomplete.
        let mut child = self.may_not_run();
        if let Some(binding) = binding {
            helpers::bind_target(&mut child.bindings, binding, Runtime::OpaqueFixture)?;
        }
        child.run_paths(body, modules, effects, returned_opaque)
    }

    pub(super) fn run_path_switch(
        &mut self,
        discriminant: &ContainerReferences,
        cases: &[SwitchCase],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        returned_opaque: &mut bool,
    ) -> Result<bool, &'static str> {
        self.check_condition(discriminant)?;
        let mut may_exit = false;
        for case in cases {
            self.check_condition(&case.test)?;
            may_exit |=
                self.may_not_run()
                    .run_paths(&case.body, modules, effects, returned_opaque)?;
        }
        Ok(may_exit)
    }

    pub(super) fn check_condition(
        &self,
        condition: &ContainerReferences,
    ) -> Result<(), &'static str> {
        let opaque = condition.calls_other
            || condition.read_roots.iter().any(|id| {
                !matches!(
                    self.bindings.get(id),
                    Some(Runtime::Page(_) | Runtime::Locator(_) | Runtime::FrameLocator(_))
                )
            });
        if opaque && self.references_fixture_op(condition) {
            return Err("could not analyze Playwright operations inside a branch condition");
        }
        Ok(())
    }
}
