use super::super::config::{exempt, Sinks};
use super::super::traces::source_node;
use super::super::{CheckFactMap, DepGraph, NodeId};
use super::index::{EagerEdge, FileEagerParents, FileParamTargets};
use super::page_reads::PageReadExemptions;
use super::{node_callable_key, usable_ts, EffectParamIndex, PerItemParamIndex};
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::config::v2::schema::EffectKindConfig;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

impl PerItemParamIndex {
    pub(in super::super) fn has_any(&self) -> bool {
        !self.direct_params.is_empty()
    }

    pub(in super::super) fn for_effect<'a>(
        &'a self,
        graph: &DepGraph,
        facts: &CheckFactMap,
        effect: &EffectKindConfig,
        excluded: &[NodeId],
        sinks: &Sinks<'_>,
        exempt_capped_cursor_page_reads: bool,
    ) -> EffectParamIndex<'a> {
        let page_reads = PageReadExemptions::new(graph, sinks, exempt_capped_cursor_page_reads);
        let excluded_sites: BTreeSet<(PathBuf, u32, String)> = graph
            .resolved_call_sites()
            .iter()
            .filter(|site| {
                exempt(effect, &site.source_callee)
                    || excluded.binary_search(&source_node(site)).is_ok()
                    || (!site.targets().is_empty()
                        && site.targets().all(|candidate| {
                            candidate
                                .node
                                .is_some_and(|node| excluded.binary_search(node).is_ok())
                        }))
            })
            .map(|site| (site.file.clone(), site.offset, site.source_callee.clone()))
            .collect();
        let mut params: BTreeMap<(PathBuf, CallableId), BTreeSet<usize>> = BTreeMap::new();
        let mut param_call_sites: BTreeMap<(PathBuf, u32, String), CallableId> = BTreeMap::new();
        for site in &self.direct_params {
            let key = (site.file.clone(), site.offset, site.callee.clone());
            if exempt(effect, &site.callee)
                || page_reads.exempts(site)
                || excluded_sites.contains(&key)
                || site.iter_site.as_ref().is_some_and(|(off, callee)| {
                    excluded_sites.contains(&(site.file.clone(), *off, callee.clone()))
                })
            {
                continue;
            }
            if !caller_executes_within(
                &site.file,
                site.caller_id,
                site.owner,
                self.file_eager.get(&site.file),
                &excluded_sites,
            ) {
                continue;
            }
            params
                .entry((site.file.clone(), site.owner))
                .or_default()
                .insert(site.param_idx);
            param_call_sites.insert(key, site.owner);
        }
        let ctx = PropagateCtx {
            graph,
            facts,
            file_params: &self.file_params,
            file_calls: &self.file_call_indices,
            file_eager: &self.file_eager,
            excluded_sites: &excluded_sites,
            excluded,
        };
        propagate_transitive(&ctx, &mut params);
        EffectParamIndex {
            shared: self,
            params,
            param_call_sites,
        }
    }
}

pub(super) fn caller_executes_within(
    file: &Path,
    caller_id: Option<CallableId>,
    owner: CallableId,
    eager_parents: Option<&FxHashMap<CallableId, Vec<EagerEdge>>>,
    excluded_sites: &BTreeSet<(PathBuf, u32, String)>,
) -> bool {
    let Some(start) = caller_id else {
        return false;
    };
    let mut stack = vec![start];
    let mut visited = FxHashSet::default();
    while let Some(current) = stack.pop() {
        if current == owner {
            return true;
        }
        if !visited.insert(current) {
            continue;
        }
        if let Some(parents) = eager_parents.and_then(|map| map.get(&current)) {
            for (parent, site_opt) in parents {
                if let Some((offset, callee)) = site_opt {
                    if excluded_sites.contains(&(file.to_path_buf(), *offset, callee.clone())) {
                        continue;
                    }
                }
                stack.push(*parent);
            }
        }
    }
    false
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
    params: &mut BTreeMap<(PathBuf, CallableId), BTreeSet<usize>>,
) {
    let mut changed = !params.is_empty();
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
            let forwarded: Vec<usize> = site
                .target_nodes()
                .filter(|node| ctx.excluded.binary_search(node).is_err())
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
