use crate::codebase::dependencies::graph::DefaultRun;

include!("correlated_defaults.rs");

fn target_executes_default(
    flow: &mut ValueFlowResolution<'_, '_>,
    index: &CallableFileIndex,
    site: &ResolvedCallSite,
    call: &ValueCall,
    callee: &FlowValue,
    target: (&std::path::Path, CallableId),
    (slot, path): (usize, &[(String, Option<ValueExpression>)]),
) -> DefaultRun {
    if supplied_on_target_branch(flow, index, site, call, callee, target, (slot, path)) {
        return DefaultRun::Skipped;
    }
    let mut layouts = Vec::new();
    target_bound_arguments(callee, target, slot, flow.indexes, flow.facts, &mut layouts);
    if !layouts.is_empty() {
        // A proven layout wins even if another bind has an opaque spread.
        return layouts
            .iter()
            .map(|layout| layout_executes_default(flow, &site.file, target.0, call, layout, path))
            .max()
            .unwrap_or(DefaultRun::Skipped);
    }
    DefaultRun::from(
        !path.is_empty()
            || (matches!(callee.executor(), FlowValue::Unknown)
                && target.0 == site.file.as_path()
                && direct_method_default(index, site, call, target.1, slot)),
    )
}

fn layout_executes_default(
    flow: &mut ValueFlowResolution<'_, '_>,
    caller: &std::path::Path,
    target_file: &std::path::Path,
    call: &ValueCall,
    layout: &BoundArgument<'_>,
    path: &[(String, Option<ValueExpression>)],
) -> DefaultRun {
    let argument = match *layout {
        BoundArgument::Known(_, _, true) if path.is_empty() => return DefaultRun::Skipped,
        BoundArgument::Unknown => return DefaultRun::Possible,
        BoundArgument::Known(file, argument, _) => Some(flow.value(file, argument)),
        BoundArgument::Written(slot) => {
            written_argument(Some(call), slot, |argument| flow.value(caller, argument))
        }
    };
    DefaultRun::from(value_executes_default(
        flow,
        target_file,
        argument.unwrap_or(FlowValue::Undefined),
        !path.is_empty(),
        path,
    ))
}

fn value_executes_default(
    flow: &mut ValueFlowResolution<'_, '_>,
    target_file: &std::path::Path,
    mut value: FlowValue,
    binding: bool,
    path: &[(String, Option<ValueExpression>)],
) -> bool {
    let value = loop {
        value = match value {
            FlowValue::Choice(values) => {
                return values
                    .into_iter()
                    .any(|branch| value_executes_default(flow, target_file, branch, binding, path));
            }
            FlowValue::Unknown => return binding,
            FlowValue::Returned { executor: inner, .. }
            | FlowValue::Possible(inner)
            | FlowValue::Provenance {
                executor: inner, ..
            }
            | FlowValue::TypedObject {
                executor: inner, ..
            } => *inner,
            other => break other,
        };
    };
    let Some(((key, fallback), rest)) = path.split_first() else {
        return value.is_undefined();
    };
    let next = match (value.is_undefined(), fallback) {
        (true, Some(expr)) => flow.value(target_file, expr),
        (true, None) => return false,
        (false, _) => value,
    };
    if rest.is_empty() && matches!(&next, FlowValue::Object { fields, .. }
        if matches!(fields.get(key), Some(ValueExpression::Scalar(_)))) {
        return false;
    }
    let member = flow.member(next, key);
    value_executes_default(flow, target_file, member, binding, rest)
}

fn target_bound_arguments<'a>(
    value: &'a FlowValue,
    target: (&std::path::Path, CallableId),
    slot: usize,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
    out: &mut Vec<BoundArgument<'a>>,
) {
    match value {
        FlowValue::Provenance { executor, .. }
        | FlowValue::TypedObject { executor, .. }
        | FlowValue::Possible(executor)
        | FlowValue::Returned { executor, .. } => {
            target_bound_arguments(executor, target, slot, indexes, facts, out);
        }
        FlowValue::Choice(values) => {
            for branch in values {
                target_bound_arguments(branch, target, slot, indexes, facts, out);
            }
        }
        FlowValue::Bound {
            target: inner,
            arguments,
        } => {
            let mut inner_layouts = Vec::new();
            target_bound_arguments(inner, target, slot, indexes, facts, &mut inner_layouts);
            for layout in inner_layouts {
                out.push(apply_bound_prefix(layout, arguments));
            }
        }
        _ if matches_target(value, target, indexes, facts) => {
            out.push(BoundArgument::Written(slot));
        }
        _ => {}
    }
}

fn apply_bound_prefix<'a>(
    layout: BoundArgument<'a>,
    arguments: &'a [BoundArguments],
) -> BoundArgument<'a> {
    let BoundArgument::Written(mut remaining) = layout else {
        return layout;
    };
    for bound in arguments {
        let BoundArguments::Known {
            file,
            arguments,
            spread_at,
            defined_literals,
        } = bound
        else {
            return BoundArgument::Unknown;
        };
        if spread_at.is_some_and(|spread| remaining >= spread) {
            return BoundArgument::Unknown;
        }
        if let Some(argument) = arguments.get(remaining) {
            return BoundArgument::Known(file, argument, defined_literals.contains(&remaining));
        }
        remaining -= arguments.len();
    }
    BoundArgument::Written(remaining)
}

fn matches_target(
    value: &FlowValue,
    target: (&std::path::Path, CallableId),
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
) -> bool {
    match value {
        FlowValue::Callable { file, id, .. } => (file.as_path(), *id) == target,
        FlowValue::Target(ResolvedCallTarget::ModuleExport {
            repository_target: Some((file, scope)),
            callable_id,
            ..
        }) => callable_id.map_or_else(
            || {
                file.as_path() == target.0
                    && indexes
                        .file(facts, file)
                        .and_then(|index| index.unique_scope_id(scope))
                        == Some(target.1)
            },
            |id| (file.as_path(), id) == target,
        ),
        FlowValue::Target(ResolvedCallTarget::RepositoryFunction { file, scope }) => {
            file.as_path() == target.0
                && indexes
                    .file(facts, file)
                    .and_then(|index| index.unique_scope_id(scope))
                    == Some(target.1)
        }
        _ => false,
    }
}

#[cfg(test)]
#[path = "target_defaults_tests.rs"]
mod tests;
