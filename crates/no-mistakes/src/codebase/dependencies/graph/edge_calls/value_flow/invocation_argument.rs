use super::*;

impl ValueFlowResolution<'_, '_> {
    pub(super) fn invocation_argument(
        &mut self,
        caller: &std::path::Path,
        call: &ValueCall,
        index: usize,
    ) -> Option<FlowValue> {
        self.invocation_argument_with(caller, call, index, |flow, file, _, argument| {
            flow.value(file, argument)
        })
    }

    pub(super) fn invocation_argument_with(
        &mut self,
        caller: &std::path::Path,
        call: &ValueCall,
        index: usize,
        evaluate: impl FnOnce(&mut Self, &std::path::Path, Option<usize>, &ValueExpression) -> FlowValue,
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
        let index = if let FlowValue::Bound { arguments, .. } = &callee {
            match bound_argument(arguments, index) {
                BoundArgument::Known(file, argument) => {
                    return Some(evaluate(self, file, None, argument));
                }
                BoundArgument::Unknown => return Some(FlowValue::Unknown),
                BoundArgument::Written(index) => index,
            }
        } else {
            index
        };
        if call.spread_at.is_some_and(|spread| index >= spread) {
            return Some(FlowValue::Unknown);
        }
        call.arguments
            .get(index)
            .map(|argument| evaluate(self, caller, Some(index), argument))
    }
}

pub(super) enum BoundArgument<'a> {
    Known(&'a std::path::Path, &'a ValueExpression),
    Unknown,
    Written(usize),
}

pub(super) fn bound_argument(arguments: &[BoundArguments], mut index: usize) -> BoundArgument<'_> {
    for bound in arguments {
        if bound.spread_at.is_some_and(|spread| index >= spread) {
            return BoundArgument::Unknown;
        }
        if let Some(argument) = bound.arguments.get(index) {
            return BoundArgument::Known(&bound.file, argument);
        }
        index -= bound.arguments.len();
    }
    BoundArgument::Written(index)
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

// A bound argument can belong to a different lexical frame than its invocation.
pub(super) fn invocation_parameter(
    index: &CallableFileIndex,
    (argument_file, caller_file): (&std::path::Path, &std::path::Path),
    context: Option<CallableId>,
    expression: &ValueExpression,
) -> Option<usize> {
    (argument_file == caller_file)
        .then(|| direct_parameter(index, expression))
        .flatten()
        .filter(|parameter| Some(parameter.owner) == context)
        .map(|parameter| parameter.index)
}
