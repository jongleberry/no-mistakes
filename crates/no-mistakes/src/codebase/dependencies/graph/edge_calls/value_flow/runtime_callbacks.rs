// Reuse the canonical inputs on both sides of a redirected invocation. The
// selected entry gets just this occurrence's argument, with a fresh cache
// because another test can pass a different function or mock this entry.
pub(super) fn runtime_callbacks(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    pass: &CallPass,
    requests: Vec<(&ResolvedCallSite, NodeId)>,
    mut record: impl FnMut(&ResolvedCallSite, NodeId, Vec<ResolvedCallSite>),
) {
    let mut incoming =
        refine::incoming_inputs(&pass.sites, &pass.constructor_routes, indexes, facts);
    let mut bodies = fx_map();
    for call in &pass.sites {
        bodies
            .entry(super::site_source_node(call))
            .or_insert_with(Vec::new)
            .push(call);
    }
    // Both candidate bodies can be needed by different runner alias policies.
    // The load overlay decides which of the prepared sites can be reached.
    let mut entries = fx_map();
    for (site, target) in &requests {
        entries
            .entry((&site.file, site.offset))
            .or_insert_with(Vec::new)
            .push(target);
        let callee =
            constructors::invocation_target(&pass.constructor_routes, site.invocation, target);
        if let NodeId::Symbol {
            file,
            callable_id: Some(id),
            ..
        } = callee
        {
            incoming
                .entry((file.to_path_buf(), *id))
                .or_default()
                .push(ParameterInput::from_site(site, indexes, facts));
        }
    }
    for (site, target) in &requests {
        let callee =
            constructors::invocation_target(&pass.constructor_routes, site.invocation, target);
        let NodeId::Symbol {
            file,
            callable_id: Some(id),
            ..
        } = callee
        else {
            continue;
        };
        let key = (file.to_path_buf(), *id);
        let previous = incoming.insert(
            key.clone(),
            vec![ParameterInput::from_site(site, indexes, facts)],
        );
        let mut callbacks = Vec::new();
        let mut seen = fx_set();
        let mut pending = vec![callee];
        let cache = ParameterCache::default();
        let phases = execution_phases::ModuleWriterPhases::default();
        while let Some(node) = pending.pop() {
            if !seen.insert(node) {
                continue;
            }
            for &call in bodies.get(node).into_iter().flatten() {
                pending.extend(
                    call.target_nodes()
                        .chain(
                            entries
                                .get(&(&call.file, call.offset))
                                .into_iter()
                                .flatten()
                                .copied(),
                        )
                        .map(|node| {
                            constructors::invocation_target(
                                &pass.constructor_routes,
                                call.invocation,
                                node,
                            )
                        }),
                );
                let mut projected = ResolvedCallSite {
                    target_node: None,
                    target: ResolvedCallTarget::Unknown,
                    ..call.clone()
                };
                refine::refine_site_in_place(
                    inputs,
                    facts,
                    resolver,
                    indexes,
                    &mut projected,
                    ValueInputs {
                        module_writer_phases: &phases,
                        cache: &cache,
                        incoming: &incoming,
                        supers: &pass.super_constructors,
                        replacements: None,
                    },
                    true,
                );
                if projected.target_nodes().next().is_some() && projected.target != call.target {
                    callbacks.push(projected);
                }
            }
        }
        if let Some(old) = previous {
            incoming.insert(key, old);
        } else {
            incoming.remove(&key);
        }
        if !callbacks.is_empty() {
            record(site, target.clone(), callbacks);
        }
    }
}
