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
        let callee = self.value(caller, &call.callee);
        self.default_origins = origins;
        // The ordinary graph may know the callable without the argument layout
        // of a factory result. Keep that uncertainty distinct from omission.
        if self.cache.ownership_callbacks && self.opaque_argument_layout(caller, &callee) {
            return Some(FlowValue::Unknown);
        }
        let index = {
            match bound_argument(&callee, index) {
                BoundArgument::Known(file, argument) => {
                    return Some(evaluate(self, file, None, argument));
                }
                BoundArgument::Unknown => return Some(FlowValue::Unknown),
                BoundArgument::Written(index) => index,
            }
        };
        if call.spread_at.is_some_and(|spread| index >= spread) {
            return Some(FlowValue::Unknown);
        }
        call.arguments
            .get(index)
            .map(|argument| evaluate(self, caller, Some(index), argument))
    }

    fn opaque_argument_layout(&self, caller: &std::path::Path, callee: &FlowValue) -> bool {
        match callee.executor() {
            FlowValue::Unknown | FlowValue::Choice(_) => true,
            FlowValue::Target(ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                repository_target: None,
                ..
            }) => self.resolver.resolve(specifier, caller)
                .and_then(|file| self.inputs.graph_files.visible_path(&file))
                .is_some_and(|file| {
                    // The export identity still supports assertion selectors.
                    // Only the layout of the unresolved exported value is opaque.
                    matches!(
                        resolve_exported_callable(
                            self.inputs, self.facts, self.resolver, file, export_path,
                            self.indexes, &mut ExportResolutionTrace::default(),
                        ),
                        ExportedCallableResolution::Value(..)
                    )
                }),
            _ => false,
        }
    }
}

pub(super) enum BoundArgument<'a> {
    Known(&'a std::path::Path, &'a ValueExpression),
    Unknown,
    Written(usize),
}

pub(super) fn bound_argument(value: &FlowValue, index: usize) -> BoundArgument<'_> {
    let (target, arguments) = match value.executor() {
        FlowValue::Returned { executor, .. } => {
            // Ordinary call resolution can recover the callable without its binds.
            return match executor.executor() {
                FlowValue::Unknown | FlowValue::Choice(_) => BoundArgument::Unknown,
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
