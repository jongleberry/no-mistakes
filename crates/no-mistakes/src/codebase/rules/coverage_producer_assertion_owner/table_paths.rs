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
    (graph, sites): (&DepGraph, &FxHashMap<NodeId, Vec<&ResolvedCallSite>>),
    options: &Options,
    mut project: impl FnMut(&NodeId) -> FxHashSet<&'a NodeId>,
) -> Result<FxHashSet<NodeId>> {
    if table_roots.is_empty() {
        return Ok(FxHashSet::default());
    }
    let defaults = initializer_callers(graph, facts, producer_scope, sites, options);
    let mut executable = FxHashMap::default();
    let mut pending = table_roots;
    let mut paths = FxHashSet::default();
    pending.retain(|root| paths.insert(root.clone()));
    while let Some(target) = pending.pop() {
        crate::invocation::check_timeout()?;
        for caller in defaults.get(&target).into_iter().flatten() {
            if paths.insert(caller.clone()) {
                pending.push(caller.clone());
            }
        }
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
    options: &Options,
) -> FxHashSet<&'a NodeId> {
    let mut targets = FxHashSet::default();
    for site in occurrences
        .iter()
        .copied()
        .filter(|site| eligible(site, facts) && !options.terminal_assertion(site, facts))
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

// Propagate a default's table obligation to the particular caller that
// activates it. Marking the helper itself would also mark callers that
// bypass its default. Ordinary reverse traversal handles earlier wrappers.
fn initializer_callers(
    graph: &DepGraph,
    facts: &dyn TsFactLookup,
    scope: &FxHashSet<NodeId>,
    sites: &FxHashMap<NodeId, Vec<&ResolvedCallSite>>,
    options: &Options,
) -> FxHashMap<NodeId, FxHashSet<NodeId>> {
    let mut callers: FxHashMap<NodeId, FxHashSet<NodeId>> = FxHashMap::default();
    for caller in scope {
        for &incoming in sites.get(caller).into_iter().flatten() {
            let defaults = graph.assertion_defaults(incoming);
            if defaults.is_empty() || !eligible(incoming, facts)
                || generator(caller, facts)
                || facts.get_ts_facts(&incoming.file).is_some_and(|f| incoming.in_conditional_parameters(f))
                || options.terminal_assertion(incoming, facts)
            {
                continue;
            }
            for helper in incoming.target_nodes() {
                for &site in sites.get(helper).into_iter().flatten() {
                    if executes_default(site, facts, defaults, options) {
                        for target in site.target_nodes() {
                            callers.entry(target.clone()).or_default().insert(caller.clone());
                        }
                    }
                }
            }
        }
    }
    callers
}

pub(super) fn executes_default(
    site: &ResolvedCallSite,
    facts: &dyn TsFactLookup,
    defaults: &[(usize, bool)],
    options: &Options,
) -> bool {
    eligible(site, facts) && !options.terminal_assertion(site, facts) && facts.get_ts_facts(&site.file).is_some_and(|file| {
        site.initializer_execution(file, defaults) == Some(true)
    })
}
