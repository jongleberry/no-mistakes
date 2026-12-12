use super::super::{DepGraph, ResolvedCallSite};
use super::index::{FileEagerParents, FileParamTargets};
use super::propagate::caller_executes_within;
use super::{node_callable_key, usable_ts, CheckFactMap, NodeId, ParamIndices, Route};
use crate::codebase::dependencies::extract::ValueExpression;
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[cfg(test)]
#[path = "forward_tests.rs"]
mod tests;

pub(super) fn incomplete_params(ctx: &PropagateCtx<'_>) -> ParamIndices {
    let mut params = ParamIndices::new();
    if ctx.graph.parse_errors().next().is_some() {
        let sites = ctx.graph.failed_call_sites();
        propagate_sites(ctx, sites, &mut params, true);
        // Failed calls already seeded every directly forwarded parameter.
        propagate_transitive(ctx, &mut params);
    }
    params
}

pub(super) struct PropagateCtx<'a> {
    pub exempt_capped_cursor_page_reads: bool,
    pub graph: &'a DepGraph,
    pub facts: &'a CheckFactMap,
    pub file_params: &'a FileParamTargets,
    pub file_calls: &'a BTreeMap<PathBuf, FxHashMap<(u32, String), usize>>,
    pub file_eager: &'a FileEagerParents,
    pub excluded_sites: &'a BTreeSet<(PathBuf, u32, String)>,
    pub excluded: &'a [NodeId],
}

pub(super) fn propagate_transitive(ctx: &PropagateCtx<'_>, params: &mut ParamIndices) {
    let mut changed = !params.is_empty();
    while changed {
        changed = propagate_sites(ctx, ctx.graph.resolved_call_sites(), params, false);
    }
}

fn propagate_sites<'a>(
    ctx: &PropagateCtx<'_>,
    sites: impl IntoIterator<Item = &'a ResolvedCallSite>,
    params: &mut ParamIndices,
    seed_failed_calls: bool,
) -> bool {
    let mut changed = false;
    for site in sites {
        let site_key = (site.file.clone(), site.offset, site.source_callee.clone());
        if ctx.excluded_sites.contains(&site_key) {
            continue;
        }
        let (Some(param_map), Some(ts), Some(calls)) = (
            ctx.file_params.get(&site.file),
            usable_ts(ctx.facts, &site.file),
            ctx.file_calls.get(&site.file),
        ) else {
            continue;
        };
        let Some(call) = calls
            .get(&(site.offset, site.source_callee.clone()))
            .and_then(|i| ts.value_flow.calls.get(*i))
        else {
            continue;
        };
        let eager = ctx.file_eager.get(&site.file);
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
            if call.spread_at.is_some_and(|spread| idx >= spread) {
                continue;
            }
            let Some(ValueExpression::Named {
                name,
                scope: Some(scope),
                ..
            }) = call.arguments.get(idx)
            else {
                continue;
            };
            if let Some((owner, caller_idx)) = param_map.get(&(*scope, name.clone())) {
                if !caller_executes_within(
                    &site.file,
                    site.caller_id,
                    *owner,
                    eager,
                    ctx.excluded_sites,
                ) {
                    continue;
                }
                let routes = params
                    .entry((site.file.clone(), *owner))
                    .or_default()
                    .entry(*caller_idx)
                    .or_default();
                if route.origin.is_some() {
                    route.repeated |= repeated(ts, site, ctx.exempt_capped_cursor_page_reads);
                    path.insert(0, site.source_callee.clone());
                }
                // A cycle can never improve the shortest witness.
                if routes
                    .get(&route)
                    .is_none_or(|old| (path.len(), &path) < (old.len(), old))
                {
                    routes.insert(route, path);
                    changed = true;
                }
            }
        }
    }
    changed
}

pub(super) fn repeated(
    ts: &crate::codebase::ts_source::facts::TsFileFacts,
    site: &ResolvedCallSite,
    exempt_capped_cursor_page_reads: bool,
) -> bool {
    ts.per_item_calls.iter().any(|position| {
        !(position.bounded_batch
            || position.is_callback
            || (exempt_capped_cursor_page_reads && position.capped_cursor_page_read))
            && position.offset == site.offset
            && position.caller_id == site.caller_id
    })
}
