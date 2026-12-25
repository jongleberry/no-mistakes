use super::{DepGraph, NodeId, ownership, Result, FxHashSet, FxHashMap, EdgeKind, TsFactLookup, ResolvedCallSite, Options, generator, builtins, eligible};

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
    mut incoming: impl FnMut(&NodeId) -> Option<crate::codebase::dependencies::graph::DepNeighbors<'g>>,
    facts: &dyn TsFactLookup,
    table_roots: Vec<NodeId>,
    producer_scope: &FxHashSet<NodeId>,
    (graph, sites): (&DepGraph, &FxHashMap<NodeId, Vec<&ResolvedCallSite>>),
    options: &Options,
    mut project: impl FnMut(&NodeId) -> FxHashSet<&'a NodeId>,
) -> Result<TablePaths> {
    if table_roots.is_empty() {
        return Ok(TablePaths::default());
    }
    let defaults = initializer_callers(graph, facts, producer_scope, sites, options);
    let mut executable = FxHashMap::default();
    let mut pending: Vec<_> = table_roots.into_iter().map(|node| (node, None)).collect();
    let mut paths = TablePaths::default();
    pending.retain(|path| paths.0.insert(path.clone()));
    while let Some(path) = pending.pop() {
        crate::invocation::check_timeout()?;
        for next in defaults.get(&path).into_iter().flatten() {
            if paths.0.insert(next.clone()) {
                pending.push(next.clone());
            }
        }
        // A path through a parameter propagates only to calls selecting it.
        let (target, None) = path else { continue };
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
            if executes && paths.0.insert((caller.clone(), None)) {
                pending.push((caller.clone(), None));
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

// None denotes unconditional reachability. A slot denotes a table that is
// reachable only through that parameter's initializer.
type TablePath = (NodeId, Option<usize>);

#[derive(Default)]
pub(super) struct TablePaths(FxHashSet<TablePath>);

impl TablePaths {
    pub(super) fn contains(&self, node: &NodeId) -> bool {
        self.0.contains(&(node.clone(), None))
    }

    pub(super) fn selected(&self, node: &NodeId, defaults: &[(usize, bool)]) -> bool {
        self.contains(node) || defaults.iter().any(|&(slot, runs)| {
            runs && self.0.contains(&(node.clone(), Some(slot)))
        })
    }
}

fn initializer_callers(
    graph: &DepGraph,
    facts: &dyn TsFactLookup,
    scope: &FxHashSet<NodeId>,
    sites: &FxHashMap<NodeId, Vec<&ResolvedCallSite>>,
    options: &Options,
) -> FxHashMap<TablePath, FxHashSet<TablePath>> {
    let mut callers: FxHashMap<TablePath, FxHashSet<TablePath>> = FxHashMap::default();
    for caller in scope {
        for &site in sites.get(caller).into_iter().flatten() {
            let defaults = graph.assertion_defaults(site);
            let Some(file) = facts.get_ts_facts(&site.file) else { continue };
            let slot = if site.in_conditional_parameters(file) {
                let Some(slot) = site.direct_initializer_slot(file) else { continue };
                Some(slot)
            } else if defaults.is_empty() || generator(caller, facts) {
                continue;
            } else {
                None
            };
            if !eligible(site, facts) || options.terminal_assertion(site, facts) {
                continue;
            }
            for target in site.target_nodes() {
                let mut record = |selected| {
                    callers.entry((target.clone(), selected)).or_default().insert((caller.clone(), slot));
                };
                if slot.is_some() && !generator(target, facts) {
                    record(None);
                }
                for &(index, runs) in defaults {
                    if runs {
                        record(Some(index));
                    }
                }
            }
        }
    }
    callers
}
