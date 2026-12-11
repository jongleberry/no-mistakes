use super::*;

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
) -> Option<(ValueParameter, bool)> {
    if site.invocation != InvocationKind::Call {
        return None;
    }
    let index = indexes.file(facts, &site.file)?;
    let call = value_call(site, &index)?;
    let parameter = invocation_argument::direct_parameter(&index, &call.callee)?;
    if call.bound
        || parameter.name != site.source_callee
        || index.values.generator_callables.contains(&parameter.owner)
    {
        return None;
    }
    let facts = facts.get_ts_facts(&site.file)?;
    let in_body = !site.in_conditional_parameters(facts);
    site.is_reachable(facts).then(|| (parameter.clone(), in_body))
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
    index.values.calls.get(key)
}

pub(super) fn record_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    incoming: &ResolvedCallSite,
    (callback, members): (&ResolvedCallSite, Option<&[Vec<ForwardedAssertionSite>]>),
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
        .flat_map(|(projections, member)| {
            member
                .target_nodes()
                .chain(projections.iter().flat_map(|projection| projection.site.target_nodes()))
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
