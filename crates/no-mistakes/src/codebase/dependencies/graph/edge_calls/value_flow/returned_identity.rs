fn identity_parameter_slot(
    index: &CallableFileIndex,
    returns: &[ValueExpression],
) -> Option<usize> {
    let (first, rest) = returns.split_first()?;
    let slot = invocation_argument::direct_parameter(index, first)?.index;
    rest.iter()
        .all(|value| invocation_argument::direct_parameter(index, value).is_some_and(|parameter| parameter.index == slot))
        .then_some(slot)
}

fn generator_flow_value(
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    value: &FlowValue,
) -> bool {
    match value.executor() {
        FlowValue::Callable { file, id, .. } => indexes
            .file(facts, file)
            .is_some_and(|index| index.values.generator_callables.contains(id)),
        FlowValue::Target(ResolvedCallTarget::ModuleExport {
            repository_target: Some(file),
            callable_id: Some(id),
            ..
        }) => indexes
            .file(facts, &file.0)
            .is_some_and(|index| index.values.generator_callables.contains(id)),
        FlowValue::Bound { target, .. } => generator_flow_value(facts, indexes, target),
        FlowValue::Returned { executor, .. } => generator_flow_value(facts, indexes, executor),
        _ => false,
    }
}
