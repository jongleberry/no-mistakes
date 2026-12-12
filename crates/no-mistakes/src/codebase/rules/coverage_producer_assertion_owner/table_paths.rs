use super::*;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;

pub(super) fn producer_scope(
    graph: &DepGraph,
    producers: &[NodeId],
    contracts: &[&ownership::Contract],
) -> Result<FxHashSet<NodeId>> {
    let mut scope: FxHashSet<_> = producers.iter().cloned().collect();
    let mut pending = producers.to_vec();
    let mut contract_edges: FxHashMap<NodeId, Vec<NodeId>> = FxHashMap::default();
    for contract in contracts {
        contract_edges
            .entry(contract.from.clone())
            .or_default()
            .push(contract.to.clone());
    }
    while let Some(target) = pending.pop() {
        crate::invocation::check_timeout()?;
        for (dependency, kind) in graph.dependencies_of_node(&target).into_iter().flatten() {
            if matches!(kind, EdgeKind::Call | EdgeKind::AssertionOwner) && scope.insert(dependency.clone()) {
                pending.push(dependency.clone());
            }
        }
        for dependency in contract_edges.get(&target).into_iter().flatten() {
            if scope.insert(dependency.clone()) {
                pending.push(dependency.clone());
            }
        }
    }
    Ok(scope)
}

pub(super) fn executable_dependents<'a, 'g>(
    mut incoming: impl FnMut(&NodeId) -> Option<&'g Vec<(NodeId, EdgeKind)>>,
    facts: &dyn TsFactLookup,
    table_roots: Vec<NodeId>,
    producer_scope: &FxHashSet<NodeId>,
    mut project: impl FnMut(&NodeId) -> FxHashSet<&'a NodeId>,
) -> Result<FxHashSet<NodeId>> {
    let mut executable = FxHashMap::default();
    let mut pending = table_roots;
    let mut paths = FxHashSet::default();
    pending.retain(|root| paths.insert(root.clone()));
    while let Some(target) = pending.pop() {
        crate::invocation::check_timeout()?;
        for (caller, kind) in incoming(&target).into_iter().flatten() {
            if paths.contains(caller) || !producer_scope.contains(caller) || generator(caller, facts) {
                continue;
            }
            // Call edges also represent dead branches and callback references.
            // Only real executable occurrences propagate a table obligation.
            let executes = match kind {
                EdgeKind::Call => executable
                    .entry(caller)
                    .or_insert_with(|| project(caller))
                    .contains(&target),
                EdgeKind::AssertionOwner => true,
                _ => false,
            };
            if executes && paths.insert(caller.clone()) {
                pending.push(caller.clone());
            }
        }
    }
    Ok(paths)
}

pub(super) fn executable_targets<'a>(
    facts: &dyn TsFactLookup,
    occurrences: &[&'a ResolvedCallSite],
    calls: &builtins::CallIndex<'_>,
) -> FxHashSet<&'a NodeId> {
    let mut targets = FxHashSet::default();
    for site in occurrences
        .iter()
        .copied()
        .filter(|site| eligible(site, facts))
    {
        if facts
            .get_ts_facts(&site.file)
            .is_some_and(|facts| site.in_conditional_parameters(facts))
        {
            continue;
        }
        targets.extend(site.target_nodes());
        if let Some(callbacks) = builtins::classify(site, occurrences, calls, facts) {
            targets.extend(
                callbacks
                    .executed
                    .into_iter()
                    .flat_map(ResolvedCallSite::target_nodes),
            );
        }
    }
    targets
}
