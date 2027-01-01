use super::super::{CheckFactMap, DepGraph, ResolvedCallSite};
use super::defaults::Entry;
use super::{node_callable_key, TsFileFacts};
use no_mistakes_core::codebase::dependencies::extract::{CallableId, InvocationKind};
use no_mistakes_core::codebase::dependencies::graph::DefaultRun;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

pub(super) type Position = (u32, Option<CallableId>, bool);
#[derive(Default)]
pub(super) struct Positions {
    pub(super) sites: FxHashMap<PathBuf, FxHashMap<Position, bool>>,
    pub(super) custom: FxHashMap<PathBuf, FxHashMap<Position, u32>>,
    invoked: FxHashMap<PathBuf, FxHashMap<CallableId, FxHashSet<Entry>>>,
}

impl Positions {
    pub(super) fn extend(&mut self, batch: Self) {
        self.sites.extend(batch.sites);
        self.custom.extend(batch.custom);
        self.invoked.extend(batch.invoked);
    }

    pub(super) fn custom_callback(
        &mut self,
        file: &Path,
        offset: u32,
        call: &no_mistakes_core::codebase::dependencies::extract::ValueCall,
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
                {
                    for site in calls_at(graph, file, call.offset)
                        .filter(|site| site.caller_id == Some(owner) && site.is_reachable(ts))
                    {
                        if let Some(entry) = Entry::at(site, ts) {
                            self.invoked
                                .entry(file.to_path_buf())
                                .or_default()
                                .entry(owner)
                                .or_default()
                                .insert(entry);
                        }
                    }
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
                .any(|(file, id)| {
                    self.invoked
                        .get(&file)
                        .and_then(|ids| ids.get(&id))
                        .is_some_and(|entries| {
                            entries.iter().any(|entry| {
                                entry.runs(site, graph, (&file, id)) == DefaultRun::Proven
                            })
                        })
                })
        })
    }
}

fn calls_at<'a>(
    graph: &'a DepGraph,
    file: &Path,
    offset: u32,
) -> impl Iterator<Item = &'a ResolvedCallSite> {
    super::eager::at_offset(graph.call_sites_in_file(file), offset)
        .filter(|site| site.invocation == InvocationKind::Call)
}
