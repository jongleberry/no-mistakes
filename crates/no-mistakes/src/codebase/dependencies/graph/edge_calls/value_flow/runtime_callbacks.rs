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
    catalog: &mut super::RuntimeCatalog<'_>,
) {
    let mut incoming =
        refine::incoming_inputs(&pass.sites, &pass.constructor_routes, indexes, facts);
    let mut runtime = RuntimeBodies::default();
    let mut sites = fx_map();
    for call in &pass.sites {
        sites.insert((call.file.as_ref(), call.offset, call.source_callee.as_ref()), call);
        runtime
            .bodies
            .entry(super::site_source_node(call))
            .or_insert_with(Vec::new)
            .push(call);
    }
    // Both candidate bodies can be needed by different runner alias policies.
    // The load overlay decides which of the prepared sites can be reached.

    let mut groups = fx_map();
    for (site, target) in &requests {
        runtime
            .entries
            .entry((site.file.as_ref(), site.offset))
            .or_insert_with(Vec::new)
            .push(target);
        let callee =
            constructors::invocation_target(&pass.constructor_routes, site.invocation, target);
        groups
            .entry(callee)
            .or_insert_with(Vec::new)
            .push((*site, target));
    }
    let phases = execution_phases::ModuleWriterPhases::default();
    let probe = ParameterCache::default();
    let mut dependent = fx_map();
    let project =
        |call: &ResolvedCallSite, incoming: &ParameterInputs, cache: &ParameterCache, enabled| {
            let mut projected = ResolvedCallSite {
                target_node: None,
                target: ResolvedCallTarget::Unknown,
                ..call.clone()
            };
            let used = refine::refine_site_in_place(
                inputs,
                facts,
                resolver,
                indexes,
                &mut projected,
                ValueInputs {
                    module_writer_phases: &phases,
                    cache,
                    incoming,
                    supers: &pass.super_constructors,
                    replacements: None,
                },
                enabled,
            );
            (projected, !used.is_empty())
        };
    for (callee, occurrences) in groups {
        let NodeId::Symbol {
            file,
            callable_id: Some(id),
            ..
        } = callee
        else {
            continue;
        };
        let key = (file.to_path_buf(), *id);
        let mut seen = fx_set();
        let mut pending = vec![callee];
        let mut candidates = Vec::new();
        let mut helpers = ParameterInputs::default();
        while let Some(node) = pending.pop() {
            if !seen.insert(node) {
                continue;
            }
            for &call in runtime.body(node) {
                // Probe each physical callee expression once without evaluating
                // parameters. Ordinary calls require no per-occurrence work.
                let location = (call.file.as_ref(), call.offset, call.source_callee.as_ref());
                if *dependent
                    .entry(location)
                    .or_insert_with(|| project(call, &incoming, &probe, false).1)
                {
                    candidates.push(call);
                }
                for child in call.target_nodes().chain(runtime.entries_for(call)) {
                    let helper = constructors::invocation_target(
                        &pass.constructor_routes,
                        call.invocation,
                        child,
                    );
                    pending.push(helper);
                    if let NodeId::Symbol {
                        file,
                        callable_id: Some(id),
                        ..
                    } = helper
                    {
                        if helper != callee && call.invocation != InvocationKind::Membership {
                            helpers
                                .entry((file.to_path_buf(), *id))
                                .or_default()
                                .push(ParameterInput::from_site(call, indexes, facts));
                        }
                    }
                }
            }
        }
        if candidates.is_empty() {
            continue;
        }
        let independent = std::sync::Arc::new(independent_inputs(
            &candidates,
            &seen,
            &sites,
            &mut incoming,
            |call, inputs| project(call, inputs, &ParameterCache::default(), true).0,
        ));
        // Only incoming calls inside this body can supply downstream arguments.
        // Preserve canonical inputs outside it for caller-side wrappers.
        helpers.insert(key.clone(), Vec::new());
        let mut restore = Vec::new();
        for (owner, local) in helpers {
            restore.push((owner.clone(), incoming.insert(owner, local)));
        }

        for (site, target) in occurrences {
            incoming.insert(
                key.clone(),
                vec![ParameterInput::from_site(site, indexes, facts)],
            );
            let callbacks = wrapper_inputs(site, &sites, &mut incoming, |incoming, upstream| {
                runtime_chain(
                    incoming,
                    &candidates,
                    |call, incoming, cache| {
                        let (projected, dependent) = project(call, incoming, cache, true);
                        let targets = if dependent {
                            let importer = super::callback_importer(
                                catalog.imports,
                                &projected,
                                &site.file,
                                upstream,
                            );
                            catalog.targets(&projected, importer)
                        } else {
                            Vec::new()
                        };
                        (projected, dependent, targets)
                    },
                    &runtime,
                    &pass.constructor_routes,
                    indexes,
                    facts,
                )
            });
            if !callbacks.is_empty() {
                catalog
                    .imports
                    .entry(std::sync::Arc::clone(&site.file))
                    .or_default()
                    .extras_mut()
                    .runtime_callbacks
                    .insert(
                        (site.offset, target.clone()),
                        super::RuntimeBodyCallbacks {
                            independent: independent.clone(),
                            calls: callbacks,
                        },
                    );
            }
        }
        for (owner, previous) in restore {
            if let Some(old) = previous {
                incoming.insert(owner, old);
            } else {
                incoming.remove(&owner);
            }
        }
    }
}

include!("runtime_chain.rs");

include!("runtime_inputs.rs");
