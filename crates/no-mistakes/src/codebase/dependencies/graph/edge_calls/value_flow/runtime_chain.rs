// Both initial and subsequently discovered calls need the same runner entries.
#[derive(Default)]
struct RuntimeBodies<'a> {
    bodies: FxHashMap<NodeId, Vec<&'a ResolvedCallSite>>,
    entries: FxHashMap<(&'a std::path::Path, u32), Vec<&'a NodeId>>,
}
impl<'a> RuntimeBodies<'a> {
    fn body(&self, node: &NodeId) -> &[&'a ResolvedCallSite] {
        self.bodies.get(node).map(Vec::as_slice).unwrap_or_default()
    }
    fn entries_for(&self, call: &'a ResolvedCallSite) -> impl Iterator<Item = &'a NodeId> + '_ {
        self.entries
            .get(&(call.file.as_ref(), call.offset))
            .into_iter()
            .flatten()
            .copied()
    }
}

// A projected callback can itself invoke a parameter. Feed newly discovered
// argument occurrences back into refinement until no target gains an input.
// Restore canonical buckets before projecting the next workspace call.
fn runtime_chain<'a>(
    incoming: &mut ParameterInputs,
    candidates: &[&'a ResolvedCallSite],
    mut project: impl FnMut(
        &ResolvedCallSite,
        &ParameterInputs,
        &ParameterCache,
    ) -> (ResolvedCallSite, bool, Vec<NodeId>),
    runtime: &RuntimeBodies<'a>,
    routes: &ConstructorRoutes,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
) -> Vec<ResolvedCallSite> {
    let mut restore = fx_map();
    let mut pending = candidates.to_vec();
    let mut results = fx_map();
    while !pending.is_empty() {
        let cache = ParameterCache::default();
        let mut added = Vec::new();
        for call in std::mem::take(&mut pending) {
            let (projected, dependent, discovered) = project(call, incoming, &cache);
            // A fixed callee can still forward a changing argument. Its
            // canonical edge stays in place while its inputs are propagated.
            let resolved = if dependent { &projected } else { call };
            // A parameter may first reveal a workspace export here. The
            // original site has no import of its own in that case.
            let entries = if dependent {
                discovered.iter().collect::<Vec<_>>()
            } else {
                runtime.entries_for(call).collect()
            };
            for node in resolved.target_nodes().chain(entries) {
                let target = constructors::invocation_target(routes, resolved.invocation, node);
                if !runtime.body(target).is_empty() {
                    added.push((target.clone(), call));
                }
            }
            if dependent && projected.targets().next().is_some() {
                results.insert((call.file.as_ref(), call.offset, call.source_callee.as_ref()), projected);
            }
        }
        let mut changed = std::collections::BTreeSet::new();
        for (target, call) in added {
            let NodeId::Symbol {
                file,
                callable_id: Some(id),
                ..
            } = &target
            else {
                continue;
            };
            let key = (file.to_path_buf(), *id);
            restore
                .entry(key.clone())
                .or_insert_with(|| incoming.remove(&key));
            let input = ParameterInput::from_site(call, indexes, facts);
            let inputs = incoming.entry(key).or_default();
            if !inputs.contains(&input) {
                inputs.push(input);
                changed.insert(target);
            }
        }
        for target in changed {
            pending.extend_from_slice(runtime.body(&target));
        }
    }
    for (key, previous) in restore {
        if let Some(inputs) = previous {
            incoming.insert(key, inputs);
        } else {
            incoming.remove(&key);
        }
    }
    let mut calls: Vec<_> = results.into_values().collect();
    calls.sort_by(|a, b| {
        (&a.file, a.offset, &a.source_callee).cmp(&(&b.file, b.offset, &b.source_callee))
    });
    calls
}
