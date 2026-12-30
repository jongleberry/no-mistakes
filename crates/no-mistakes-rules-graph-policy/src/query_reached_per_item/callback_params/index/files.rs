use super::super::{
    arguments, direct_param_at, eager, positions::Positions, usable_ts, DirectParamSite,
};
use super::{CallableId, CheckFactMap, DepGraph, FileEagerParents, FileParamTargets, FxHashMap};
use no_mistakes_core::codebase::dependencies::extract::ValueExpression;
use no_mistakes_core::fx::FxHashSet;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::PathBuf;

// Bundle small files so workers can share the outer position/default maps
// within a job. Indexed collection retains the input order of the batches.
const BATCH_SIZE: usize = 8;

#[derive(Default)]
pub(super) struct Batch {
    pub positions: Positions,
    pub direct: BTreeMap<PathBuf, Vec<DirectParamSite>>,
    pub params: FileParamTargets,
    pub defaults: BTreeMap<(PathBuf, CallableId, usize), ValueExpression>,
    pub calls: BTreeMap<PathBuf, FxHashMap<(u32, String), usize>>,
    pub eager: FileEagerParents,
}

pub(super) fn collect(graph: &DepGraph, facts: &CheckFactMap) -> Vec<Batch> {
    collect_with(graph, facts, || {})
}

pub(super) fn collect_with(
    graph: &DepGraph,
    facts: &CheckFactMap,
    on_batch: impl Fn() + Sync,
) -> Vec<Batch> {
    facts
        .graph_file_universe()
        .par_chunks(BATCH_SIZE)
        .map(|files| index_files(graph, facts, files, &on_batch))
        .collect()
}

fn index_files(
    graph: &DepGraph,
    facts: &CheckFactMap,
    files: &[PathBuf],
    on_batch: &(impl Fn() + Sync),
) -> Batch {
    on_batch();
    let mut batch = Batch::default();
    for file in files {
        let Some(ts) = usable_ts(facts, file) else {
            continue;
        };
        let calls = batch.calls.entry(file.clone()).or_insert_with(|| {
            ts.value_flow
                .calls
                .iter()
                .enumerate()
                .map(|(idx, call)| ((call.offset, call.source_callee.clone()), idx))
                .collect()
        });
        let params = arguments::build_param_map(file, ts, &mut batch.defaults);
        batch.positions.index(file, ts, graph, &params);
        let iter_invocations = eager::collect_file_iterators(
            graph,
            facts,
            &mut batch.eager,
            file,
            ts,
            &mut batch.positions,
        );
        if params.is_empty() {
            continue;
        }
        let mut direct_params = Vec::new();
        let param_map = &params;
        let mut seen_direct = FxHashSet::default();
        for pos in ts.per_item_calls.iter().filter(|pos| !pos.bounded_batch) {
            if let Some((owner, param_idx)) = direct_param_at(ts, param_map, calls, pos) {
                seen_direct.insert((pos.offset, pos.callee.as_str()));
                direct_params.push(DirectParamSite {
                    file: file.to_path_buf(),
                    offset: pos.offset,
                    line: pos.line,
                    caller_id: pos.caller_id,
                    iter_site: None,
                    owner,
                    param_idx,
                    callee: pos.callee.clone(),
                    capped_cursor_page_read: pos.capped_cursor_page_read,
                });
            }
        }
        if !iter_invocations.is_empty() {
            let lines: FxHashMap<_, _> = ts
                .function_calls()
                .iter()
                .map(|call| (call.offset, call.line))
                .collect();
            for call in &ts.value_flow.calls {
                if call.bound || seen_direct.contains(&(call.offset, call.source_callee.as_str())) {
                    continue;
                }
                let Some(invocations) = call.context.and_then(|ctx| iter_invocations.get(&ctx))
                else {
                    continue;
                };
                let ValueExpression::Named {
                    name,
                    scope: Some(scope),
                    ..
                } = &call.callee
                else {
                    continue;
                };
                if let Some(&(owner, param_idx)) = param_map.get(&(*scope, name.clone())) {
                    if call.context != Some(owner) {
                        let Some(&line) = lines.get(&call.offset) else {
                            continue;
                        };
                        for (iter_caller, iter_site) in invocations {
                            direct_params.push(DirectParamSite {
                                file: file.to_path_buf(),
                                offset: call.offset,
                                line,
                                caller_id: Some(*iter_caller),
                                iter_site: Some(iter_site.clone()),
                                owner,
                                param_idx,
                                callee: call.source_callee.clone(),
                                capped_cursor_page_read: false,
                            });
                        }
                    }
                }
            }
        }
        if !direct_params.is_empty() {
            batch.direct.insert(file.clone(), direct_params);
        }
        batch.params.insert(file.clone(), params);
    }
    batch
}
