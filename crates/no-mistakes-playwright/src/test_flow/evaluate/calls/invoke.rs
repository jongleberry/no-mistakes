use super::{
    carries_fixture, expect_value, fallback_result, has_callback_effect, has_unproven_closure,
    is_tracked, unknown, Effects, Frame, Modules, Runtime, Value, OPAQUE_SPREAD,
};

impl<'a> Frame<'a> {
    pub(in crate::test_flow::evaluate) fn call(
        &self,
        callee: &Value,
        args: &[Value],
        invocation: (bool, Option<&crate::test_flow::NavigationCall>),
        line: Option<u32>,
        modules: &dyn Modules<'a>,
        effects: &mut Effects,
    ) -> Result<Runtime<'a>, &'static str> {
        let (awaited, declared) = invocation;
        let Value::Member(owner, method) = callee else {
            let target = self.value(callee, line, modules, effects)?;
            let expanded = self.expand_args(args, awaited, line, modules, effects)?;
            let args = &expanded.evaluated;
            return match target {
                Runtime::Closure(closure) => {
                    if self.depth == 0 {
                        if args.iter().any(carries_fixture) {
                            return self.call_closure(closure, expanded, line, modules, effects);
                        }
                        unknown(args)?;
                        return fallback_result(
                            &Runtime::Callback(closure.kind),
                            args,
                            (awaited, line),
                            &self.helper,
                            effects,
                        );
                    }
                    if !awaited {
                        return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
                    }
                    self.call_closure(closure, expanded, line, modules, effects)
                }
                Runtime::Expect => {
                    if expanded.opaque_spread {
                        return Err(OPAQUE_SPREAD);
                    }
                    if args.iter().any(has_unproven_closure) {
                        return Err(crate::test_flow::evaluate::handles::INLINE_CALLBACK);
                    }
                    Ok(expect_value(args.first()))
                }
                Runtime::OpaqueFixture => {
                    unknown(args)?;
                    if awaited {
                        effects.note_opaque_call(line, self.helper.as_ref());
                    }
                    Ok(Runtime::OpaqueFixture)
                }
                _ if args.iter().any(carries_fixture) => {
                    if let Some(call) = declared {
                        effects.try_navigation(call, &Runtime::Other, &expanded, line, |trial| {
                            self.call_function(callee, expanded.clone(), line, modules, trial)
                        })
                    } else {
                        self.call_function(callee, expanded, line, modules, effects)
                    }
                }
                _ => {
                    unknown(args)?;
                    fallback_result(&target, args, (awaited, line), &self.helper, effects)
                }
            };
        };
        let receiver = self.value(owner, line, modules, effects)?;
        let mut expanded = self.expand_args(args, false, line, modules, effects)?;
        expanded.member(&receiver, method, awaited, has_callback_effect)?;
        if expanded.opaque_spread && is_tracked(&receiver) {
            return Err(OPAQUE_SPREAD);
        }
        let dispatch = |trial: &mut Effects| {
            self.call_member(
                receiver.clone(),
                method,
                (&expanded.evaluated, awaited),
                line,
                modules,
                trial,
            )
        };
        match declared {
            Some(call) => effects.try_navigation(call, &receiver, &expanded, line, dispatch),
            _ => dispatch(effects),
        }
    }
}
