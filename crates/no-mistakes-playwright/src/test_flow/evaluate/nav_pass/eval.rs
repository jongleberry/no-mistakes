use super::{NavCount, NavFrame, NavPass, PathCounts};
use crate::test_flow::{ContainerReferences, Statement, SwitchCase};

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn run_block(
        &mut self,
        frame: &mut NavFrame<'a>,
        statements: &[Statement],
    ) -> Result<PathCounts, (u32, &'static str)> {
        let mut counts = PathCounts::empty();
        for statement in statements {
            if counts.continuing.is_none() {
                break;
            }
            let step = match statement {
                Statement::ReturnVoid => PathCounts::exit(NavCount::Exact(0)),
                Statement::Bind(id, line, value) => {
                    let line = frame.call_line.unwrap_or(*line);
                    let (val, nav) = self
                        .eval_value(frame, value, line)
                        .map_err(|reason| (line, reason))?;
                    frame.bindings.insert(*id, val);
                    PathCounts::one(nav)
                }
                Statement::Call(line, value) => {
                    let line = frame.call_line.unwrap_or(*line);
                    let (_, nav) = self
                        .eval_value(frame, value, line)
                        .map_err(|reason| (line, reason))?;
                    PathCounts::one(nav)
                }
                Statement::Return(line, value) | Statement::Throw(line, value) => {
                    let line = frame.call_line.unwrap_or(*line);
                    let (_, nav) = self
                        .eval_value(frame, value, line)
                        .map_err(|reason| (line, reason))?;
                    PathCounts::exit(nav)
                }
                Statement::If {
                    line,
                    condition,
                    consequent,
                    alternate,
                } => self.eval_if(frame, *line, condition, consequent, alternate.as_deref())?,
                Statement::Loop { line, header, body } => {
                    self.eval_loop(frame, *line, header, body)?
                }
                Statement::Switch {
                    line,
                    discriminant,
                    cases,
                    has_default,
                } => self.eval_switch(frame, *line, discriminant, cases, *has_default)?,
                Statement::Try {
                    block,
                    handler,
                    finalizer,
                } => self.eval_try(frame, block, handler.as_deref(), finalizer.as_deref())?,
            };
            counts = counts.then(step);
        }
        Ok(counts)
    }

    fn eval_if(
        &mut self,
        frame: &NavFrame<'a>,
        line: u32,
        condition: &ContainerReferences,
        consequent: &[Statement],
        alternate: Option<&[Statement]>,
    ) -> Result<PathCounts, (u32, &'static str)> {
        if frame.references_fixture(condition) {
            return Err((
                frame.call_line.unwrap_or(line),
                "could not analyze Playwright operations inside a branch condition",
            ));
        }
        let then_c = self.run_block(&mut frame.clone(), consequent)?;
        let else_c = match alternate {
            Some(alt) => self.run_block(&mut frame.clone(), alt)?,
            None => PathCounts::empty(),
        };
        Ok(then_c.join(else_c))
    }

    fn eval_loop(
        &mut self,
        frame: &NavFrame<'a>,
        line: u32,
        header: &ContainerReferences,
        body: &[Statement],
    ) -> Result<PathCounts, (u32, &'static str)> {
        if frame.references_fixture(header) {
            return Err((
                frame.call_line.unwrap_or(line),
                "could not analyze Playwright operations inside a loop header",
            ));
        }
        let body_c = self.run_block(&mut frame.clone(), body)?;
        let repeated = body_c.max_any().repeat_loop();
        Ok(PathCounts {
            continuing: Some(repeated),
            returned: body_c.returned.map(NavCount::repeat_loop),
        })
    }

    fn eval_switch(
        &mut self,
        frame: &NavFrame<'a>,
        line: u32,
        discriminant: &ContainerReferences,
        cases: &[SwitchCase],
        has_default: bool,
    ) -> Result<PathCounts, (u32, &'static str)> {
        if frame.references_fixture(discriminant)
            || cases
                .iter()
                .any(|case| frame.references_fixture(&case.test))
        {
            return Err((
                frame.call_line.unwrap_or(line),
                "could not analyze Playwright operations inside a switch header",
            ));
        }
        let mut combined = PathCounts {
            continuing: None,
            returned: None,
        };
        for start in 0..cases.len() {
            let mut branch_frame = frame.clone();
            let mut branch_c = PathCounts::empty();
            for case in &cases[start..] {
                let step = self.run_block(&mut branch_frame, &case.body)?;
                branch_c = branch_c.then(step);
                if !case.falls_through || branch_c.continuing.is_none() {
                    break;
                }
            }
            combined = combined.join(branch_c);
        }
        if !has_default {
            combined = combined.join(PathCounts::empty());
        }
        Ok(combined)
    }

    fn eval_try(
        &mut self,
        frame: &NavFrame<'a>,
        block: &[Statement],
        handler: Option<&[Statement]>,
        finalizer: Option<&[Statement]>,
    ) -> Result<PathCounts, (u32, &'static str)> {
        let try_c = self.run_block(&mut frame.clone(), block)?;
        let tc = if let Some(handler) = handler {
            let try_max = try_c.max_any();
            let catch_c = self.run_block(&mut frame.clone(), handler)?;
            let shifted = PathCounts {
                continuing: catch_c.continuing.map(|c| try_max.add(c)),
                returned: catch_c.returned.map(|r| try_max.add(r)),
            };
            try_c.join(shifted)
        } else {
            try_c
        };
        let Some(finalizer) = finalizer else {
            return Ok(tc);
        };
        let fin_c = self.run_block(&mut frame.clone(), finalizer)?;
        let fin_max = fin_c.max_any();
        let returned_from_tc = tc.returned.map(|r| r.add(fin_max));
        let continuing_through_fin = tc.then(fin_c);
        Ok(PathCounts {
            continuing: continuing_through_fin.continuing,
            returned: super::opt_max(returned_from_tc, continuing_through_fin.returned),
        })
    }
}
