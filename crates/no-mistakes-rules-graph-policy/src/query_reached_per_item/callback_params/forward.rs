use super::super::{DepGraph, ResolvedCallSite};
use super::index::{FileEagerParents, FileParamTargets};
use super::propagate::repetition_within;
use super::{node_callable_key, usable_ts, CheckFactMap, NodeId, ParamIndices, Route};
use no_mistakes_core::codebase::dependencies::extract::ValueExpression;
use no_mistakes_core::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[cfg(test)]
#[path = "forward_tests.rs"]
mod tests;

pub(super) fn incomplete_params(ctx: &PropagateCtx<'_>) -> ParamIndices {
    let mut params = ParamIndices::new();
    if ctx.graph.parse_errors().next().is_some() {
        let sites = ctx.graph.failed_call_sites();
        let pending = propagate_sites(ctx, sites, &mut params, true);
        propagate_callers(ctx, &mut params, pending);
    }
    params
}

pub(super) struct PropagateCtx<'a> {
    pub repetition: &'a super::repetition::Repetition<'a>,
    pub graph: &'a DepGraph,
    pub callers_by_target: &'a super::CallersByTarget,
    pub facts: &'a CheckFactMap,
    pub file_params: &'a FileParamTargets,
    pub file_calls: &'a BTreeMap<PathBuf, FxHashMap<(u32, String), usize>>,
    pub file_eager: &'a FileEagerParents,
    pub excluded_sites: &'a BTreeSet<(PathBuf, u32, String)>,
    pub excluded: &'a [NodeId],
}

pub(super) fn propagate_transitive(ctx: &PropagateCtx<'_>, params: &mut ParamIndices) {
    let pending = params
        .keys()
        .filter_map(|target| ctx.callers_by_target.get(target))
        .flatten()
        .copied()
        .collect();
    propagate_callers(ctx, params, pending);
}

// Only calls targeting a changed parameter owner can forward a new or shorter
// witness. Deduplicate multi-target sites and retain canonical call-site order.
fn propagate_callers(
    ctx: &PropagateCtx<'_>,
    params: &mut ParamIndices,
    mut pending: BTreeSet<usize>,
) {
    let sites = ctx.graph.resolved_call_sites();
    while !pending.is_empty() {
        let callers = pending.into_iter().map(|ordinal| &sites[ordinal]);
        pending = propagate_sites(ctx, callers, params, false);
    }
}

fn propagate_sites<'a>(
    ctx: &PropagateCtx<'_>,
    sites: impl IntoIterator<Item = &'a ResolvedCallSite>,
    params: &mut ParamIndices,
    seed_failed_calls: bool,
) -> BTreeSet<usize> {
    let mut pending = BTreeSet::new();
    for site in sites {
        let site_key = (
            site.file.to_path_buf(),
            site.offset,
            site.source_callee.to_string(),
        );
        if ctx.excluded_sites.contains(&site_key) {
            continue;
        }
        let (Some(param_map), Some(ts), Some(calls)) = (
            ctx.file_params.get(site.file.as_ref()),
            usable_ts(ctx.facts, &site.file),
            ctx.file_calls.get(site.file.as_ref()),
        ) else {
            continue;
        };
        let Some(call) = calls
            .get(&(site.offset, site.source_callee.to_string()))
            .and_then(|i| ts.value_flow.calls.get(*i))
        else {
            continue;
        };
        let eager = ctx.file_eager.get(site.file.as_ref());
        // A failed target leaves every forwarded parameter's role unresolved.
        let forwarded: Vec<_> = if seed_failed_calls {
            (0..call.arguments.len())
                .map(|idx| (idx, Route::default(), Vec::new()))
                .collect()
        } else {
            site.target_nodes()
                .filter(|node| ctx.excluded.binary_search(node).is_err())
                .filter_map(|node| node_callable_key(ctx.facts, node))
                .filter_map(|key| params.get(&key))
                .flatten()
                .flat_map(|(&idx, routes)| {
                    routes
                        .iter()
                        .map(move |(&route, path)| (idx, route, path.clone()))
                })
                .collect()
        };
        for (idx, mut route, mut path) in forwarded {
            use super::spreads::ExpandedArg;
            let arg = match super::spreads::expanded_argument_at(ts, call, idx) {
                ExpandedArg::Exact(arg) | ExpandedArg::Element(arg) => arg,
                ExpandedArg::UnknownSpread | ExpandedArg::Omitted => continue,
            };
            let ValueExpression::Named {
                name,
                scope: Some(scope),
                ..
            } = arg
            else {
                continue;
            };
            if let Some((owner, caller_idx)) = param_map.get(&(*scope, name.clone())) {
                let Some(repeated) = repetition_within(
                    &site.file,
                    site.caller_id,
                    *owner,
                    eager,
                    ctx.excluded_sites,
                    ctx.repetition.roots(&site.file),
                ) else {
                    continue;
                };
                let target = (site.file.to_path_buf(), *owner);
                let routes = params
                    .entry(target.clone())
                    .or_default()
                    .entry(*caller_idx)
                    .or_default();
                if route.origin.is_some() {
                    route.repeated |= repeated || ctx.repetition.direct(site);
                    path.insert(0, site.source_callee.to_string());
                }
                // A cycle can never improve the shortest witness.
                if routes
                    .get(&route)
                    .is_none_or(|old| (path.len(), &path) < (old.len(), old))
                {
                    routes.insert(route, path);
                    if let Some(callers) = ctx.callers_by_target.get(&target) {
                        pending.extend(callers.iter().copied());
                    }
                }
            }
        }
    }
    pending
}
