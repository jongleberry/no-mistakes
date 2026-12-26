use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::evaluate::calls::{
    check_thrown, has_opaque, is_opaque, is_pending_or_awaited_callback, tracked_container_fixture,
};
use crate::test_flow::evaluate::helpers;
use crate::test_flow::{
    evaluate::policy, BindingTarget, ContainerReferences, Statement, SwitchCase, Value,
};

impl<'a> Frame<'a> {
    /// Runs a helper body. Statements from the first branch, loop or `try` on
    /// may not run, so the helper is only followed if none of them navigates or
    /// confirms a destination.
    pub(super) fn run_helper(
        &mut self,
        body: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let split = body
            .iter()
            .position(|statement| policy::contains_control_flow(std::slice::from_ref(statement)));
        let Some(split) = split else {
            return self
                .run(body, modules, effects)
                .map_err(|(_, reason)| reason);
        };
        self.run(&body[..split], modules, effects)
            .map_err(|(_, reason)| reason)?;
        let mut paths = effects.clone();
        let mut returned_opaque = false;
        let outcome = self.run_paths(&body[split..], modules, &mut paths, &mut returned_opaque);
        let conditional = self.call_line.filter(|_| paths.acts && !effects.acts);
        let conditional = conditional.map(|line| {
            let reason = "could not establish whether a user action inside the helper runs";
            (line, reason, self.helper.clone())
        });
        effects.uncertain_action = effects.uncertain_action.take().or(conditional);
        let pending_changed = paths.pending != effects.pending;
        effects.merge_nested(&paths);
        outcome?;
        if paths.navigations != effects.navigations {
            return Err("could not follow a navigation inside a branch, loop or try");
        }
        if pending_changed {
            return Err("could not establish whether an assertion inside the helper runs");
        }
        Ok(if returned_opaque {
            Runtime::OpaqueFixture
        } else {
            Runtime::Other
        })
    }

    fn run_paths(
        &mut self,
        body: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        returned_opaque: &mut bool,
    ) -> Result<(), &'static str> {
        for statement in body {
            match statement {
                Statement::Bind(target, _, value) => {
                    let line = self.call_line.unwrap_or(0);
                    let value = self.eval_binding(target, value, line, modules, effects)?;
                    helpers::bind_target(&mut self.bindings, target, value)?;
                }
                Statement::Call(_, value) => {
                    self.discard(value, self.call_line, modules, effects)?;
                }
                Statement::Throw(_, value) => {
                    let val = self.value(value, self.call_line, modules, effects)?;
                    check_thrown(&val)?;
                }
                Statement::Return(_, value) => {
                    self.run_path_return(value, modules, effects, returned_opaque)?;
                }
                Statement::ReturnVoid => {}
                Statement::If {
                    condition,
                    consequent,
                    alternate,
                    ..
                } => {
                    self.check_condition(condition)?;
                    self.run_paths(consequent, modules, effects, returned_opaque)?;
                    let alt = alternate.as_deref().unwrap_or_default();
                    self.run_paths(alt, modules, effects, returned_opaque)?;
                }
                Statement::Loop {
                    header,
                    source,
                    binding,
                    body,
                    ..
                } => {
                    let head = (header, source, binding.as_ref());
                    self.run_path_loop(head, body, modules, effects, returned_opaque)?;
                }
                Statement::Switch {
                    discriminant,
                    cases,
                    ..
                } => {
                    self.run_path_switch(discriminant, cases, modules, effects, returned_opaque)?;
                }
                Statement::Try {
                    block,
                    handler,
                    finalizer,
                    ..
                } => {
                    self.run_paths(block, modules, effects, returned_opaque)?;
                    for body in [handler, finalizer].into_iter().flatten() {
                        self.run_paths(body, modules, effects, returned_opaque)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn run_path_return(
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

    fn run_path_loop(
        &self,
        (header, source, binding): (
            &ContainerReferences,
            &ContainerReferences,
            Option<&BindingTarget>,
        ),
        body: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        returned_opaque: &mut bool,
    ) -> Result<(), &'static str> {
        if self.references_fixture_op(source) {
            return Err("could not analyze Playwright operations inside a loop header");
        }
        self.check_condition(header)?;
        // Non-literal `for...of` bindings are treated as untracked fixtures so calls on them stay incomplete.
        let mut child = self.clone();
        if let Some(binding) = binding {
            helpers::bind_target(&mut child.bindings, binding, Runtime::OpaqueFixture)?;
        }
        child.run_paths(body, modules, effects, returned_opaque)
    }

    fn run_path_switch(
        &mut self,
        discriminant: &ContainerReferences,
        cases: &[SwitchCase],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        returned_opaque: &mut bool,
    ) -> Result<(), &'static str> {
        self.check_condition(discriminant)?;
        for case in cases {
            self.check_condition(&case.test)?;
            self.run_paths(&case.body, modules, effects, returned_opaque)?;
        }
        Ok(())
    }

    fn check_condition(&self, condition: &ContainerReferences) -> Result<(), &'static str> {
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
