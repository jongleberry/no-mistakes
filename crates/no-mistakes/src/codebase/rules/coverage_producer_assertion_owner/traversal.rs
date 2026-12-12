use super::*;
#[path = "forwarded_traversal.rs"]
mod forwarded;
use forwarded::{Budget, Entry, Frontier, RequiredFrontier, Targets, Visit};
pub(super) use uncertainty::Outcome;
struct Context<'a, 'f> {
    sites: &'a FxHashMap<NodeId, Vec<&'a ResolvedCallSite>>,
    options: &'a Options,
    graph: &'a DepGraph,
    facts: &'f dyn TsFactLookup,
    calls: &'a builtins::CallIndex<'f>,
    contracts: &'a [ownership::Contract],
    table_paths: &'a table_paths::TablePaths,
}
pub(super) fn analyze<'f>(
    root: &NodeId,
    options: &Options,
    graph: &DepGraph,
    facts: &'f dyn TsFactLookup,
    site_inputs: (
        &FxHashMap<NodeId, Vec<&ResolvedCallSite>>,
        &builtins::CallIndex<'f>,
    ),
    (contracts, table_paths): (&[ownership::Contract], &table_paths::TablePaths),
) -> Outcome {
    let (sites, calls) = site_inputs;
    let cx = Context {
        sites,
        options,
        graph,
        facts,
        calls,
        contracts,
        table_paths,
    };
    let mut required = RequiredFrontier::default();
    let root = Visit {
        node: root.clone(),
        depth: 0,
        entry: Entry::default(),
    };
    let mut budget = Budget::new(&root);
    let mut out = walk(&cx, root, &mut budget, &mut required);
    required.record(&out);
    while let Some(visit) = required.pop(options, &mut budget, &mut out) {
        let proof = walk(&cx, visit, &mut budget, &mut required);
        required.record(&proof);
        out.unresolved_members |= proof.unresolved_members;
        out.causes.extend(proof.causes);
        out.source_failures.extend(proof.source_failures);
    }
    required.finish(&mut out);
    out
}
fn walk<'a>(
    cx: &Context<'a, '_>,
    visit: Visit<'a>,
    budget: &mut Budget<'a>,
    required: &mut RequiredFrontier<'a>,
) -> Outcome {
    let mut out = Outcome::default();
    let mut frontier = Frontier::new(visit);
    while let Some(Visit { node, depth, entry }) = frontier.pop() {
        let file = node.as_file().expect("callable file");
        if unavailable(file, cx.facts) {
            out.record_source_failure(file, cx.facts);
            continue;
        }
        if generator(&node, cx.facts) {
            out.causes.insert(uncertainty::Cause::Generator(node.clone()));
        }
        let node_sites = cx.sites.get(&node).map_or(&[][..], Vec::as_slice);
        let targets = visit_node(cx, &node, node_sites, entry, &mut out);
        frontier.enqueue(cx, (&node, depth), targets, (required, budget), &mut out);
    }
    out
}
fn visit_node<'a>(
    cx: &Context<'a, '_>,
    node: &NodeId,
    node_sites: &[&'a ResolvedCallSite],
    entry: Entry<'a>,
    out: &mut Outcome,
) -> Targets<'a> {
    let mut targets = Targets::default();
    let mut live_fs = Vec::new();
    let projections = entry.index_projections();
    for site in node_sites
        .iter()
        .copied()
        .filter(|site| eligible(site, cx.facts))
    {
        let projection = entry.projection(cx, site, &projections, out);
        if let Some((projected, false)) = projection {
            for failed in &projected.failed_sources {
                out.record_source_failure(failed, cx.facts);
            }
        }
        if forwarded::handle_conditional_dispatch(&entry, cx, node_sites, site, out) {
            continue;
        }
        let scope = (node, node_sites, &entry);
        if let Some((projected, false)) = projection {
            if let Some(members) = &projected.table_members {
                targets.require((cx, node), projected, members, out);
                continue;
            }
            visit_site(
                cx,
                scope,
                (&projected.site, true),
                (&mut targets, &mut live_fs),
                out,
            );
        } else {
            if projection.is_some() {
                targets.retain_proven_targets(site);
            }
            visit_site(cx, scope, (site, false), (&mut targets, &mut live_fs), out);
        }
    }
    // Reachability of a synthetic callback is not recorded; a live `fs` call
    // plus any callback in the same callable stays uncertain.
    if external::has_callback_site(node_sites) {
        for site in live_fs {
            out.dispatch(site, "callback execution alongside fs I/O is not modeled");
        }
    }
    targets
}
fn visit_site<'a>(
    cx: &Context<'a, '_>,
    (node, node_sites, entry): (&NodeId, &[&'a ResolvedCallSite], &Entry<'a>),
    (site, projected): (&'a ResolvedCallSite, bool),
    (targets, live_fs): (&mut Targets<'a>, &mut Vec<&'a ResolvedCallSite>),
    out: &mut Outcome,
) {
    for failed in cx.graph.failed_call_sources(site) {
        out.record_source_failure(failed, cx.facts);
    }
    if site
        .target_nodes()
        .any(|target| generator(target, cx.facts))
    {
        out.dispatch(site, "generator body execution is not modeled");
        for target in site.target_nodes().filter(|target| generator(target, cx.facts)) {
            if matches!(target, NodeId::Symbol { file, callable_id: Some(id), .. }
                if cx.facts.get_ts_facts(file).is_some_and(|f| f.value_flow.initializers.contains_key(id))) {
                targets.add(target, entry.for_call(cx.graph, site));
            }
        }
        return;
    }
    if cx.options.terminal_assertion(site, cx.facts) {
        out.assertion = true;
        return;
    }
    let modeled = forwarded::model_contracts(cx, node, site, out);
    for contract in &modeled {
        targets.add_scoped(&contract.to);
    }
    for target in site.target_nodes() {
        if projected {
            // This target has no incoming argument proof for its own parameters.
            targets.add_scoped(target);
        } else {
            targets.add(target, entry.for_call(cx.graph, site));
        }
    }
    // External calls remain opaque unless an ownership model or a built-in applies.
    if let Some(callbacks) = builtins::classify(site, node_sites, cx.calls, cx.facts) {
        for callback in callbacks.executed {
            visit_site(
                cx,
                (node, node_sites, entry),
                (callback, false),
                (targets, live_fs),
                out,
            );
        }
        for callback in callbacks.unresolved {
            out.dispatch(
                site,
                format!("built-in callback `{callback}` is not statically resolved"),
            );
        }
    } else if site.has_unknown_target() {
        out.dispatch(site, "callee target is unknown");
    } else if modeled.is_empty() && external::unmodeled_external(site) {
        out.dispatch(site, "external call has no ownership model");
    }
    if modeled.is_empty() && external::fs_effect(site) {
        live_fs.push(site);
        if external::callback_argument(site, cx.facts) {
            out.dispatch(site, "callback argument execution is not modeled");
        }
    }
}
