use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::evaluate::calls::container_fixture;
use crate::test_flow::evaluate::helpers;
use crate::test_flow::{evaluate::policy, ContainerReferences, Statement};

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
        self.run_paths(&body[split..], modules, &mut paths)
            .inspect_err(|_| effects.note_call(paths.call.as_ref()))?;
        if paths.navigations != effects.navigations {
            return Err("could not follow a navigation inside a branch, loop or try");
        }
        if paths.pending != effects.pending {
            return Err("could not establish whether an assertion inside the helper runs");
        }
        let conditional = self.call_line.filter(|_| paths.acts && !effects.acts);
        let conditional = conditional.map(|line| {
            let reason = "could not establish whether a user action inside the helper runs";
            (line, reason, self.helper.clone())
        });
        effects.uncertain_action = effects
            .uncertain_action
            .take()
            .or(conditional)
            .or(paths.uncertain_action);
        effects.next_page = paths.next_page;
        effects.object_expansions = paths.object_expansions;
        Ok(Runtime::Other)
    }

    fn run_paths(
        &mut self,
        body: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<(), &'static str> {
        for statement in body {
            match statement {
                Statement::Bind(target, _, value) => {
                    let line = self.call_line.unwrap_or(0);
                    let value = self.eval_binding(target, value, line, modules, effects)?;
                    helpers::bind_target(&mut self.bindings, target, value)?;
                }
                Statement::Call(_, value) | Statement::Throw(_, value) => {
                    self.value(value, self.call_line, modules, effects)?;
                }
                Statement::Return(_, value) => {
                    let value = self.value(value, self.call_line, modules, effects)?;
                    if container_fixture(&value) {
                        return Err("could not establish which value the helper returns");
                    }
                    // The branches' values are dropped, so an unresolved event
                    // would no longer be reported where the caller uses it.
                    if matches!(value, Runtime::UnknownEvent) {
                        return Err("could not resolve the Playwright event name");
                    }
                }
                Statement::ReturnVoid => {}
                Statement::If {
                    condition,
                    consequent,
                    alternate,
                    ..
                } => {
                    self.check_condition(condition)?;
                    self.run_paths(consequent, modules, effects)?;
                    self.run_paths(alternate.as_deref().unwrap_or_default(), modules, effects)?;
                }
                Statement::Loop {
                    header,
                    source,
                    body,
                    ..
                } => {
                    // The loop variables are not bound, so calls on them would be lost.
                    if self.references_fixture(source) {
                        return Err("could not analyze Playwright operations inside a loop header");
                    }
                    self.check_condition(header)?;
                    self.run_paths(body, modules, effects)?;
                }
                Statement::Switch {
                    discriminant,
                    cases,
                    ..
                } => {
                    self.check_condition(discriminant)?;
                    for case in cases {
                        self.check_condition(&case.test)?;
                        self.run_paths(&case.body, modules, effects)?;
                    }
                }
                Statement::Try {
                    block,
                    handler,
                    finalizer,
                    ..
                } => {
                    self.run_paths(block, modules, effects)?;
                    for body in [handler, finalizer].into_iter().flatten() {
                        self.run_paths(body, modules, effects)?;
                    }
                }
            }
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
        if opaque && self.references_fixture(condition) {
            return Err("could not analyze Playwright operations inside a branch condition");
        }
        Ok(())
    }
}
