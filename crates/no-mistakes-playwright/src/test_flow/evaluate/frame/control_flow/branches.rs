use super::{Effects, Frame, Modules, RunFlow};
use crate::test_flow::{ContainerReferences, Statement};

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
            )?;
            RunFlow::Continue
        } else {
            self.run_flow(block, modules, effects)?
        };
        let Some(finalizer) = finalizer else {
            return Ok(flow);
        };
        match self.run_flow(finalizer, modules, effects)? {
            RunFlow::Return(value) => Ok(RunFlow::Return(value)),
            RunFlow::Continue => Ok(flow),
        }
    }

    pub(super) fn run_loop(
        &mut self,
        line: u32,
        (header, source): (&ContainerReferences, &ContainerReferences),
        body: &[Statement],
        non_empty: bool,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<(), (u32, &'static str)> {
        if self.references_fixture(source) || self.references_fixture(header) {
            return Err((
                line,
                "could not analyze Playwright operations inside a loop header",
            ));
        }
        let mut child = Frame {
            file: self.file,
            bindings: self.bindings.clone(),
            object: self.object.clone(),
            call_line: self.call_line,
            depth: self.depth,
            helper: self.helper.clone(),
            custom_fixtures: self.custom_fixtures,
        };
        let mut body_effects = effects.clone();
        let outcome = child.run_flow(body, modules, &mut body_effects);
        sync_shared(effects, &body_effects);
        outcome?;
        if body_effects.navigations != effects.navigations {
            effects
                .deferred_failure
                .get_or_insert((line, "could not follow a navigation inside a loop"));
            effects.pending.clear();
        } else if non_empty {
            effects.pending = body_effects.pending;
            effects.acts = body_effects.acts;
            effects.uncertain_action = body_effects.uncertain_action;
        } else {
            if body_effects.pending != effects.pending {
                effects.deferred_failure.get_or_insert((
                    line,
                    "could not establish whether an assertion inside a loop runs",
                ));
                effects.pending.clear();
            }
            if body_effects.acts && !effects.acts {
                effects.uncertain_action = effects.uncertain_action.take().or(Some((
                    line,
                    "could not establish whether a user action inside a loop runs",
                    self.helper.clone(),
                )));
            }
        }
        Ok(())
    }

    pub(super) fn run_branches<'b>(
        &self,
        line: u32,
        branches: impl IntoIterator<Item = &'b [Statement]>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
        (nav_reason, act_reason): (&'static str, &'static str),
    ) -> Result<(), (u32, &'static str)> {
        let base = effects.clone();
        let mut invalidate_pending = false;
        for body in branches {
            let mut child = Frame {
                file: self.file,
                bindings: self.bindings.clone(),
                object: self.object.clone(),
                call_line: self.call_line,
                depth: self.depth,
                helper: self.helper.clone(),
                custom_fixtures: self.custom_fixtures,
            };
            let mut branch_effects = base.clone();
            let outcome = child.run_flow(body, modules, &mut branch_effects);
            sync_shared(effects, &branch_effects);
            outcome?;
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
        }
        Ok(())
    }
}

fn sync_shared(target: &mut Effects, source: &Effects) {
    target.cross_file |= source.cross_file;
    target.confirmations = target.confirmations.max(source.confirmations);
    target.next_page = target.next_page.max(source.next_page);
    target.object_expansions = target.object_expansions.max(source.object_expansions);
    target.deferred_failure = target.deferred_failure.or(source.deferred_failure);
    if target.call.is_none() {
        target.call.clone_from(&source.call);
    }
}
