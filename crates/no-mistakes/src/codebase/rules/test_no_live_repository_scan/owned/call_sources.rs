use super::{DepGraph, FxHashMap, NodeId, PathBuf, ResolvedCallSite};
use crate::codebase::rules::call_policy::site_source_node;
use std::cell::OnceCell;
use std::ops::Range;

type Run = (NodeId, Range<usize>);

// Only the source identity is invariant across Vitest setups. Resolve targets
// and reachability against the active projection on every ownership pass.
pub(in super::super) struct CallSources<'a> {
    sites: &'a [ResolvedCallSite],
    runs: OnceCell<Vec<Run>>,
}

impl<'a> CallSources<'a> {
    pub(in super::super) fn new(graph: &'a DepGraph) -> Self {
        Self {
            sites: graph.resolved_call_sites(),
            runs: OnceCell::new(),
        }
    }

    pub(super) fn runs(&self) -> &[Run] {
        self.runs.get_or_init(|| group(self.sites))
    }
}

fn group(sites: &[ResolvedCallSite]) -> Vec<Run> {
    let mut start = 0;
    sites
        .chunk_by(|a, b| a.file == b.file && a.caller_id == b.caller_id && a.caller == b.caller)
        .map(|chunk| {
            let range = start..start + chunk.len();
            start = range.end;
            (site_source_node(&chunk[0]), range)
        })
        .collect()
}

pub(super) fn record(nodes: &mut FxHashMap<PathBuf, FxHashMap<u32, NodeId>>, node: &NodeId) {
    if let NodeId::Symbol {
        file,
        callable_id: Some(id),
        ..
    } = node
    {
        let path: &std::path::Path = file.as_ref();
        if let Some(ids) = nodes.get_mut(path) {
            ids.insert(id.0, node.clone());
        } else {
            nodes
                .entry(path.to_owned())
                .or_default()
                .insert(id.0, node.clone());
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
