use super::{ValueFlowResolution, ValueCall, FlowValue, ValueExpression, BoundArguments, CallableFileIndex, ValueParameter, scoped_name, CallableId, TsFileFacts, GraphEdgeBuildInputs, TsFactLookup, ImportResolution, CallableResolutionIndexes, CallPass, ParameterCache, execution_phases, ParameterInputs, ValueInputs, InvocationKind, NodeId, ResolvedCallSite, ResolvedCallTarget, resolve_local_call_scope};

impl ValueFlowResolution<'_, '_> {
    pub(super) fn invocation_argument(
        &mut self,
        caller: &std::path::Path,
        call: &ValueCall,
        index: usize,
    ) -> Option<FlowValue> {
        self.invocation_argument_with(caller, call, index, |flow, file, _, _, argument| {
            flow.value(file, argument)
        })
    }

    pub(super) fn invocation_argument_with(
        &mut self,
        caller: &std::path::Path,
        call: &ValueCall,
        index: usize,
        evaluate: impl FnOnce(&mut Self, &std::path::Path, Option<usize>, bool, &ValueExpression) -> FlowValue,
    ) -> Option<FlowValue> {
        let origins = self.default_origins.take();
        let target_value = self.value(caller, &call.callee);
        self.default_origins = origins;
        // The ordinary graph may know the callable without the argument layout
        // of a factory result. Keep that uncertainty distinct from omission.
        if self.cache.ownership_callbacks
            && matches!(target_value.executor(), FlowValue::Unknown | FlowValue::Choice(_))
        {
            return Some(FlowValue::Unknown);
        }
        let index = {
            match bound_argument(&target_value, index) {
                BoundArgument::Known(file, argument, literal) => {
                    return Some(evaluate(self, file, None, literal, argument));
                }
                BoundArgument::Unknown => return Some(FlowValue::Unknown),
                BoundArgument::Written(index) => index,
            }
        };
        written_argument(Some(call), index, |argument| {
            evaluate(self, caller, Some(index), false, argument)
        })
    }
}

// Only a known omission can select a parameter default.
pub(super) fn written_argument(
    call: Option<&ValueCall>,
    index: usize,
    evaluate: impl FnOnce(&ValueExpression) -> FlowValue,
) -> Option<FlowValue> {
    let Some(call) = call else {
        return Some(FlowValue::Unknown);
    };
    if call.spread_at.is_some_and(|spread| index >= spread) {
        return Some(FlowValue::Unknown);
    }
    call.arguments.get(index).map(evaluate)
}

pub(super) enum BoundArgument<'a> {
    Known(&'a std::path::Path, &'a ValueExpression, bool),
    Unknown,
    Written(usize),
}

pub(super) fn bound_argument(value: &FlowValue, index: usize) -> BoundArgument<'_> {
    let (target, arguments) = match value.executor() {
        FlowValue::Returned { executor, .. } => {
            // Ordinary call resolution can recover the callable without its binds.
            return match executor.executor() {
                FlowValue::Unknown | FlowValue::NonNullishUnknown | FlowValue::Choice(_) => {
                    BoundArgument::Unknown
                }
                _ => bound_argument(executor, index),
            };
        }
        FlowValue::Bound { target, arguments } => (target, arguments),
        _ => return BoundArgument::Written(index),
    };
    // Earlier binds supply the leading arguments, even across a factory return.
    let mut index = match bound_argument(target, index) {
        BoundArgument::Written(index) => index,
        preset => return preset,
    };
    for bound in arguments {
        let BoundArguments::Known { file, arguments, spread_at, defined_literals } = bound else {
            return BoundArgument::Unknown;
        };
        if spread_at.is_some_and(|spread| index >= spread) {
            return BoundArgument::Unknown;
        }
        if let Some(argument) = arguments.get(index) {
            return BoundArgument::Known(file, argument, defined_literals.contains(&index));
        }
        index -= arguments.len();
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

pub(super) fn defined_literal(caller: Option<&TsFileFacts>, call: &ValueCall, slot: usize) -> bool {
    caller.is_some_and(|facts| {
        facts.value_flow.callbacks.defined_literals.contains(&(call.offset, call.end, slot))
    })
}

include!("project_defaults.rs");
