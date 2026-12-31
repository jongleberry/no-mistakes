use super::{FxHashMap, ResolvedCallSite, ValueFlowResolution, ParameterCalls, AssertionInput, value_call, FlowValue, unknown_projection, apply_value, bound_members, ForwardedTableInput, PathBuf, CallableId, AssertionCallSites, ConstructorRoutes, fx_map, InvocationKind, FxHashSet, fx_set, constructors, NodeId, invocation_argument, ForwardedAssertionSite};
use std::collections::VecDeque;

#[path = "forwarded_input_tables.rs"]
mod tables;
pub(super) use tables::exact_callback;

type Demand = (PathBuf, CallableId, usize);
type LeafDemand<'a> = (PathBuf, CallableId, usize, &'a ResolvedCallSite);

pub(super) fn track_inputs<'a>(
    flow: &mut ValueFlowResolution<'_, '_>,
    parameter_calls: &ParameterCalls<'_>,
    assertion_sites: &mut AssertionCallSites,
    ordinary_sites: &[ResolvedCallSite],
    constructors: &ConstructorRoutes,
    demands: Vec<LeafDemand<'a>>,
) {
    if demands.is_empty() {
        return;
    }
    let incoming = incoming_sites(assertion_sites, ordinary_sites, constructors);
    let mut leaves: FxHashMap<Demand, Vec<&'a ResolvedCallSite>> = fx_map();
    let mut pending = VecDeque::new();
    for (file, owner, slot, inner) in demands {
        let key = (file, owner, slot);
        let entry = leaves.entry(key.clone()).or_default();
        if !entry.iter().any(|s| s.offset == inner.offset && s.file == inner.file) {
            entry.push(inner);
        }
        pending.push_back(key);
    }
    let mut recorded: Vec<(PathBuf, (u32, InvocationKind), usize, AssertionInput)> = Vec::new();
    let mut visited: FxHashSet<Demand> = fx_set();
    let mut param_edges: Vec<(Demand, Demand)> = Vec::new();
    let mut table_sites: Vec<(Demand, &ResolvedCallSite)> = Vec::new();
    while let Some(demand) = pending.pop_front() {
        if !visited.insert(demand.clone()) {
            continue;
        }
        let (ref file, owner, slot) = demand;
        for site in incoming.get(&(file.as_path(), owner)).into_iter().flatten() {
            match trace_direct_input(flow, site, slot) {
                Traced::None => {
                    let failures = std::mem::take(&mut flow.callback_failures);
                    if !failures.is_empty() {
                        recorded.push((site.file.to_path_buf(), (site.offset, site.invocation), slot, AssertionInput::Failed(failures)));
                    }
                }
                Traced::Parameter(parameter) => {
                    let failures = std::mem::take(&mut flow.callback_failures);
                    let input = if failures.is_empty() {
                        if let Some(caller) = site.caller_id {
                            let next = (site.file.to_path_buf(), caller, parameter);
                            param_edges.push((demand.clone(), next.clone()));
                            pending.push_back(next);
                        }
                        AssertionInput::Parameter(parameter)
                    } else {
                        AssertionInput::Failed(failures)
                    };
                    recorded.push((site.file.to_path_buf(), (site.offset, site.invocation), slot, input));
                }
                Traced::Callable(supplied) => {
                    let failures = std::mem::take(&mut flow.callback_failures);
                    let input = if failures.is_empty() {
                        supplied
                    } else {
                        AssertionInput::Failed(failures)
                    };
                    recorded.push((site.file.to_path_buf(), (site.offset, site.invocation), slot, input));
                }
                Traced::Table => {
                    std::mem::take(&mut flow.callback_failures);
                    table_sites.push((demand.clone(), *site));
                }
            }
        }
    }
    tables::propagate_leaves(&mut leaves, &param_edges);
    for (demand, site) in table_sites {
        let (_, _, slot) = demand;
        let dispatch_leaves = leaves.get(&demand).map_or(&[][..], Vec::as_slice);
        if let Some(input) =
            tables::trace_table_input(flow, parameter_calls, site, slot, dispatch_leaves)
        {
            recorded.push((site.file.to_path_buf(), (site.offset, site.invocation), slot, input));
        }
    }
    drop(incoming);
    for (file, key, slot, input) in recorded {
        assertion_sites.inputs.entry(file).or_default().entry(key).or_default().push((slot, input));
    }
}

fn incoming_sites<'a>(
    assertion_sites: &'a AssertionCallSites,
    ordinary_sites: &'a [ResolvedCallSite],
    constructors: &'a ConstructorRoutes,
) -> FxHashMap<(&'a std::path::Path, CallableId), Vec<&'a ResolvedCallSite>> {
    let mut incoming: FxHashMap<(&std::path::Path, CallableId), Vec<&ResolvedCallSite>> = fx_map();
    let key = |site: &ResolvedCallSite| (site.offset, site.invocation);
    let replaced: FxHashSet<_> = assertion_sites
        .sites
        .iter()
        .map(|site| (site.file.as_ref(), key(site)))
        .collect();
    let ordinary = ordinary_sites
        .iter()
        .filter(|site| !replaced.contains(&(site.file.as_ref(), key(site))));
    for site in ordinary.chain(&assertion_sites.sites) {
        if !matches!(
            site.invocation,
            InvocationKind::Call | InvocationKind::Callback | InvocationKind::Construct
        ) {
            continue;
        }
        let Some(target) = &site.target_node else { continue };
        if let NodeId::Symbol { file, callable_id: Some(owner), .. } =
            constructors::invocation_target(constructors, site.invocation, target)
        {
            incoming.entry((file.as_ref(), *owner)).or_default().push(site);
        }
    }
    incoming
}

enum Traced {
    None,
    Parameter(usize),
    Callable(AssertionInput),
    Table,
}

fn trace_direct_input(
    flow: &mut ValueFlowResolution<'_, '_>,
    site: &ResolvedCallSite,
    slot: usize,
) -> Traced {
    let Some(index) = flow.indexes.file(flow.facts, &site.file) else { return Traced::None };
    if site.invocation == InvocationKind::Callback
        && !index.values.forwarded_callbacks.contains(&site.offset)
    {
        return Traced::None;
    }
    let Some(call) = value_call(site, &index) else { return Traced::None };
    let table = flow
        .facts
        .get_ts_facts(&site.file)
        .filter(|facts| site.is_reachable(facts))
        .and_then(|facts| facts.value_flow.for_of.runner_dispatches.get(&site.offset));
    let mut forwarded = None;
    let mut is_table = false;
    let Some(value) = flow.invocation_argument_with(&site.file, call, slot, |flow, file, position, _, argument| {
        if table.is_some_and(|(arg, _)| Some(*arg) == position) {
            is_table = true;
            return FlowValue::Unknown;
        }
        forwarded = invocation_argument::invocation_parameter(&index, (file, &site.file), call.context, argument);
        flow.value(file, argument)
    }) else {
        return Traced::None;
    };
    if is_table {
        return Traced::Table;
    }
    if let Some(slot) = forwarded {
        return Traced::Parameter(slot);
    }
    let supplied = exact_callback(flow, site, value);
    if supplied.has_unknown_target() {
        return Traced::None;
    }
    Traced::Callable(AssertionInput::Callable(Box::new(ForwardedAssertionSite {
        site: supplied,
        table_members: None,
        failed_sources: Default::default(),
        canonical_parameter: None,
    })))
}
