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
            let mut require_all_targets = false;
            let mut forwarded_parameter = false;
            let value = flow
                .invocation_argument_with(
                    &outer.file,
                    call,
                    *argument,
                    |flow, position, expression| {
                        if let Some((_, members)) =
                            table.filter(|(argument, _)| *argument == position)
                        {
                            require_all_targets = true;
                            return FlowValue::Choice(
                                members
                                    .iter()
                                    .map(|member| flow.value(&outer.file, member))
                                    .collect(),
                            );
                        }
                        forwarded_parameter =
                            invocation_argument::direct_parameter(&index, expression).is_some();
                        flow.value(&outer.file, expression)
                    },
                )
                .unwrap_or(FlowValue::Unknown);
            // Defer forwarded parameters to a known canonical proof through the
            // caller, including the native-callback worklist when it refines the site.
            if forwarded_parameter
                && matches!(value, FlowValue::Unknown)
                && (!inner.has_unknown_target()
                    || builtin_projections.contains(&(
                        inner.file.as_path(),
                        inner.offset,
                        inner.source_callee.as_str(),
                    )))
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
            pass.assertion_sites
                .forwarded
                .entry(outer.file.clone())
                .or_default()
                .entry(outer.offset)
                .or_default()
                .push(ForwardedAssertionSite {
                    site,
                    require_all_targets,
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
    let parameter = invocation_argument::direct_parameter(&index, &call.callee)?;
    (!call.bound && parameter.name == site.source_callee).then_some(parameter.index)
}

fn value_call<'a>(site: &ResolvedCallSite, index: &'a CallableFileIndex) -> Option<&'a ValueCall> {
    let key = index
        .values
        .sites
        .get(&site.offset)?
        .get(&site.source_callee)?;
    index.values.calls.get(key)
}
