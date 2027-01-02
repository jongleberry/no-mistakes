use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::evaluate::calls::check_thrown;
use crate::test_flow::evaluate::{expr_ops::Execution, helpers, policy};
use crate::test_flow::Statement;
mod steps;
mod tail;
impl<'a> Frame<'a> {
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
        let (branches, tail) = tail::common_tail(&body[split..]);
        let outcome = self.run_paths(branches, modules, &mut paths, &mut returned_opaque);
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
        if !tail.is_empty() {
            return self.run(tail, modules, effects).map_err(|(_, r)| r);
        }
        Ok(if returned_opaque {
            Runtime::OpaqueFixture
        } else {
            Runtime::Other
        })
    }

    pub(super) fn run_paths(
        &mut self,
        body: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        returned_opaque: &mut bool,
    ) -> Result<bool, &'static str> {
        let mut may_exit = false;
        for statement in body {
            let exited = match statement {
                Statement::Bind(target, _, value) => {
                    let line = self.call_line.unwrap_or(0);
                    let value = self.eval_binding(target, value, line, modules, effects)?;
                    helpers::bind_target(&mut self.bindings, target, value)?;
                    false
                }
                Statement::Call(_, value) => {
                    self.discard(value, self.call_line, modules, effects)?;
                    false
                }
                Statement::Throw(_, value) => {
                    let val = self.value(value, self.call_line, modules, effects)?;
                    check_thrown(&val)?;
                    true
                }
                Statement::Return(_, value) => {
                    self.run_path_return(value, modules, effects, returned_opaque)?;
                    true
                }
                Statement::ReturnVoid => true,
                Statement::If {
                    condition,
                    consequent,
                    alternate,
                    ..
                } => {
                    self.check_condition(condition)?;
                    let then_exit = self.may_not_run().run_paths(
                        consequent,
                        modules,
                        effects,
                        returned_opaque,
                    )?;
                    let alt = alternate.as_deref().unwrap_or_default();
                    let else_exit =
                        self.may_not_run()
                            .run_paths(alt, modules, effects, returned_opaque)?;
                    then_exit || else_exit
                }
                Statement::Loop {
                    header,
                    source,
                    binding,
                    body,
                    ..
                } => self.run_path_loop(
                    (header, source, binding.as_ref()),
                    body,
                    modules,
                    effects,
                    returned_opaque,
                )?,
                Statement::Switch {
                    discriminant,
                    cases,
                    ..
                } => {
                    self.run_path_switch(discriminant, cases, modules, effects, returned_opaque)?
                }
                Statement::Try {
                    block,
                    handler,
                    finalizer,
                    ..
                } => {
                    let mut exited = if let Some(handler) = handler {
                        let b = self.may_not_run().run_paths(
                            block,
                            modules,
                            effects,
                            returned_opaque,
                        )?;
                        let h = self.may_not_run().run_paths(
                            handler,
                            modules,
                            effects,
                            returned_opaque,
                        )?;
                        b || h
                    } else {
                        self.clone()
                            .run_paths(block, modules, effects, returned_opaque)?
                    };
                    if let Some(finalizer) = finalizer {
                        exited |=
                            self.clone()
                                .run_paths(finalizer, modules, effects, returned_opaque)?;
                    }
                    exited
                }
            };
            if exited {
                may_exit = true;
                self.execution = Execution::MayNotRun;
            }
        }
        Ok(may_exit)
    }
}
