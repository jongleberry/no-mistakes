use super::*;
use std::path::PathBuf;

type ParameterCalls<'a> = FxHashMap<(PathBuf, CallableId), Vec<(&'a ResolvedCallSite, usize)>>;

pub(in super::super::super) fn project_forwarded_callbacks(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    pass: &mut CallPass,
) {
    let mut parameter_calls: ParameterCalls<'_> = fx_map();
    for site in &pass.sites {
        if let Some(index) = invoked_parameter(site, facts, indexes) {
            if let Some(owner) = site.caller_id {
                parameter_calls
                    .entry((site.file.clone(), owner))
                    .or_default()
                    .push((site, index));
            }
        }
    }
    if parameter_calls.is_empty() {
        return;
    }
    let builtin_projections: FxHashSet<_> = pass
        .assertion_sites
        .sites
        .iter()
        .filter(|site| site.invocation == InvocationKind::Call && !site.has_unknown_target())
        .map(|site| {
            (
                site.file.as_path(),
                site.offset,
                site.source_callee.as_str(),
            )
        })
        .collect();
    let cache = ParameterCache::for_callback_ownership();
    let phases = execution_phases::ModuleWriterPhases::default();
    let incoming = ParameterInputs::default();
    let mut flow = ValueFlowResolution::new(
        inputs,
        facts,
        resolver,
        indexes,
        ValueInputs {
            module_writer_phases: &phases,
            cache: &cache,
            incoming: &incoming,
            supers: &pass.super_constructors,
            replacements: None,
        },
        false,
    );

    for outer in pass
        .sites
        .iter()
        .filter(|site| site.invocation == InvocationKind::Call)
    {
        let Some(NodeId::Symbol {
            file,
            callable_id: Some(owner),
            ..
        }) = &outer.target_node
        else {
            continue;
        };
        let Some(calls) = parameter_calls.get(&(file.to_path_buf(), *owner)) else {
            continue;
        };
        let Some(index) = indexes.file(facts, &outer.file) else {
            continue;
        };
        let Some(call) = value_call(outer, &index) else {
            continue;
        };
        let table = facts
            .get_ts_facts(&outer.file)
            .and_then(|file| file.value_flow.for_of.runner_dispatches.get(&outer.offset));
        for (inner, argument) in calls {
            let members = table.filter(|(position, _)| position == argument);
            let value = match members {
                Some((_, members)) => FlowValue::Choice(
                    members
                        .iter()
                        .map(|member| flow.value(&outer.file, member))
                        .collect(),
                ),
                None => flow
                    .invocation_argument(&outer.file, call, *argument)
                    .unwrap_or(FlowValue::Unknown),
            };
            // The native-callback worklist already specializes downstream parameter
            // calls using the native invocation's supplied arguments.
            if members.is_none()
                && matches!(value, FlowValue::Unknown)
                && builtin_projections.contains(&(
                    inner.file.as_path(),
                    inner.offset,
                    inner.source_callee.as_str(),
                ))
            {
                continue;
            }
            let mut site = (*inner).clone();
            site.target = ResolvedCallTarget::Unknown;
            site.target_node = None;
            site.alternatives.clear();
            site.returned_from.clear();
            site.typed_from.clear();
            site.returned_member_from.clear();
            apply_value::apply_value(inputs, facts, indexes, &mut site, value, false);
            pass.assertion_edges
                .extend(site.target_nodes().map(|target| {
                    (
                        outer.target_node.clone().expect("helper callable"),
                        target.clone(),
                        EdgeKind::AssertionOwner,
                    )
                }));
            pass.assertion_sites.forwarded
                .entry(outer.file.clone())
                .or_default()
                .entry(outer.offset)
                .or_default()
                .push(ForwardedAssertionSite {
                    site,
                    require_all_targets: members.is_some(),
                });
        }
    }
}

fn invoked_parameter(
    site: &ResolvedCallSite,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
) -> Option<usize> {
    if site.invocation != InvocationKind::Call {
        return None;
    }
    let index = indexes.file(facts, &site.file)?;
    let call = value_call(site, &index)?;
    let ValueExpression::Named {
        name,
        scope: Some(scope),
        context,
        ..
    } = &call.callee
    else {
        return None;
    };
    if call.bound || name != &site.source_callee {
        return None;
    }
    let parameter = scoped_name(&index.values.parameters, *scope, name)?;
    (Some(parameter.owner) == *context
        && parameter.projection.is_empty()
        && parameter.default == ValueExpression::Unknown
        && parameter.invalidated_at.is_none()
        && parameter.mutation_contexts.is_empty())
    .then_some(parameter.index)
}

fn value_call<'a>(site: &ResolvedCallSite, index: &'a CallableFileIndex) -> Option<&'a ValueCall> {
    let key = index
        .values
        .sites
        .get(&site.offset)?
        .get(&site.source_callee)?;
    index.values.calls.get(key)
}
