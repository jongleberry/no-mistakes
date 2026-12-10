use super::*;

impl ValueFlowResolution<'_, '_> {
    pub(super) fn invocation_argument(
        &mut self,
        caller: &std::path::Path,
        call: &ValueCall,
        index: usize,
    ) -> Option<FlowValue> {
        self.invocation_argument_with(caller, call, index, |flow, _, argument| {
            flow.value(caller, argument)
        })
    }

    pub(super) fn invocation_argument_with(
        &mut self,
        caller: &std::path::Path,
        call: &ValueCall,
        mut index: usize,
        evaluate: impl FnOnce(&mut Self, usize, &ValueExpression) -> FlowValue,
    ) -> Option<FlowValue> {
        let origins = self.default_origins.take();
        let mut callee = self.value(caller, &call.callee);
        self.default_origins = origins;
        loop {
            callee = match callee {
                FlowValue::Possible(executor)
                | FlowValue::Returned { executor, .. }
                | FlowValue::Provenance { executor, .. } => *executor,
                other => {
                    callee = other;
                    break;
                }
            };
        }
        if let FlowValue::Bound { arguments, .. } = callee {
            for bound in arguments {
                if bound.spread_at.is_some_and(|spread| index >= spread) {
                    return Some(FlowValue::Unknown);
                }
                if let Some(argument) = bound.arguments.get(index) {
                    return Some(self.value(&bound.file, argument));
                }
                index -= bound.arguments.len();
            }
        }
        if call.spread_at.is_some_and(|spread| index >= spread) {
            return Some(FlowValue::Unknown);
        }
        call.arguments
            .get(index)
            .map(|argument| evaluate(self, index, argument))
    }
}

// Only an unchanged, directly named parameter can use the ordinary incoming proof.
pub(super) fn direct_parameter<'a>(
    file: &'a CallableFileIndex,
    expression: &ValueExpression,
) -> Option<&'a ValueParameter> {
    let ValueExpression::Named {
        name,
        scope: Some(scope),
        context,
        ..
    } = expression
    else {
        return None;
    };
    let parameter = scoped_name(&file.values.parameters, *scope, name)?;
    (Some(parameter.owner) == *context
        && parameter.projection.is_empty()
        && parameter.default == ValueExpression::Unknown
        && parameter.invalidated_at.is_none()
        && parameter.mutation_contexts.is_empty())
    .then_some(parameter)
}
