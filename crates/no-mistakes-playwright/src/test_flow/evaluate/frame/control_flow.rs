use super::super::{Effects, Frame, Modules, NavCount, Runtime};
use crate::test_flow::{ContainerReferences, Statement};

impl<'a> Frame<'a> {
    pub(super) fn run_block(
        &mut self,
        statements: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects<'_>,
    ) -> Result<bool, (u32, &'static str)> {
        self.run_inner(statements, modules, effects)
            .map(|(_, returned)| returned)
    }

    pub(super) fn run_inner(
        &mut self,
        statements: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects<'_>,
    ) -> Result<(Runtime<'a>, bool), (u32, &'static str)> {
        for statement in statements {
            match statement {
                Statement::ReturnVoid => return Ok((Runtime::Other, true)),
                Statement::If {
                    line,
                    condition,
                    consequent,
                    alternate,
                } => {
                    let line = self.call_line.unwrap_or(*line);
                    if self.run_if(
                        line,
                        condition,
                        consequent,
                        alternate.as_deref(),
                        modules,
                        effects,
                    )? {
                        return Ok((Runtime::Other, true));
                    }
                }
                Statement::Loop { line, header, body } => {
                    let line = self.call_line.unwrap_or(*line);
                    self.run_loop(line, header, body, modules, effects)?;
                }
                Statement::Bind(_, line, value)
                | Statement::Call(line, value)
                | Statement::Return(line, value) => {
                    let line = self.call_line.unwrap_or(*line);
                    let result = self
                        .value(value, Some(line), modules, effects)
                        .map_err(|reason| (line, reason))?;
                    match statement {
                        Statement::Bind(id, _, _) => {
                            self.bindings.insert(*id, result);
                        }
                        Statement::Return(..) => return Ok((result, true)),
                        Statement::Call(..) => {}
                        _ => unreachable!(),
                    }
                }
            }
        }
        Ok((Runtime::Other, false))
    }

    pub(super) fn run_if(
        &self,
        line: u32,
        condition: &ContainerReferences,
        consequent: &[Statement],
        alternate: Option<&[Statement]>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<bool, (u32, &'static str)> {
        if self.references_fixture(condition) {
            return Err((
                line,
                "could not analyze Playwright operations inside a branch condition",
            ));
        }
        let base_pending = effects.pending.clone();
        let base_nav_count = effects.nav_count;
        let base_navigates = effects.navigates;
        let base_acts = effects.acts;
        let base_uncertain = effects.uncertain_action;

        let mut then_frame = self.clone_for_branch();
        let mut then_effects = effects.branch_snapshot(
            &base_pending,
            base_nav_count,
            base_navigates,
            base_acts,
            base_uncertain,
        );
        let then_outcome = then_frame.run_block(consequent, modules, &mut then_effects);
        effects.absorb_branch_side_effects(&mut then_effects);
        let then_returned = then_outcome?;

        let (else_returned, else_effects) = if let Some(alternate) = alternate {
            let mut else_frame = self.clone_for_branch();
            let mut else_effects = effects.branch_snapshot(
                &base_pending,
                base_nav_count,
                base_navigates,
                base_acts,
                base_uncertain,
            );
            let else_outcome = else_frame.run_block(alternate, modules, &mut else_effects);
            effects.absorb_branch_side_effects(&mut else_effects);
            (else_outcome?, else_effects)
        } else {
            (
                false,
                effects.branch_snapshot(
                    &base_pending,
                    base_nav_count,
                    base_navigates,
                    base_acts,
                    base_uncertain,
                ),
            )
        };

        if then_returned {
            effects.record_returned_branch(&then_effects);
        }
        if else_returned {
            effects.record_returned_branch(&else_effects);
        }

        match (then_returned, else_returned) {
            (true, true) => Ok(true),
            (true, false) => {
                effects.restore_continuing_state(&else_effects);
                Ok(false)
            }
            (false, true) => {
                effects.restore_continuing_state(&then_effects);
                Ok(false)
            }
            (false, false) => {
                effects.join_continuing_branches(&then_effects, &else_effects);
                Ok(false)
            }
        }
    }

    pub(super) fn run_loop(
        &self,
        line: u32,
        header: &ContainerReferences,
        body: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<bool, (u32, &'static str)> {
        if self.references_fixture(header) {
            return Err((
                line,
                "could not analyze Playwright operations inside a loop header",
            ));
        }
        let mut loop_frame = self.clone_for_branch();
        let mut loop_effects = effects.branch_snapshot(
            &effects.pending.clone(),
            NavCount::Exact(0),
            effects.navigates,
            effects.acts,
            effects.uncertain_action,
        );
        let returned = loop_frame.run_block(body, modules, &mut loop_effects);
        effects.absorb_branch_side_effects(&mut loop_effects);
        let returned = returned?;
        let base_nav = effects.nav_count;
        let body_nav = loop_effects
            .nav_count
            .max(loop_effects.max_returned_nav_count);
        effects.nav_count = base_nav.add(body_nav.repeat_loop());
        if returned {
            effects.record_returned_branch(&loop_effects);
        }
        effects.pending.extend(loop_effects.pending);
        effects.navigates |= loop_effects.navigates;
        effects.uncertain_action = effects.uncertain_action.or(loop_effects.uncertain_action);
        Ok(false)
    }

    fn clone_for_branch(&self) -> Self {
        Self {
            file: self.file,
            bindings: self.bindings.clone(),
            object: self.object.clone(),
            call_line: self.call_line,
            depth: self.depth,
        }
    }
}
