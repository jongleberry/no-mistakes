use super::{ResolvedCallSite, builtins, NodeId, ownership, unavailable, generator, uncertainty, DepGraph, Path, FxHashMap, FxHashSet, EdgeKind, external, Options, TsFactLookup, table_paths, eligible};
#[cfg(test)]
#[path = "traversal/tests.rs"]
pub(super) mod counted;
#[path = "forwarded_traversal.rs"]
mod forwarded;
#[path = "traversal_site.rs"]
mod site;
use forwarded::{
    Budget, Entry, Frontier, Projection, RequiredFrontier, Targets, Visit, WalkMemo, WalkTrace,
};
use site::visit_site;
pub(super) use uncertainty::Outcome;
trait Mode {
    const MEMO_ENABLED: bool;
    fn on_visit(&mut self);
}
struct ProdMode;
impl Mode for ProdMode {
    const MEMO_ENABLED: bool = true;
    #[inline(always)]
    fn on_visit(&mut self) {}
}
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
    site_inputs: (&FxHashMap<NodeId, Vec<&ResolvedCallSite>>, &builtins::CallIndex<'f>),
    contracts_and_paths: (&[ownership::Contract], &table_paths::TablePaths),
) -> Outcome {
    analyze_with_mode(root, options, graph, facts, site_inputs, contracts_and_paths, &mut ProdMode)
}
fn analyze_with_mode<'f, M: Mode>(
    root: &NodeId,
    options: &Options,
    graph: &DepGraph,
    facts: &'f dyn TsFactLookup,
    (sites, calls): (&FxHashMap<NodeId, Vec<&ResolvedCallSite>>, &builtins::CallIndex<'f>),
    (contracts, table_paths): (&[ownership::Contract], &table_paths::TablePaths),
    mode: &mut M,
) -> Outcome {
    let cx = Context { sites, options, graph, facts, calls, contracts, table_paths };
    let mut required = RequiredFrontier::default();
    let root = Visit { node: root.clone(), depth: 0, entry: Entry::default() };
    let mut budget = Budget::new(&root);
    let mut memo = WalkMemo::default();
    // Skip tracing the root walk so producers without runner tables pay zero cache overhead.
    let mut out = walk(&cx, root, &mut budget, &mut required, (&memo, None), mode);
    required.record(&out);
    while let Some(visit) = required.pop(options, &mut budget, &mut out) {
        let proof = match M::MEMO_ENABLED
            .then(|| memo.reuse_member(&visit, options))
            .flatten()
        {
            Some(proof) => proof,
            None => {
                let mut trace = (M::MEMO_ENABLED && required.has_pending()).then(WalkTrace::default);
                let proof = walk(
                    &cx,
                    visit,
                    &mut budget,
                    &mut required,
                    (&memo, trace.as_mut()),
                    mode,
                );
                if let Some(trace) = trace {
                    if required.has_pending() {
                        memo.commit(trace);
                    }
                }
                proof
            }
        };
        required.record(&proof);
        out.causes.extend(proof.causes);
        out.source_failures.extend(proof.source_failures);
    }
    required.finish(&mut out);
    out
}
fn walk<'a, M: Mode>(
    cx: &Context<'a, '_>,
    visit: Visit<'a>,
    budget: &mut Budget<'a>,
    required: &mut RequiredFrontier<'a>,
    (memo, mut trace): (&WalkMemo<'a>, Option<&mut WalkTrace<'a>>),
    mode: &mut M,
) -> Outcome {
    let mut out = Outcome::default();
    let mut frontier = Frontier::new(visit);
    while let Some(Visit { node, depth, entry }) = frontier.pop() {
        mode.on_visit();
        let node_id = trace
            .as_deref_mut()
            .map_or(0, |t| t.begin_node((node.clone(), entry.key())));
        let mut node_out = Outcome::default();
        let file = node.as_file().expect("callable file");
        if unavailable(file, cx.facts) {
            node_out.record_source_failure(file, cx.facts);
        } else {
            if generator(&node, cx.facts) {
                node_out.causes.insert(uncertainty::Cause::Generator(node.clone()));
            }
            let node_sites = cx.sites.get(&node).map_or(&[][..], Vec::as_slice);
            let targets = visit_node(cx, &node, node_sites, entry, &mut node_out);
            frontier.enqueue(
                cx,
                (&node, depth, node_id),
                targets,
                (required, budget, memo, trace.as_deref_mut()),
                (&mut node_out, &mut out),
            );
        }
        if let Some(t) = trace.as_deref_mut() {
            t.finish_node(node_id, &node_out);
        }
        out.merge_node(node_out);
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
    for site in node_sites.iter().copied().filter(|site| eligible(site, cx.facts)) {
        let projection = entry.projection(cx, site, &projections, out);
        match projection {
            Some(Projection::Direct(p)) => {
                p.failed_sources.iter().for_each(|f| out.record_source_failure(f, cx.facts));
            }
            Some(Projection::Supplied { call, supplied }) => {
                call.failed_sources.iter().chain(&supplied.failed_sources)
                    .for_each(|f| out.record_source_failure(f, cx.facts));
            }
            Some(Projection::SuppliedTable { call, table }) => {
                call.failed_sources.iter().chain(&table.failed_sources)
                    .for_each(|f| out.record_source_failure(f, cx.facts));
            }
            _ => {}
        }
        if forwarded::handle_conditional_dispatch(&entry, cx, node_sites, site, out) {
            continue;
        }
        let scope = (node, node_sites, &entry);
        match projection {
            Some(Projection::Direct(projected)) => {
                if let Some(members) = &projected.table_members {
                    targets.require((cx, node), (&projected.site, &projected.site), members, out);
                    continue;
                }
                visit_site(cx, scope, (site, &projected.site, true), (&mut targets, &mut live_fs), out);
            }
            Some(Projection::Supplied { supplied, .. }) => {
                let merged = forwarded::merge_supplied_target(site, &supplied.site);
                visit_site(cx, scope, (site, &merged, true), (&mut targets, &mut live_fs), out);
            }
            Some(Projection::SuppliedTable { call, table }) => {
                targets.require((cx, node), (&call.site, &table.site), table.members_for(&call.site), out);
            }
            Some(Projection::Proven) => {
                targets.retain_proven_targets(site);
                visit_site(cx, scope, (site, site, false), (&mut targets, &mut live_fs), out);
            }
            None => visit_site(cx, scope, (site, site, false), (&mut targets, &mut live_fs), out),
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
