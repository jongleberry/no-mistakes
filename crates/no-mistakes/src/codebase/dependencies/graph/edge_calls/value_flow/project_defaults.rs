// Preserve argument layout before consumers see only the resolved target.
// Only the per-item fact demand populates initializer ranges.
pub(in super::super) fn project_defaults(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    pass: &mut CallPass,
) {
    if !inputs.graph_files.indexable().iter().any(|file| {
        facts
            .get_ts_facts(file)
            .is_some_and(|ts| !ts.value_flow.callbacks.initializer_ranges.is_empty())
    }) {
        return;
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
    // its initializer slots, even when the argument layout is shared.
    for (site, target) in pass.sites.iter().flat_map(|site| {
        site.target_nodes().map(move |node| (site, node))
    }) {
        if !matches!(
            site.invocation,
            InvocationKind::Call | InvocationKind::Construct
        ) {
            continue;
        }
        let NodeId::Symbol {
            file,
            callable_id: Some(owner),
            ..
        } = target
        else {
            continue;
        };
        let Some(ranges) = facts
            .get_ts_facts(file)
            .and_then(|ts| ts.value_flow.callbacks.initializer_ranges.get(owner))
        else {
            continue;
        };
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
        for &(_, _, slot) in ranges {
            let argument = flow.invocation_argument(&site.file, call, slot);
            if argument.as_ref().is_none_or(FlowValue::is_undefined)
                || (matches!(argument, Some(FlowValue::Unknown))
                    && file.as_ref() == site.file.as_path()
                    && direct_method_default(&index, site, call, *owner, slot))
            {
                pass.call_execution
                    .entry(site.file.clone())
                    .or_default()
                    .defaults
                    .insert((
                        site.offset,
                        site.invocation,
                        site.source_callee.clone(),
                        file.to_path_buf(),
                        *owner,
                        slot,
                    ));
            }
        }
    }
}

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
