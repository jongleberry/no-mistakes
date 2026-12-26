use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::evaluate::helpers;
use crate::test_flow::{BindingTarget, Statement, Value};

mod branches;

pub(super) enum RunFlow<'a> {
    Continue,
    MayReturn(u32),
    Return(Runtime<'a>),
    Throw,
}

impl<'a> Frame<'a> {
    pub(super) fn run_flow(
        &mut self,
        statements: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<RunFlow<'a>, (u32, &'static str)> {
        for (index, statement) in statements.iter().enumerate() {
            match self.run_statement(statement, modules, effects)? {
                RunFlow::Continue => {}
                RunFlow::Return(value) => return Ok(RunFlow::Return(value)),
                RunFlow::Throw => return Ok(RunFlow::Throw),
                RunFlow::MayReturn(ret_line) => {
                    let rest = &statements[index + 1..];
                    if rest.is_empty() {
                        return Ok(RunFlow::MayReturn(ret_line));
                    }
                    let tail = self.run_branches(
                        ret_line,
                        [rest],
                        modules,
                        effects,
                        (
                            "could not follow a navigation or assertion after a conditional return",
                            "could not establish whether a user action after a conditional return runs",
                        ),
                    )?;
                    return Ok(match tail {
                        RunFlow::Continue | RunFlow::Throw => RunFlow::MayReturn(ret_line),
                        exit => exit,
                    });
                }
            }
        }
        Ok(RunFlow::Continue)
    }

    fn run_statement(
        &mut self,
        statement: &Statement,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<RunFlow<'a>, (u32, &'static str)> {
        match statement {
            Statement::Bind(target, line, value) => {
                let line = self.call_line.unwrap_or(*line);
                let result = self
                    .eval_binding(target, value, line, modules, effects)
                    .map_err(|reason| (line, reason))?;
                helpers::bind_target(&mut self.bindings, target, result)
                    .map_err(|reason| (line, reason))?;
                Ok(RunFlow::Continue)
            }
            Statement::Call(line, value) => {
                let line = self.call_line.unwrap_or(*line);
                self.discard(value, Some(line), modules, effects)
                    .map_err(|reason| (line, reason))?;
                Ok(RunFlow::Continue)
            }
            Statement::Return(line, value) => {
                let line = self.call_line.unwrap_or(*line);
                let result = self
                    .value(value, Some(line), modules, effects)
                    .map_err(|reason| (line, reason))?;
                self.check_test_return(&result).map_err(|r| (line, r))?;
                Ok(RunFlow::Return(result))
            }
            Statement::ReturnVoid => Ok(RunFlow::Return(Runtime::Other)),
            Statement::Throw(line, value) => {
                let line = self.call_line.unwrap_or(*line);
                let val = self
                    .value(value, Some(line), modules, effects)
                    .map_err(|reason| (line, reason))?;
                super::super::calls::check_thrown(&val).map_err(|reason| (line, reason))?;
                Ok(RunFlow::Throw)
            }
            Statement::Try {
                line,
                block,
                handler,
                finalizer,
            } => {
                let line = self.call_line.unwrap_or(*line);
                self.run_try(
                    line,
                    block,
                    handler.as_deref(),
                    finalizer.as_deref(),
                    modules,
                    effects,
                )
            }
            Statement::Loop {
                line,
                header,
                source,
                binding,
                body,
                non_empty,
            } => {
                let line = self.call_line.unwrap_or(*line);
                self.run_loop(
                    line,
                    (header, source, binding.as_ref()),
                    body,
                    *non_empty,
                    modules,
                    effects,
                )
            }
            Statement::If {
                line,
                condition,
                consequent,
                alternate,
            } => {
                let line = self.call_line.unwrap_or(*line);
                if self.references_fixture_op(condition) {
                    return Err((
                        line,
                        "could not analyze Playwright operations inside a branch condition",
                    ));
                }
                let branches = [Some(consequent.as_slice()), alternate.as_deref()];
                self.run_branches(
                    line,
                    branches.into_iter().flatten(),
                    modules,
                    effects,
                    (
                        "could not follow a navigation or assertion inside a branch",
                        "could not establish whether a user action inside a branch runs",
                    ),
                )
            }
            Statement::Switch {
                line,
                discriminant,
                cases,
                ..
            } => {
                let line = self.call_line.unwrap_or(*line);
                if self.references_fixture_op(discriminant)
                    || cases
                        .iter()
                        .any(|case| self.references_fixture_op(&case.test))
                {
                    return Err((
                        line,
                        "could not analyze Playwright operations inside a switch header",
                    ));
                }
                self.run_branches(
                    line,
                    cases.iter().map(|case| case.body.as_slice()),
                    modules,
                    effects,
                    (
                        "could not follow a navigation or assertion inside a switch",
                        "could not establish whether a user action inside a switch runs",
                    ),
                )
            }
        }
    }

    pub(in crate::test_flow::evaluate) fn eval_binding(
        &self,
        target: &BindingTarget,
        value: &Value,
        line: u32,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let result = self.value(value, Some(line), modules, effects)?;
        if let (BindingTarget::Object(_), Value::Container(container)) = (target, value) {
            if let Some(properties) = &container.record {
                return helpers::eval_record(properties, result, &mut |field| {
                    self.value(field, Some(line), modules, effects)
                });
            }
        }
        Ok(result)
    }
}
