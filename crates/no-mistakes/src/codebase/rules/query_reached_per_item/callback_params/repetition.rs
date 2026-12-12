use super::super::{CheckFactMap, DepGraph, ResolvedCallSite};
use super::{node_callable_key, TsFileFacts};
use crate::codebase::dependencies::extract::{CallableId, InvocationKind};
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

type Position = (u32, Option<CallableId>, bool);
#[derive(Default)]
pub(super) struct Positions(FxHashMap<PathBuf, FxHashMap<Position, bool>>);

impl Positions {
    pub(super) fn remove_callback(&mut self, file: &Path, offset: u32, caller: Option<CallableId>) {
        if let Some(positions) = self.0.get_mut(file) {
            positions.remove(&(offset, caller, true));
        }
    }

    pub(super) fn index(&mut self, file: &Path, ts: &TsFileFacts) {
        for pos in ts.per_item_calls.iter().filter(|pos| !pos.bounded_batch) {
            self.0.entry(file.to_path_buf()).or_default().insert(
                (pos.offset, pos.caller_id, pos.is_callback),
                pos.capped_cursor_page_read,
            );
        }
    }
}

pub(super) struct Repetition<'a> {
    positions: &'a Positions,
    exempt_capped: bool,
    roots: FxHashMap<PathBuf, FxHashSet<CallableId>>,
    callers: FxHashMap<PathBuf, FxHashSet<CallableId>>,
}

impl<'a> Repetition<'a> {
    pub(super) fn build(
        graph: &DepGraph,
        facts: &CheckFactMap,
        positions: &'a Positions,
        excluded: &BTreeSet<(PathBuf, u32, String)>,
        exempt_capped: bool,
    ) -> Self {
        let mut result = Self {
            positions,
            exempt_capped,
            roots: FxHashMap::default(),
            callers: FxHashMap::default(),
        };
        // Index the shared resolved sites by enclosing callable. Passing a
        // function value alone is not evidence that its body runs per item.
        let mut calls = FxHashMap::default();
        let mut pending = Vec::new();
        for site in graph.resolved_call_sites() {
            if excluded.contains(&(site.file.clone(), site.offset, site.source_callee.clone())) {
                continue;
            }
            if result.direct(site) {
                for (file, id) in site
                    .target_nodes()
                    .filter_map(|node| eager_target(facts, node))
                {
                    result.roots.entry(file.clone()).or_default().insert(id);
                    pending.push((file, id));
                }
            }
            if site.invocation == InvocationKind::Call {
                if let Some(id) = site.caller_id {
                    calls
                        .entry((&site.file, id))
                        .or_insert_with(Vec::new)
                        .push(site);
                }
            }
        }
        while let Some((file, id)) = pending.pop() {
            if !result.callers.entry(file.clone()).or_default().insert(id) {
                continue;
            }
            if let Some(sites) = calls.get(&(&file, id)) {
                for site in sites {
                    pending.extend(
                        site.target_nodes()
                            .filter_map(|node| eager_target(facts, node)),
                    );
                }
            }
        }
        result
    }

    pub(super) fn direct(&self, site: &ResolvedCallSite) -> bool {
        self.positions
            .0
            .get(&site.file)
            .and_then(|map| map.get(&position(site)))
            .is_some_and(|capped| !(self.exempt_capped && *capped))
    }

    pub(super) fn roots(&self, file: &Path) -> Option<&FxHashSet<CallableId>> {
        self.roots.get(file)
    }

    pub(super) fn repeated(&self, site: &ResolvedCallSite) -> bool {
        self.direct(site)
            || site.caller_id.is_some_and(|id| {
                self.callers
                    .get(&site.file)
                    .is_some_and(|ids| ids.contains(&id))
            })
    }
}

fn position(site: &ResolvedCallSite) -> Position {
    (
        site.offset,
        site.caller_id,
        site.invocation == InvocationKind::Callback,
    )
}

// Calling a generator creates an iterator without entering its body.
fn eager_target(facts: &CheckFactMap, node: &super::NodeId) -> Option<(PathBuf, CallableId)> {
    let (file, id) = node_callable_key(facts, node)?;
    let ts = super::usable_ts(facts, &file)?;
    (!ts.value_flow.generator_callables.contains(&id)).then_some((file, id))
}
