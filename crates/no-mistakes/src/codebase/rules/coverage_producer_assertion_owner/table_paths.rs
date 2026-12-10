use super::*;

pub(super) fn executable_dependents(
    graph: &DepGraph,
    facts: &dyn TsFactLookup,
    sites: &FxHashMap<NodeId, Vec<&ResolvedCallSite>>,
    table_roots: Vec<NodeId>,
) -> Result<FxHashSet<NodeId>> {
    let mut pending = table_roots;
    let mut paths: FxHashSet<_> = pending.iter().cloned().collect();
    while let Some(target) = pending.pop() {
        crate::invocation::check_timeout()?;
        for (caller, kind) in graph.dependents_of_node(&target).into_iter().flatten() {
            if paths.contains(caller) || generator(caller, facts) {
                continue;
            }
            // Call edges also represent dead branches and callback references.
            // Only real executable occurrences propagate a table obligation.
            let executable = match kind {
                EdgeKind::Call => sites.get(caller).is_some_and(|sites| {
                    sites.iter().any(|site| {
                        site.target_nodes().any(|node| *node == target)
                            && eligible(site, facts)
                            && facts.get_ts_facts(&site.file)
                                .is_some_and(|facts| !site.in_conditional_parameters(facts))
                    })
                }),
                EdgeKind::AssertionOwner => true,
                _ => false,
            };
            if executable && paths.insert(caller.clone()) {
                pending.push(caller.clone());
            }
        }
    }
    Ok(paths)
}
