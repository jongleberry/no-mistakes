use super::{ResolvedCallSite, ResolvedCallTarget, TsFactLookup, CallableResolutionIndexes, ValueParameter, InvocationKind, invocation_argument, TsFileFacts, CallableFileIndex, ValueCall, GraphEdgeBuildInputs, AssertionMember, Edge, EdgeKind, NodeId, ValueFlowResolution, FlowValue, AssertionCallSites, ParameterCalls, fx_map, ForwardedAssertionSite, ValueExpression};

pub(super) fn unknown_projection(site: &ResolvedCallSite) -> ResolvedCallSite {
    let mut site = site.clone();
    site.target = ResolvedCallTarget::Unknown;
    site.target_node = None;
    site.alternatives.clear();
    site.returned_from.clear();
    site.typed_from.clear();
    site.returned_member_from.clear();
    site
}

pub(in super::super) fn invoked_parameter(
    site: &ResolvedCallSite,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
) -> Option<ValueParameter> {
    if site.invocation != InvocationKind::Call {
        return None;
    }
    let index = indexes.file(facts, &site.file)?;
    let call = value_call(site, &index)?;
    let parameter = invocation_argument::direct_parameter(&index, &call.callee)?;
    if call.bound
        || parameter.name != site.source_callee
        || (index.values.generator_callables.contains(&parameter.owner)
            && !site.in_conditional_parameters(facts.get_ts_facts(&site.file)?))
    {
        return None;
    }
    let facts = facts.get_ts_facts(&site.file)?;
    site.is_reachable(facts).then(|| parameter.clone())
}

pub(in super::super) fn assertion_execution_site(site: &ResolvedCallSite, facts: &TsFileFacts) -> bool {
    site.is_reachable(facts) && !site.in_conditional_parameters(facts)
        && site.caller_id.is_none_or(|owner| !facts.value_flow.generator_callables.contains(&owner))
}

pub(super) fn value_call<'a>(
    site: &ResolvedCallSite,
    index: &'a CallableFileIndex,
) -> Option<&'a ValueCall> {
    let key = index
        .values
        .sites
        .get(&site.offset)?
        .get(&site.source_callee)?;
    index.values.calls.get(key).map(std::sync::Arc::as_ref)
}

pub(super) fn record_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    incoming: &ResolvedCallSite,
    (callback, members): (&ResolvedCallSite, Option<&[AssertionMember]>),
    edges: &mut Vec<Edge>,
) {
    // Attribute the relationship to the caller that supplied the callback.
    // The shared helper does not independently prove that target.
    let ordinary_targets = members
        .is_none()
        .then_some(callback)
        .into_iter()
        .flat_map(ResolvedCallSite::target_nodes);
    // Resolve each table member independently so an unknown member's
    // fallback cannot become an assertion-owner edge.
    let table_targets = members
        .into_iter()
        .flatten()
        .zip(&callback.alternatives)
        .filter(|(_, member)| !member.has_unknown_target())
        .flat_map(|(proof, member)| {
            member
                .target_nodes()
                .chain(proof.projections.iter().flat_map(|projection| projection.site.target_nodes()))
        });
    let targets = ordinary_targets.chain(table_targets);
    edges.extend(targets.filter(|target| !is_generator_target(target, facts)).map(|target| {
        (
            incoming.source_node(&inputs.interner),
            target.clone(),
            EdgeKind::AssertionOwner,
        )
    }));
}

pub(in super::super) fn is_generator_target(node: &NodeId, facts: &dyn TsFactLookup) -> bool {
    matches!(node, NodeId::Symbol { file, callable_id: Some(id), .. }
        if facts.get_ts_facts(file).is_some_and(|file| file.value_flow.generator_callables.contains(id)))
}

pub(super) fn defaults_for_call(
    flow: &mut ValueFlowResolution<'_, '_>,
    file: &std::path::Path,
    call: &ValueCall,
    slots: &std::collections::BTreeSet<usize>,
) -> Vec<(usize, bool)> {
    let mut defaults = Vec::new();
    let caller = flow.facts.get_ts_facts(file);
    for &slot in slots {
        let value = flow.invocation_argument_with(file, call, slot, |_, _, position, bound_literal, arg| {
            if bound_literal || position.is_some_and(|slot| invocation_argument::defined_literal(caller, call, slot)) {
                return FlowValue::Uncallable;
            }
            match selects_default(arg) {
                Some(true) => FlowValue::Undefined,
                Some(false) => FlowValue::Uncallable,
                None => FlowValue::Unknown,
            }
        });
        match value {
            None | Some(FlowValue::Undefined) => defaults.push((slot, true)),
            Some(FlowValue::Uncallable) => defaults.push((slot, false)),
            _ => {}
        }
    }
    defaults
}

pub(super) fn parameter_calls<'a>(
    sites: &'a [ResolvedCallSite],
    assertions: &mut AssertionCallSites,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
) -> ParameterCalls<'a> {
    let mut calls: ParameterCalls<'_> = fx_map();
    for site in sites {
        let Some(owner) = site.caller_id else { continue };
        if let Some(parameter) = invoked_parameter(site, facts, indexes) {
            assertions.parameter_invocations.entry(site.file.clone()).or_default().insert(
                site.offset,
                ForwardedAssertionSite {
                    site: unknown_projection(site),
                    table_members: None,
                    failed_sources: Default::default(),
                    canonical_parameter: None,
                },
            );
            calls.entry((site.file.clone(), owner)).or_default().callbacks.push((site, parameter));
        }
    }
    // Include synthetic accessor and built-in callback occurrences as well
    // as direct calls, even when no callback parameter is involved.
    for site in sites.iter().chain(&assertions.sites) {
        let Some(owner) = site.caller_id else { continue };
        let Some(file) = facts.get_ts_facts(&site.file) else { continue };
        let Some(initializers) = file.value_flow.initializers.get(&owner) else { continue };
        if let Some(init) = initializers.iter().find(|init| init.span.contains(&site.offset)) {
            if site.is_reachable(file) {
                calls.entry((site.file.clone(), owner)).or_default().slots.insert(init.slot);
            }
        }
    }
    calls
}

pub(super) fn selects_default(value: &ValueExpression) -> Option<bool> {
    match value {
        ValueExpression::Undefined => Some(true),
        ValueExpression::Scalar(_) | ValueExpression::Null | ValueExpression::Callable(_)
        | ValueExpression::Array(_) | ValueExpression::Object(..)
        | ValueExpression::OpenObject(..) => Some(false),
        _ => None,
    }
}
