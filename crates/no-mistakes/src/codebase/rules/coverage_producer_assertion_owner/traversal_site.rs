use super::{Context, NodeId, ResolvedCallSite, Entry, Targets, Outcome, generator, forwarded, builtins, external};

pub(super) fn visit_site<'a>(
    cx: &Context<'a, '_>,
    (node, node_sites, entry): (&NodeId, &[&'a ResolvedCallSite], &Entry<'a>),
    (call_site, site, projected): (&'a ResolvedCallSite, &ResolvedCallSite, bool),
    (targets, live_fs): (&mut Targets<'a>, &mut Vec<&'a ResolvedCallSite>),
    out: &mut Outcome,
) {
    for failed in cx.graph.failed_call_sources(site) {
        out.record_source_failure(failed, cx.facts);
    }
    if site.target_nodes().any(|target| generator(target, cx.facts)) {
        out.dispatch(site, "generator body execution is not modeled");
        for target in site.target_nodes().filter(|target| generator(target, cx.facts)) {
            if matches!(target, NodeId::Symbol { file, callable_id: Some(id), .. }
                if cx.facts.get_ts_facts(file).is_some_and(|f| f.value_flow.initializers.contains_key(id)))
            {
                targets.add(target, entry.for_call(cx.graph, call_site));
            }
        }
        return;
    }
    if cx.options.terminal_assertion(site, cx.facts) {
        out.assertion = true;
        return;
    }
    let modeled = forwarded::model_contracts(cx, node, site, out);
    let mut contract_owners = std::collections::BTreeSet::new();
    for contract in &modeled {
        contract_owners.insert(contract.to.clone());
    }
    if contract_owners.len() > 1 {
        targets.add_contract_alternatives(contract_owners);
    } else if let Some(owner) = contract_owners.into_iter().next() {
        targets.add_scoped(&owner);
    }
    for target in site.target_nodes() {
        if projected {
            // This target has no incoming argument proof for its own parameters.
            targets.add_scoped(target);
        } else {
            targets.add(target, entry.for_call(cx.graph, call_site));
        }
    }
    // External calls remain opaque unless an ownership model or a built-in applies.
    if let Some(callbacks) = builtins::classify(site, node_sites, cx.calls, cx.facts) {
        for callback in callbacks.executed {
            visit_site(
                cx,
                (node, node_sites, entry),
                (callback, callback, false),
                (targets, live_fs),
                out,
            );
        }
        for callback in callbacks.unresolved {
            out.dispatch(site, format!("built-in callback `{callback}` is not statically resolved"));
        }
    } else if site.has_unknown_target() {
        out.dispatch(site, "callee target is unknown");
    } else if modeled.is_empty() && external::unmodeled_external(site) {
        out.dispatch(site, "external call has no ownership model");
    }
    if modeled.is_empty() && external::fs_effect(site) {
        live_fs.push(call_site);
        if external::callback_argument(site, cx.facts) {
            out.dispatch(site, "callback argument execution is not modeled");
        }
    }
}
