use super::super::{CheckFactMap, DepGraph};
use super::index::{caller_executes_within, FileEagerParents, FileParamTargets};
use super::{node_callable_key, usable_ts};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::fx::FxHashMap;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) struct PropagateCtx<'a> {
    pub graph: &'a DepGraph,
    pub facts: &'a CheckFactMap,
    pub file_params: &'a FileParamTargets,
    pub file_calls: &'a BTreeMap<PathBuf, FxHashMap<u32, usize>>,
    pub file_eager: &'a FileEagerParents,
}

pub(super) fn propagate_transitive(
    ctx: &PropagateCtx<'_>,
    params: &mut BTreeMap<(PathBuf, CallableId), BTreeSet<usize>>,
    param_call_sites: &mut BTreeSet<(PathBuf, u32)>,
) {
    let mut changed = !params.is_empty();
    while changed {
        changed = false;
        for site in ctx.graph.resolved_call_sites() {
            let (Some(param_map), Some(ts), Some(calls)) = (
                ctx.file_params.get(&site.file),
                usable_ts(ctx.facts, &site.file),
                ctx.file_calls.get(&site.file),
            ) else {
                continue;
            };
            let Some(call) = calls.get(&site.offset).and_then(|i| ts.value_flow.calls.get(*i))
            else {
                continue;
            };
            let eager = ctx.file_eager.get(&site.file);
            let forwarded: Vec<usize> = site
                .target_nodes()
                .filter_map(|node| node_callable_key(ctx.facts, node))
                .filter_map(|key| params.get(&key))
                .flatten()
                .copied()
                .collect();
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
                    if !caller_executes_within(site.caller_id, *owner, eager) {
                        continue;
                    }
                    if params
                        .entry((site.file.clone(), *owner))
                        .or_default()
                        .insert(*caller_idx)
                    {
                        changed = true;
                    }
                    param_call_sites.insert((site.file.clone(), site.offset));
                }
            }
        }
    }
}
