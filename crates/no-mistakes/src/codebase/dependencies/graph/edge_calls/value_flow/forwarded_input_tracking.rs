use super::*;
use std::collections::VecDeque;

type Demand = (PathBuf, CallableId, usize);

pub(super) fn track_inputs(
    flow: &mut ValueFlowResolution<'_, '_>,
    assertion_sites: &mut AssertionCallSites,
    ordinary_sites: &[ResolvedCallSite],
    constructors: &ConstructorRoutes,
    demands: Vec<Demand>,
) {
    if demands.is_empty() {
        return;
    }
    let mut incoming: FxHashMap<(&std::path::Path, CallableId), Vec<&ResolvedCallSite>> = fx_map();
    let key = |site: &ResolvedCallSite| (site.offset, site.invocation);
    let replaced: FxHashSet<_> = assertion_sites
        .sites
        .iter()
        .map(|site| (site.file.as_path(), key(site)))
        .collect();
    let ordinary = ordinary_sites
        .iter()
        .filter(|site| !replaced.contains(&(site.file.as_path(), key(site))));
    for site in ordinary.chain(&assertion_sites.sites) {
        if !matches!(
            site.invocation,
            InvocationKind::Call | InvocationKind::Callback | InvocationKind::Construct
        ) {
            continue;
        }
        let Some(target) = &site.target_node else {
            continue;
        };
        if let NodeId::Symbol {
            file,
            callable_id: Some(owner),
            ..
        } = constructors::invocation_target(constructors, site.invocation, target)
        {
            incoming
                .entry((file.as_ref(), *owner))
                .or_default()
                .push(site);
        }
    }
    let mut pending = VecDeque::from(demands);
    let mut seen = fx_set();
    while let Some((file, owner, slot)) = pending.pop_front() {
        if !seen.insert((file.clone(), owner, slot)) {
            continue;
        }
        for site in incoming.get(&(file.as_path(), owner)).into_iter().flatten() {
            let input = trace_input(flow, site, slot);
            // Even an unresolved callback can require a failed local source.
            // Drain every slot so another caller cannot inherit its failures.
            let failures = std::mem::take(&mut flow.callback_failures);
            let input = if failures.is_empty() {
                input
            } else {
                Some(AssertionInput::Failed(failures))
            };
            if let Some(input) = input {
                if let (Some(caller), AssertionInput::Parameter(parameter)) =
                    (site.caller_id, &input)
                {
                    pending.push_back((site.file.clone(), caller, *parameter));
                }
                assertion_sites
                    .inputs
                    .entry(site.file.clone())
                    .or_default()
                    .entry(key(site))
                    .or_default()
                    .push((slot, input));
            }
        }
    }
}

fn trace_input(
    flow: &mut ValueFlowResolution<'_, '_>,
    site: &ResolvedCallSite,
    slot: usize,
) -> Option<AssertionInput> {
    let index = flow.indexes.file(flow.facts, &site.file)?;
    if site.invocation == InvocationKind::Callback
        && !index.values.forwarded_callbacks.contains(&site.offset)
    {
        return None;
    }
    let call = value_call(site, &index)?;
    let mut forwarded = None;
    let value =
        flow.invocation_argument_with(&site.file, call, slot, |flow, file, _, _, argument| {
            forwarded = invocation_argument::invocation_parameter(
                &index,
                (file, &site.file),
                call.context,
                argument,
            );
            flow.value(file, argument)
        })?;
    if let Some(slot) = forwarded {
        return Some(AssertionInput::Parameter(slot));
    }
    let supplied = exact_callback(flow, site, value);
    (!supplied.has_unknown_target()).then_some(AssertionInput::Callable(
        supplied.target,
        supplied.target_node,
    ))
}

// A fallback is only evidence when the callback identity is established.
pub(super) fn exact_callback(
    flow: &ValueFlowResolution<'_, '_>,
    call: &ResolvedCallSite,
    value: FlowValue,
) -> ResolvedCallSite {
    let mut supplied = unknown_projection(call);
    apply_value::apply_value(
        flow.inputs,
        flow.facts,
        flow.indexes,
        &mut supplied,
        value,
        false,
    );
    if supplied.targets().len() == 1 && !supplied.has_unknown_target() {
        supplied
    } else {
        unknown_projection(call)
    }
}
