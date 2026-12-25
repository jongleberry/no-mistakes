use super::{Effects, Frame, Modules, Runtime};
use crate::test_flow::evaluate::helpers;
use crate::test_flow::{BindingTarget, Statement, Value};

mod branches;

pub(super) enum RunFlow<'a> {
    Continue,
    Return(Runtime<'a>),
}

impl<'a> Frame<'a> {
    pub(super) fn run_flow(
        &mut self,
        statements: &[Statement],
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<RunFlow<'a>, (u32, &'static str)> {
        for statement in statements {
            match statement {
                Statement::Bind(target, line, value) => {
                    let line = self.call_line.unwrap_or(*line);
                    let result = self
                        .eval_binding(target, value, line, modules, effects)
                        .map_err(|reason| (line, reason))?;
                    helpers::bind_target(&mut self.bindings, target, result)
                        .map_err(|reason| (line, reason))?;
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
                    return Ok(RunFlow::Return(result));
                }
                Statement::ReturnVoid => return Ok(RunFlow::Return(Runtime::Other)),
                Statement::Throw(line, value) => {
                    let line = self.call_line.unwrap_or(*line);
                    self.value(value, Some(line), modules, effects)
                        .map_err(|reason| (line, reason))?;
                    return Ok(RunFlow::Return(Runtime::Other));
                }
                Statement::Try {
                    line,
                    block,
                    handler,
                    finalizer,
                } => {
                    let line = self.call_line.unwrap_or(*line);
                    if let RunFlow::Return(value) = self.run_try(
                        line,
                        block,
                        handler.as_deref(),
                        finalizer.as_deref(),
                        modules,
                        effects,
                    )? {
                        return Ok(RunFlow::Return(value));
                    }
                }
                Statement::Loop {
                    line,
                    header,
                    source,
                    body,
                    non_empty,
                } => {
                    let line = self.call_line.unwrap_or(*line);
                    self.run_loop(line, (header, source), body, *non_empty, modules, effects)?;
                }
                Statement::If {
                    line,
                    condition,
                    consequent,
                    alternate,
                } => {
                    let line = self.call_line.unwrap_or(*line);
                    if self.references_fixture(condition) {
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
                    )?;
                }
                Statement::Switch {
                    line,
                    discriminant,
                    cases,
                    ..
                } => {
                    let line = self.call_line.unwrap_or(*line);
                    if self.references_fixture(discriminant)
                        || cases.iter().any(|case| self.references_fixture(&case.test))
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
                    )?;
                }
            }
        }
        Ok(RunFlow::Continue)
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
