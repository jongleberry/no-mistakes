use super::super::DepGraph;
use super::index::{FileEagerParents, FileParamTargets};
use super::propagate::caller_executes_within;
use super::{node_callable_key, usable_ts, CheckFactMap, NodeId, ParamIndices};
use crate::codebase::dependencies::extract::ValueExpression;
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn incomplete_params(ctx: &PropagateCtx<'_>) -> ParamIndices {
    let mut params = ParamIndices::new();
    if ctx.graph.parse_errors().next().is_some() {
        propagate_transitive(ctx, &mut params, true);
    }
    params
}

pub(super) struct PropagateCtx<'a> {
    pub graph: &'a DepGraph,
    pub facts: &'a CheckFactMap,
    pub file_params: &'a FileParamTargets,
    pub file_calls: &'a BTreeMap<PathBuf, FxHashMap<(u32, String), usize>>,
    pub file_eager: &'a FileEagerParents,
    pub excluded_sites: &'a BTreeSet<(PathBuf, u32, String)>,
    pub excluded: &'a [NodeId],
}

pub(super) fn propagate_transitive(
    ctx: &PropagateCtx<'_>,
    params: &mut ParamIndices,
    include_failed_targets: bool,
) {
    let mut changed = include_failed_targets || !params.is_empty();
    while changed {
        changed = false;
        for site in ctx.graph.resolved_call_sites() {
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
            let forwarded: Vec<usize> =
                if include_failed_targets && ctx.graph.failed_call_sources(site).next().is_some() {
                    (0..call.arguments.len()).collect()
                } else {
                    site.target_nodes()
                        .filter(|node| ctx.excluded.binary_search(node).is_err())
                        .filter_map(|node| node_callable_key(ctx.facts, node))
                        .filter_map(|key| params.get(&key))
                        .flatten()
                        .copied()
                        .collect()
                };
            for idx in forwarded {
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
                    if params
                        .entry((site.file.clone(), *owner))
                        .or_default()
                        .insert(*caller_idx)
                    {
                        changed = true;
                    }
                }
            }
        }
    }
}
