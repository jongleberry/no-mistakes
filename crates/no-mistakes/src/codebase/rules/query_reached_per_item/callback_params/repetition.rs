use super::super::{CheckFactMap, DepGraph, ResolvedCallSite};
use super::{node_callable_key, positions::Positions};
use crate::codebase::dependencies::extract::{CallableId, InvocationKind};
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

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
            if !super::usable_ts(facts, &site.file)
                .is_some_and(|ts| site.is_reachable(ts) && !site.in_conditional_parameters(ts))
                || excluded.contains(&(site.file.clone(), site.offset, site.source_callee.clone()))
            {
                continue;
            }
            let custom = positions
                .custom
                .get(&site.file)
                .and_then(|map| map.get(&position(site)));
            let mut direct = result.direct(site);
            if let Some(offset) = custom {
                let Some(method) = positions.invoking_method(graph, facts, &site.file, *offset)
                else {
                    continue;
                };
                if excluded.contains(&(
                    method.file.clone(),
                    method.offset,
                    method.source_callee.clone(),
                )) {
                    continue;
                }
                direct = result.direct(method);
            }
            if direct {
                for (file, id) in site
                    .target_nodes()
                    .filter_map(|node| eager_target(facts, site, node))
                {
                    result.roots.entry(file.clone()).or_default().insert(id);
                    pending.push((file, id));
                }
            }
            if matches!(
                site.invocation,
                InvocationKind::Call
                    | InvocationKind::Get
                    | InvocationKind::Set
                    | InvocationKind::Construct
            ) || custom.is_some()
            {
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
                            .filter_map(|node| eager_target(facts, site, node)),
                    );
                }
            }
        }
        result
    }

    pub(super) fn direct(&self, site: &ResolvedCallSite) -> bool {
        self.positions
            .sites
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

fn position(site: &ResolvedCallSite) -> (u32, Option<CallableId>, bool) {
    (
        site.offset,
        site.caller_id,
        site.invocation == InvocationKind::Callback,
    )
}

// Calling a generator creates an iterator without entering its body.
fn eager_target(
    facts: &CheckFactMap,
    site: &ResolvedCallSite,
    node: &super::NodeId,
) -> Option<(PathBuf, CallableId)> {
    let (file, id) = node_callable_key(facts, node)?;
    let ts = super::usable_ts(facts, &file)?;
    let executed = !ts.value_flow.generator_callables.contains(&id)
        || (!ts.value_flow.async_callables.contains(&id)
            && super::usable_ts(facts, &site.file)?
                .value_flow
                .callbacks
                .array_spread_calls
                .contains(&site.offset));
    executed.then_some((file, id))
}
