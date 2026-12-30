use super::super::{CheckFactMap, DepGraph, ResolvedCallSite};
use super::defaults::Entry;
use super::{
    node_callable_key,
    positions::{Position, Positions},
};
use no_mistakes_core::codebase::dependencies::extract::{CallableId, InvocationKind};
use no_mistakes_core::codebase::dependencies::graph::DefaultRun;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

type CallsByEntry<'a> = FxHashMap<Entry, Vec<&'a ResolvedCallSite>>;
type FileCalls<'a> = FxHashMap<&'a Path, FxHashMap<CallableId, CallsByEntry<'a>>>;

pub(super) struct Repetition<'a> {
    positions: &'a Positions,
    exempt_capped: bool,
    roots: FxHashMap<PathBuf, FxHashSet<CallableId>>,
    possible: FxHashMap<PathBuf, FxHashSet<Position>>,
    executed: FxHashMap<PathBuf, FxHashSet<Position>>,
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
            possible: FxHashMap::default(),
            executed: FxHashMap::default(),
        };
        // Index the shared resolved sites by enclosing callable. Passing a
        // function value alone is not evidence that its body runs per item.
        let mut calls = FileCalls::default();
        let mut pending = Vec::new();
        for site in graph.resolved_call_sites() {
            let Some(ts) = super::usable_ts(facts, &site.file) else {
                continue;
            };
            if !site.is_reachable(ts)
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
                    pending.push((file, id, site));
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
                if let (Some(id), Some(entry)) = (site.caller_id, Entry::at(site, ts)) {
                    calls
                        .entry(site.file.as_path())
                        .or_default()
                        .entry(id)
                        .or_default()
                        .entry(entry)
                        .or_default()
                        .push(site);
                }
            }
        }
        // Drain proven paths first. A possible entry must never consume a
        // shared body before a definite caller reaches it.
        let mut uncertain = Vec::new();
        for possible in [false, true] {
            while let Some((file, id, incoming)) = pending.pop() {
                if let Some(entries) = calls
                    .get_mut(file.as_path())
                    .and_then(|ids| ids.get_mut(&id))
                {
                    let mut defer = false;
                    entries.retain(|entry, sites| {
                        match entry.runs(incoming, graph, (&file, id)) {
                            DefaultRun::Skipped => return true,
                            DefaultRun::Possible if !possible => {
                                defer = true;
                                return true;
                            }
                            _ => {}
                        }
                        for &site in sites.iter() {
                            let reached = if possible {
                                &mut result.possible
                            } else {
                                &mut result.executed
                            };
                            reached
                                .entry(file.clone())
                                .or_default()
                                .insert(position(site));
                            pending.extend(
                                site.target_nodes()
                                    .filter_map(|node| eager_target(facts, site, node))
                                    .map(|(file, id)| (file, id, site)),
                            );
                        }
                        false
                    });
                    if defer {
                        uncertain.push((file, id, incoming));
                    }
                }
            }
            pending.append(&mut uncertain);
        }
        result
    }

    pub(super) fn uncertain(&self, site: &ResolvedCallSite) -> bool {
        !self.repeated(site)
            && self
                .possible
                .get(&site.file)
                .is_some_and(|sites| sites.contains(&position(site)))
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
            || self
                .executed
                .get(&site.file)
                .is_some_and(|sites| sites.contains(&position(site)))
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
