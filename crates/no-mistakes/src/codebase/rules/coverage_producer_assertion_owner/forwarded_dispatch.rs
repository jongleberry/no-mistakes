use super::{ResolvedCallSite, Entry, Context, Outcome, builtins, NodeId, ownership, unavailable, generator, uncertainty};

pub(in super::super) fn merge_supplied_target(
    call: &ResolvedCallSite,
    supplied: &ResolvedCallSite,
) -> ResolvedCallSite {
    let mut merged = call.clone();
    merged.target = supplied.target.clone();
    merged.target_node = supplied.target_node.clone();
    merged.alternatives = supplied.alternatives.clone();
    merged.returned_from = supplied.returned_from.clone();
    merged.typed_from = supplied.typed_from.clone();
    merged.returned_member_from = supplied.returned_member_from.clone();
    merged
}

pub(in super::super) fn handle_conditional_dispatch(
    entry: &Entry<'_>,
    cx: &Context<'_, '_>,
    node_sites: &[&ResolvedCallSite],
    site: &ResolvedCallSite,
    out: &mut Outcome,
) -> bool {
    let Some(facts) = cx.facts.get_ts_facts(&site.file) else { return true };
    if !site.in_conditional_parameters(facts) {
        return site.caller_id.is_some_and(|id| facts.value_flow.generator_callables.contains(&id));
    }
    if let Some(runs) = site.initializer_execution(facts, entry.defaults()) {
        return !runs;
    }
    for failed in cx.graph.failed_call_sources(site) {
        out.record_source_failure(failed, cx.facts);
    }
    let inert = !cx.options.assertions.iter().any(|assertion| assertion.matches(site))
        && builtins::classify(site, node_sites, cx.calls, cx.facts).is_some_and(|callbacks| {
            callbacks.executed.is_empty() && callbacks.unresolved.is_empty()
        });
    if !inert {
        out.dispatch(site, "parameter initialization executes conditionally");
    }
    true
}

pub(in super::super) fn model_contracts<'c>(
    cx: &Context<'c, '_>,
    node: &NodeId,
    site: &ResolvedCallSite,
    out: &mut Outcome,
) -> Vec<&'c ownership::Contract> {
    let modeled = cx
        .contracts
        .iter()
        .filter(|contract| contract.from == *node && contract.via.matches(site))
        .collect::<Vec<_>>();
    for contract in &modeled {
        let file = contract.to.as_file().expect("callable file");
        if unavailable(file, cx.facts) {
            out.record_source_failure(file, cx.facts);
        }
        if generator(&contract.to, cx.facts) {
            out.causes.insert(uncertainty::Cause::Generator(contract.to.clone()));
        }
    }
    modeled
}
