use super::{NavCount, NavFrame, NavPass, NavValue};
use crate::test_flow::evaluate::helpers::{self, ExpandedArgs};
use crate::test_flow::{BindingTarget, Value};

impl<'a> NavPass<'a, '_, '_> {
    pub(super) fn eval_args(
        &mut self,
        frame: &NavFrame<'a>,
        args: &[Value],
        line: u32,
    ) -> Result<(Vec<NavValue<'a>>, NavCount), &'static str> {
        let mut out = Vec::with_capacity(args.len());
        let mut total = NavCount::Exact(0);
        for arg in args {
            if let Value::Callback(refs, usage, definition) = arg {
                let (value, _) = self
                    .eval_callback(frame, refs, *usage, definition.as_ref())
                    .unwrap_or((
                        NavValue::Callback(crate::test_flow::CallbackKind::ImmediateOp),
                        NavCount::Exact(0),
                    ));
                out.push(value);
                continue;
            }
            let (val, nav) = self.eval_value(frame, arg, line)?;
            out.push(val);
            total = total.add(nav);
        }
        Ok((out, total))
    }

    pub(super) fn expand_args<'v>(
        &mut self,
        frame: &NavFrame<'a>,
        args: &'v [Value],
        awaited: bool,
        line: u32,
    ) -> Result<(ExpandedArgs<'v, NavValue<'a>>, NavCount), &'static str> {
        let mut evaluated = Vec::with_capacity(args.len());
        let mut sources = Vec::with_capacity(args.len());
        let mut opaque_spread = false;
        let mut total = NavCount::Exact(0);
        for arg in args {
            if let Value::Spread(inner) = arg {
                let (value, nav) = self.eval_value(frame, inner, line)?;
                total = total.add(nav);
                if let NavValue::Sequence(items) = value {
                    evaluated.extend(items.iter().cloned());
                    sources.extend(std::iter::repeat_n(None, items.len()));
                } else {
                    opaque_spread = true;
                    evaluated.push(value);
                    sources.push(None);
                }
            } else {
                let (value, nav) = self.eval_value(frame, arg, line)?;
                total = total.add(nav);
                evaluated.push(value);
                sources.push(Some(arg));
            }
        }
        if awaited && evaluated.iter().any(super::expr::has_awaited_callback) {
            return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
        }
        Ok((
            ExpandedArgs {
                evaluated,
                sources,
                opaque_spread,
                awaited,
            },
            total,
        ))
    }

    pub(super) fn eval_binding(
        &mut self,
        frame: &NavFrame<'a>,
        target: &BindingTarget,
        value: &Value,
        line: u32,
    ) -> Result<(NavValue<'a>, NavCount), &'static str> {
        if let Value::Callback(references, usage, definition) = value {
            return Ok(
                match self.eval_callback(frame, references, *usage, definition.as_ref()) {
                    Ok((NavValue::Closure(closure), nav)) if closure.unproven => (
                        NavValue::Closure(crate::test_flow::evaluate::closure::bound_closure(
                            &closure,
                        )),
                        nav,
                    ),
                    result => result.unwrap_or((
                        NavValue::Callback(crate::test_flow::CallbackKind::ImmediateOp),
                        NavCount::Exact(0),
                    )),
                },
            );
        }
        let (result, mut total) = self.eval_value(frame, value, line)?;
        if let (BindingTarget::Object(_) | BindingTarget::Name(_), Value::Container(container)) =
            (target, value)
        {
            if !super::expr::carries_fixture(&result) {
                if let Some(properties) = &container.record {
                    let record = helpers::eval_record(properties, result, &mut |field| {
                        let (val, nav) = self.eval_value(frame, field, line)?;
                        total = total.add(nav);
                        Ok(val)
                    })?;
                    if super::expr::has_unproven_closure(&record) {
                        return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
                    }
                    return Ok((record, total));
                }
            }
        }
        Ok((result, total))
    }
}

pub(super) fn is_tracked(value: &NavValue<'_>) -> bool {
    !matches!(
        value,
        NavValue::Other
            | NavValue::Boolean(_)
            | NavValue::Text(_)
            | NavValue::Number(_)
            | NavValue::Absent
            | NavValue::Registrar
            | NavValue::Callback(_)
            | NavValue::Closure(_)
            | NavValue::PendingCallback
            | NavValue::CallbackContainer(_)
            | NavValue::OpaqueFixture
    )
}

/// What a call of this body evaluates to. When its paths disagree, the error says
/// whether any of their values matters to the check.
pub(super) fn returned_value<'a>(outcome: &super::BlockOutcome<'a>) -> Result<NavValue<'a>, bool> {
    let returned = outcome.returned_value.clone();
    let effective = if outcome.counts.continuing.is_some() {
        returned.join(super::ReturnValue::Value(NavValue::Other))
    } else {
        returned
    };
    match effective {
        super::ReturnValue::Value(value) => Ok(value),
        super::ReturnValue::None => Ok(NavValue::Other),
        super::ReturnValue::Ambiguous(matters) => Err(matters),
    }
}
