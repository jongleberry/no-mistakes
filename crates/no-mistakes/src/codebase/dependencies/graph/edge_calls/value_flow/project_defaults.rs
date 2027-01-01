// Preserve argument layout before consumers see only the resolved target.
// Only the per-item fact demand populates initializer ranges.
pub(in super::super) fn project_defaults(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    pass: &mut CallPass,
) {
    if !inputs
        .graph_files
        .import_sources(Some(facts))
        .iter()
        .any(|file| {
        facts
            .get_ts_facts(file)
            .is_some_and(|ts| !ts.value_flow.callbacks.initializer_ranges.is_empty())
    }) {
        return;
    }
    // A shared transitive trace cannot distinguish calls that skip every
    // initializer. Retain it if any call could execute outside those ranges.
    let mut body_calls = std::collections::BTreeSet::new();
    for site in &pass.sites {
        let Some(owner) = site.caller_id else { continue };
        let Some(ranges) = facts.get_ts_facts(&site.file)
            .and_then(|ts| ts.value_flow.callbacks.initializer_ranges.get(&owner))
        else { continue };
        if !ranges.iter().any(|range| range.span.start <= site.offset && site.offset < range.span.end) {
            body_calls.insert((site.file.as_ref(), owner));
        }
    }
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
    // One physical call may enter multiple method bodies. Each target owns
    // its initializer slots and argument layout, even when choices share a site.
    for site in &pass.sites {
        if !matches!(
            site.invocation,
            InvocationKind::Call | InvocationKind::Construct
        ) {
            continue;
        }
        let targets: Vec<_> = site
            .target_nodes()
            .filter_map(|target| {
                let NodeId::Symbol {
                    file,
                    callable_id: Some(owner),
                    ..
                } = target
                else {
                    return None;
                };
                let ranges = facts
                    .get_ts_facts(file)
                    .and_then(|ts| ts.value_flow.callbacks.initializer_ranges.get(owner))?;
                (!ranges.is_empty()).then_some((file, *owner, ranges))
            })
            .collect();
        if targets.is_empty() {
            continue;
        }
        let Some(index) = indexes.file(facts, &site.file) else {
            continue;
        };
        let Some(call) = index
            .values
            .sites
            .get(&site.offset)
            .and_then(|sites| sites.get(&site.source_callee))
            .and_then(|key| index.values.calls.get(key))
            .filter(|call| !call.bound)
        else {
            continue;
        };
        let origins = flow.default_origins.take();
        let callee = flow.value(&site.file, &call.callee);
        flow.default_origins = origins;
        for (file, owner, ranges) in targets {
            let mut skipped = site.targets().len() == 1
                && !body_calls.contains(&(file, owner))
                && ranges.iter().all(|range| !range.path.is_empty());
            // Two defaults can select different fields of the same argument.
            for (index_in_owner, range) in ranges.iter().enumerate() {
                let execution = target_executes_default(
                    &mut flow,
                    &index,
                    site,
                    call,
                    &callee,
                    (file.as_ref(), owner),
                    (range.slot, &range.path),
                );
                if execution != DefaultRun::Skipped {
                    skipped = false;
                    pass.call_execution
                        .entry(std::sync::Arc::clone(&site.file))
                        .or_default()
                        .defaults
                        .entry((site.offset, site.invocation))
                        .or_default()
                        .entry(std::sync::Arc::clone(&site.source_callee))
                        .or_default()
                        .entry(inputs.interner.intern_path(file))
                        .or_default()
                        .insert((owner, index_in_owner), execution);
                }
            }
            if skipped {
                pass.call_execution.entry(std::sync::Arc::clone(&site.file)).or_default()
                    .skipped_bindings.insert((site.offset, site.invocation, std::sync::Arc::clone(&site.source_callee)));
            }
        }
    }
}

include!("target_defaults.rs");

// A local object method can have an exact lexical target even when value
// flow cannot model the object. Do not apply written offsets to an alias.
fn direct_method_default(
    index: &CallableFileIndex,
    site: &ResolvedCallSite,
    call: &ValueCall,
    owner: CallableId,
    slot: usize,
) -> bool {
    if call.spread_at.is_some_and(|first| slot >= first)
        || !matches!(
            call.arguments.get(slot),
            None | Some(ValueExpression::Undefined)
        )
    {
        return false;
    }
    if let Some(method) = index.resolve_this_member(
        site.caller.as_deref(),
        site.caller_id,
        &site.source_callee,
        site.invocation,
    ) {
        return method.callable_id == Some(owner)
            || (site.source_callee.starts_with("this.") && site.target_nodes().len() > 1);
    }
    let ValueExpression::Member(base, _) = &call.callee else {
        return false;
    };
    let ValueExpression::Named {
        name,
        scope: Some(scope),
        ..
    } = base.as_ref()
    else {
        return false;
    };
    scoped_name(&index.values.bindings, *scope, name).is_some_and(|binding| {
        binding.immutable
            && binding.invalidated_at.is_none()
            && binding.mutation_contexts.is_empty()
    }) && resolve_local_call_scope(
        site.caller.as_deref(),
        Some(*scope),
        &site.source_callee,
        &index.known_scopes,
        &index.class_scopes,
    )
    .and_then(|scope| index.unique_scope_id(scope))
        == Some(owner)
}
