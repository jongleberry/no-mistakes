use super::{FxHashMap, Demand, ResolvedCallSite, ValueFlowResolution, ParameterCalls, AssertionInput, value_call, FlowValue, unknown_projection, apply_value, bound_members, ForwardedTableInput};

pub(super) fn propagate_leaves(
    leaves: &mut FxHashMap<Demand, Vec<&ResolvedCallSite>>,
    edges: &[(Demand, Demand)],
) {
    let mut changed = true;
    while changed {
        changed = false;
        for (src, dst) in edges {
            let Some(src_leaves) = leaves.get(src).cloned() else {
                continue;
            };
            let entry = leaves.entry(dst.clone()).or_default();
            for leaf in src_leaves {
                if !entry
                    .iter()
                    .any(|s| s.offset == leaf.offset && s.file == leaf.file)
                {
                    entry.push(leaf);
                    changed = true;
                }
            }
        }
    }
}

pub(super) fn trace_table_input(
    flow: &mut ValueFlowResolution<'_, '_>,
    parameter_calls: &ParameterCalls<'_>,
    site: &ResolvedCallSite,
    slot: usize,
    dispatch_leaves: &[&ResolvedCallSite],
) -> Option<AssertionInput> {
    let index = flow.indexes.file(flow.facts, &site.file)?;
    let call = value_call(site, &index)?;
    let table = flow
        .facts
        .get_ts_facts(&site.file)?
        .value_flow
        .for_of
        .runner_dispatches
        .get(&site.offset)?;
    let value = flow.invocation_argument_with(&site.file, call, slot, |flow, _, pos, _, _| {
        if Some(table.0) == pos {
            FlowValue::Choice(table.1.iter().map(|m| flow.value(&site.file, m)).collect())
        } else {
            FlowValue::Unknown
        }
    })?;
    let FlowValue::Choice(members) = &value else {
        return None;
    };
    let mut resolved = unknown_projection(site);
    apply_value::apply_value(
        flow.inputs,
        flow.facts,
        flow.indexes,
        &mut resolved,
        value.clone(),
        false,
    );
    // Drain table-member failures before bound callback projection so no
    // individual member proof can swallow another member's import failure.
    let failed_sources = std::mem::take(&mut flow.callback_failures);
    let dispatches = dispatch_leaves
        .iter()
        .map(|leaf| {
            let projections =
                bound_members::project(flow, parameter_calls, members, resolved.alternatives(), leaf);
            ((leaf.file.to_path_buf(), leaf.offset), projections)
        })
        .collect();
    Some(AssertionInput::Table(Box::new(ForwardedTableInput {
        site: resolved,
        failed_sources,
        dispatches,
    })))
}

// A fallback is only evidence when the callback identity is established.
pub(in super::super) fn exact_callback(
    flow: &ValueFlowResolution<'_, '_>,
    call: &ResolvedCallSite,
    value: FlowValue,
) -> ResolvedCallSite {
    let mut supplied = unknown_projection(call);
    apply_value::apply_value(flow.inputs, flow.facts, flow.indexes, &mut supplied, value, false);
    if supplied.targets().len() == 1 && !supplied.has_unknown_target() {
        supplied
    } else {
        unknown_projection(call)
    }
}
