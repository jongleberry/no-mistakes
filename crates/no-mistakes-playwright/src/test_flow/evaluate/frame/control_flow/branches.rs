use super::{Effects, Frame, Modules, RunFlow};
use crate::test_flow::evaluate::{helpers, Runtime};
use crate::test_flow::{BindingTarget, ContainerReferences, Statement};

impl<'a> Frame<'a> {
    pub(super) fn run_try(
        &mut self,
        line: u32,
        block: &[Statement],
        handler: Option<&[Statement]>,
        finalizer: Option<&[Statement]>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<RunFlow<'a>, (u32, &'static str)> {
        let before_exec = self.execution;
        let flow = if let Some(handler) = handler {
            self.run_branches(
                line,
                [block, handler],
                modules,
                effects,
                (
                    "could not follow a navigation or assertion inside a try/catch",
                    "could not establish whether a user action inside a try/catch runs",
                ),
            )?
        } else {
            self.run_flow(block, modules, effects)?
        };
        let Some(finalizer) = finalizer else {
            return Ok(flow);
        };
        self.execution = before_exec;
        let fin_flow = self.run_flow(finalizer, modules, effects)?;
        let flow_throw = matches!(flow, RunFlow::Continue(true) | RunFlow::Throw);
        let fin_throw = matches!(fin_flow, RunFlow::Continue(true) | RunFlow::Throw);
        if flow_throw || fin_throw {
            self.execution = super::super::super::expr_ops::Execution::MayNotRun;
        }
        Ok(match fin_flow {
            RunFlow::Return(value) => RunFlow::Return(value),
            RunFlow::Throw => RunFlow::Throw,
            RunFlow::MayReturn(fl) if matches!(flow, RunFlow::Continue(_)) => {
                RunFlow::MayReturn(fl)
            }
            RunFlow::MayReturn(_) | RunFlow::Continue(_) => match flow {
                RunFlow::Continue(t) => RunFlow::Continue(t || fin_throw),
                other => other,
            },
        })
    }

    pub(super) fn run_loop(
        &mut self,
        line: u32,
        (header, source, binding): (
            &ContainerReferences,
            &ContainerReferences,
            Option<&BindingTarget>,
        ),
        body: &[Statement],
        non_empty: bool,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<RunFlow<'a>, (u32, &'static str)> {
        if self.references_fixture_op(source) || self.references_fixture_op(header) {
            return Err((
                line,
                "could not analyze Playwright operations inside a loop header",
            ));
        }
        let mut child = self.may_not_run();
        if let Some(binding) = binding {
            helpers::bind_target(&mut child.bindings, binding, Runtime::OpaqueFixture)
                .map_err(|reason| (line, reason))?;
        }
        let mut body_effects = effects.clone();
        let outcome = child.run_flow(body, modules, &mut body_effects);
        effects.merge_nested(&body_effects);
        let flow = outcome?;
        if body_effects.navigations != effects.navigations {
            effects
                .deferred_failure
                .get_or_insert((line, "could not follow a navigation inside a loop"));
            effects.pending.clear();
            effects.maybe_confirmed.clear();
        } else if non_empty {
            effects.pending = body_effects.pending;
            effects.maybe_confirmed = body_effects.maybe_confirmed;
            effects
                .maybe_confirmed
                .retain(|page, _| effects.pending.contains_key(page));
            effects.acts = body_effects.acts;
        } else {
            if body_effects.pending != effects.pending {
                effects.deferred_failure.get_or_insert((
                    line,
                    "could not establish whether an assertion inside a loop runs",
                ));
                effects.pending.clear();
                effects.maybe_confirmed.clear();
            }
            if body_effects.acts && !effects.acts {
                effects.uncertain_action = effects.uncertain_action.take().or(Some((
                    line,
                    "could not establish whether a user action inside a loop runs",
                    self.helper.clone(),
                )));
            }
        }
        Ok(match flow {
            RunFlow::Return(v) if non_empty => RunFlow::Return(v),
            RunFlow::Return(_) => RunFlow::MayReturn(line),
            RunFlow::MayReturn(l) => RunFlow::MayReturn(l),
            RunFlow::Throw if non_empty => RunFlow::Throw,
            RunFlow::Throw => RunFlow::Continue(true),
            RunFlow::Continue(threw) => RunFlow::Continue(threw),
        })
    }

    pub(super) fn run_branches<'b>(
        &self,
        line: u32,
        branches: impl IntoIterator<Item = &'b [Statement]>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        (nav_reason, act_reason): (&'static str, &'static str),
    ) -> Result<RunFlow<'a>, (u32, &'static str)> {
        let base = effects.clone();
        let mut invalidate_pending = false;
        let mut may_return = false;
        let mut may_throw = false;
        for body in branches {
            let mut child = self.may_not_run();
            let mut branch_effects = base.clone();
            let outcome = child.run_flow(body, modules, &mut branch_effects);
            effects.merge_nested(&branch_effects);
            let flow = outcome?;
            if matches!(flow, RunFlow::Return(_) | RunFlow::MayReturn(_)) {
                may_return = true;
            }
            if matches!(flow, RunFlow::Throw | RunFlow::Continue(true)) {
                may_throw = true;
            }
            if branch_effects.navigations != base.navigations
                || branch_effects.pending != base.pending
            {
                effects.deferred_failure.get_or_insert((line, nav_reason));
                invalidate_pending = true;
            }
            if branch_effects.acts && !base.acts {
                effects.uncertain_action = effects.uncertain_action.take().or(Some((
                    line,
                    act_reason,
                    self.helper.clone(),
                )));
            }
        }
        if invalidate_pending {
            effects.pending.clear();
            effects.maybe_confirmed.clear();
        }
        Ok(if may_return {
            RunFlow::MayReturn(line)
        } else {
            RunFlow::Continue(may_throw)
        })
    }
}
