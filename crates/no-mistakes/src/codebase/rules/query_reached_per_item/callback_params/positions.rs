use super::super::{CheckFactMap, DepGraph, ResolvedCallSite};
use super::{node_callable_key, TsFileFacts};
use crate::codebase::dependencies::extract::{CallableId, InvocationKind};
use crate::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

type Position = (u32, Option<CallableId>, bool);
#[derive(Default)]
pub(super) struct Positions {
    pub(super) sites: FxHashMap<PathBuf, FxHashMap<Position, bool>>,
    pub(super) custom: FxHashMap<PathBuf, FxHashMap<Position, u32>>,
    invoked: FxHashMap<PathBuf, FxHashSet<CallableId>>,
}

impl Positions {
    pub(super) fn custom_callback(
        &mut self,
        file: &Path,
        offset: u32,
        call: &crate::codebase::dependencies::extract::ValueCall,
    ) {
        if let Some(sites) = self.sites.get_mut(file) {
            sites.remove(&(offset, call.context, true));
        }
        self.custom
            .entry(file.to_path_buf())
            .or_default()
            .insert((offset, call.context, true), call.offset);
    }

    pub(super) fn index(
        &mut self,
        file: &Path,
        ts: &TsFileFacts,
        graph: &DepGraph,
        params: &FxHashMap<(usize, String), (CallableId, usize)>,
    ) {
        // Only a direct invocation of the first parameter establishes that
        // each call to a custom iterator also executes its named argument.
        for call in &ts.value_flow.calls {
            let super::ValueExpression::Named {
                name,
                scope: Some(scope),
                ..
            } = &call.callee
            else {
                continue;
            };
            if let Some(&(owner, 0)) = params.get(&(*scope, name.clone())) {
                if !call.bound
                    && call.context == Some(owner)
                    && !ts.value_flow.generator_callables.contains(&owner)
                    && calls_at(graph, file, call.offset).any(|site| {
                        site.caller_id == Some(owner)
                            && site.is_reachable(ts)
                            && !site.in_conditional_parameters(ts)
                    })
                {
                    self.invoked
                        .entry(file.to_path_buf())
                        .or_default()
                        .insert(owner);
                }
            }
        }
        for pos in ts.per_item_calls.iter().filter(|pos| !pos.bounded_batch) {
            self.sites.entry(file.to_path_buf()).or_default().insert(
                (pos.offset, pos.caller_id, pos.is_callback),
                pos.capped_cursor_page_read,
            );
        }
    }
}

impl Positions {
    pub(super) fn invoking_method<'a>(
        &self,
        graph: &'a DepGraph,
        facts: &CheckFactMap,
        file: &Path,
        offset: u32,
    ) -> Option<&'a ResolvedCallSite> {
        calls_at(graph, file, offset).find(|site| {
            site.target_nodes()
                .filter_map(|node| node_callable_key(facts, node))
                .any(|(file, id)| self.invoked.get(&file).is_some_and(|ids| ids.contains(&id)))
        })
    }
}

fn calls_at<'a>(
    graph: &'a DepGraph,
    file: &Path,
    offset: u32,
) -> impl Iterator<Item = &'a ResolvedCallSite> {
    let sites = graph.call_sites_in_file(file);
    let start = sites.partition_point(|call| call.offset < offset);
    sites[start..]
        .iter()
        .take_while(move |call| call.offset == offset)
        .filter(|site| site.invocation == InvocationKind::Call)
}
