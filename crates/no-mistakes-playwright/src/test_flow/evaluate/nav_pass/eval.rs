use super::{BlockOutcome, NavCount, NavFrame, NavPass, NavValue, PathCounts, ReturnValue};
use crate::test_flow::evaluate::helpers;
use crate::test_flow::{BindingTarget, ContainerReferences, Statement, SwitchCase};

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn run_block(
        &mut self,
        frame: &mut NavFrame<'a>,
        statements: &[Statement],
    ) -> Result<BlockOutcome<'a>, (u32, &'static str)> {
        let mut outcome = BlockOutcome::empty();
        for statement in statements {
            if outcome.counts.continuing.is_none() {
                break;
            }
            let step = match statement {
                Statement::ReturnVoid => {
                    BlockOutcome::exit(NavCount::Exact(0), ReturnValue::Value(NavValue::Other))
                }
                Statement::Bind(target, line, value) => {
                    let line = frame.call_line.unwrap_or(*line);
                    let (val, nav) = self
                        .eval_binding(frame, target, value, line)
                        .map_err(|reason| (line, reason))?;
                    helpers::bind_target(&mut frame.bindings, target, val)
                        .map_err(|reason| (line, reason))?;
                    BlockOutcome::one(nav)
                }
                Statement::Call(line, value) => {
                    let line = frame.call_line.unwrap_or(*line);
                    let (val, nav) = self.eval_value(frame, value, line).map_err(|r| (line, r))?;
                    if matches!(val, NavValue::PendingCallback) {
                        return Err((line, super::super::handles::INLINE_CALLBACK));
                    }
                    BlockOutcome::one(nav)
                }
                Statement::Return(line, value) => {
                    let line = frame.call_line.unwrap_or(*line);
                    let (val, nav) = self.eval_value(frame, value, line).map_err(|r| (line, r))?;
                    frame.check_test_return(&val).map_err(|r| (line, r))?;
                    BlockOutcome::exit(nav, ReturnValue::Value(val))
                }
                Statement::Throw(line, value) => {
                    let line = frame.call_line.unwrap_or(*line);
                    let (val, nav) = self
                        .eval_value(frame, value, line)
                        .map_err(|reason| (line, reason))?;
                    super::expr::check_thrown(&val).map_err(|reason| (line, reason))?;
                    BlockOutcome::exit(nav, ReturnValue::None)
                }
                Statement::If {
                    line,
                    condition,
                    consequent,
                    alternate,
                } => self.eval_if(frame, *line, condition, consequent, alternate.as_deref())?,
                Statement::Loop {
                    line,
                    header,
                    source,
                    binding,
                    body,
                    ..
                } => self.eval_loop(frame, *line, (header, source), binding.as_ref(), body)?,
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
                    ..
                } => self.eval_try(frame, block, handler.as_deref(), finalizer.as_deref())?,
            };
            outcome = outcome.then(step);
        }
        Ok(outcome)
    }

    fn eval_if(
        &mut self,
        frame: &NavFrame<'a>,
        line: u32,
        condition: &ContainerReferences,
        consequent: &[Statement],
        alternate: Option<&[Statement]>,
    ) -> Result<BlockOutcome<'a>, (u32, &'static str)> {
        if frame.refuses(condition) {
            return Err((
                frame.call_line.unwrap_or(line),
                "could not analyze Playwright operations inside a branch condition",
            ));
        }
        let then_o = self.run_block(&mut frame.clone(), consequent)?;
        let else_o = match alternate {
            Some(alt) => self.run_block(&mut frame.clone(), alt)?,
            None => BlockOutcome::empty(),
        };
        Ok(then_o.join(else_o))
    }

    fn eval_loop(
        &mut self,
        frame: &NavFrame<'a>,
        line: u32,
        (header, source): (&ContainerReferences, &ContainerReferences),
        binding: Option<&BindingTarget>,
        body: &[Statement],
    ) -> Result<BlockOutcome<'a>, (u32, &'static str)> {
        let line = frame.call_line.unwrap_or(line);
        if frame.refuses(header) || frame.references_fixture_op(source) {
            return Err((
                line,
                "could not analyze Playwright operations inside a loop header",
            ));
        }
        let mut child = frame.clone();
        if let Some(binding) = binding {
            helpers::bind_target(&mut child.bindings, binding, NavValue::OpaqueFixture)
                .map_err(|reason| (line, reason))?;
        }
        let body_o = self.run_block(&mut child, body)?;
        Ok(BlockOutcome {
            counts: body_o.counts.loop_counts(),
            returned_value: body_o.returned_value,
        })
    }

    fn eval_switch(
        &mut self,
        frame: &NavFrame<'a>,
        line: u32,
        discriminant: &ContainerReferences,
        cases: &[SwitchCase],
        has_default: bool,
    ) -> Result<BlockOutcome<'a>, (u32, &'static str)> {
        if frame.refuses(discriminant) || cases.iter().any(|case| frame.refuses(&case.test)) {
            return Err((
                frame.call_line.unwrap_or(line),
                "could not analyze Playwright operations inside a switch header",
            ));
        }
        let mut combined = BlockOutcome {
            counts: PathCounts {
                continuing: None,
                returned: None,
            },
            returned_value: ReturnValue::None,
        };
        for start in 0..cases.len() {
            let mut branch_frame = frame.clone();
            let mut branch_o = BlockOutcome::empty();
            for case in &cases[start..] {
                let step = self.run_block(&mut branch_frame, &case.body)?;
                branch_o = branch_o.then(step);
                if !case.falls_through || branch_o.counts.continuing.is_none() {
                    break;
                }
            }
            combined = combined.join(branch_o);
        }
        if !has_default {
            combined = combined.join(BlockOutcome::empty());
        }
        Ok(combined)
    }

    fn eval_try(
        &mut self,
        frame: &NavFrame<'a>,
        block: &[Statement],
        handler: Option<&[Statement]>,
        finalizer: Option<&[Statement]>,
    ) -> Result<BlockOutcome<'a>, (u32, &'static str)> {
        let try_o = self.run_block(&mut frame.clone(), block)?;
        let tc = if let Some(handler) = handler {
            let try_max = try_o.counts.max_any();
            let catch_o = self.run_block(&mut frame.clone(), handler)?;
            let shifted = BlockOutcome {
                counts: PathCounts {
                    continuing: catch_o.counts.continuing.map(|c| try_max.add(c)),
                    returned: catch_o.counts.returned.map(|r| try_max.add(r)),
                },
                returned_value: catch_o.returned_value,
            };
            try_o.join(shifted)
        } else {
            try_o
        };
        let Some(finalizer) = finalizer else {
            return Ok(tc);
        };
        let fin_o = self.run_block(&mut frame.clone(), finalizer)?;
        Ok(tc.with_finally(fin_o))
    }
}
