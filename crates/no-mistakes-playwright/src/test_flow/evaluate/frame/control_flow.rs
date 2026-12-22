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
                Statement::Bind(id, line, value) => {
                    let line = self.call_line.unwrap_or(*line);
                    let result = self
                        .value(value, Some(line), modules, effects)
                        .map_err(|reason| (line, reason))?;
                    self.bindings.insert(*id, result);
                }
                Statement::Call(line, value) => {
                    let line = self.call_line.unwrap_or(*line);
                    self.value(value, Some(line), modules, effects)
                        .map_err(|reason| (line, reason))?;
                }
                Statement::Return(line, value) => {
                    let line = self.call_line.unwrap_or(*line);
                    let result = self
                        .value(value, Some(line), modules, effects)
                        .map_err(|reason| (line, reason))?;
                    return Ok((result, true));
                }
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
                Statement::Switch {
                    line,
                    discriminant,
                    cases,
                    has_default,
                } => {
                    let line = self.call_line.unwrap_or(*line);
                    if self.run_switch(line, discriminant, cases, *has_default, modules, effects)? {
                        return Ok((Runtime::Other, true));
                    }
                }
                Statement::Try {
                    block,
                    handler,
                    finalizer,
                } => {
                    if self.run_try(
                        block,
                        handler.as_deref(),
                        finalizer.as_deref(),
                        modules,
                        effects,
                    )? {
                        return Ok((Runtime::Other, true));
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
        effects: &mut Effects<'_>,
    ) -> Result<bool, (u32, &'static str)> {
        if self.references_fixture(condition) {
            return Err((
                line,
                "could not analyze Playwright operations inside a branch condition",
            ));
        }
        let base = effects.clone_state();
        let mut continuing = Vec::new();
        let mut then_frame = self.clone_for_branch();
        let mut then_effects = effects.branch_from(&base);
        let then_outcome = then_frame.run_block(consequent, modules, &mut then_effects);
        effects.absorb_branch_side_effects(&mut then_effects);
        if then_outcome? {
            effects.record_returned_branch(&then_effects);
        } else {
            continuing.push(then_effects);
        }

        if let Some(alternate) = alternate {
            let mut else_frame = self.clone_for_branch();
            let mut else_effects = effects.branch_from(&base);
            let else_outcome = else_frame.run_block(alternate, modules, &mut else_effects);
            effects.absorb_branch_side_effects(&mut else_effects);
            if else_outcome? {
                effects.record_returned_branch(&else_effects);
            } else {
                continuing.push(else_effects);
            }
        } else {
            continuing.push(effects.branch_from(&base));
        }

        effects.merge_continuing_paths(&continuing)
    }

    pub(super) fn run_loop(
        &self,
        line: u32,
        header: &ContainerReferences,
        body: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects<'_>,
    ) -> Result<(), (u32, &'static str)> {
        if self.references_fixture(header) {
            return Err((
                line,
                "could not analyze Playwright operations inside a loop header",
            ));
        }
        let mut loop_base = effects.clone_state();
        loop_base.nav_count = NavCount::Exact(0);
        let mut loop_frame = self.clone_for_branch();
        let mut loop_effects = effects.branch_from(&loop_base);
        let outcome = loop_frame.run_block(body, modules, &mut loop_effects);
        effects.absorb_branch_side_effects(&mut loop_effects);
        outcome?;
        let repeated = loop_effects.total_nav_count().repeat_loop();
        effects.nav_count = effects.nav_count.add(repeated);
        effects.pending.extend(loop_effects.pending);
        effects.navigates |= loop_effects.navigates;
        effects.uncertain_action = effects.uncertain_action.or(loop_effects.uncertain_action);
        Ok(())
    }

    pub(super) fn clone_for_branch(&self) -> Self {
        Self {
            file: self.file,
            bindings: self.bindings.clone(),
            object: self.object.clone(),
            call_line: self.call_line,
            depth: self.depth,
        }
    }
}
