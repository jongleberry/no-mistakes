//! Project the sorted call-site table onto distinct callers once per application.
//! The same caller can occupy disjoint ranges when a function contains closures.
use super::site_source_node;
use no_mistakes_core::codebase::dependencies::extract::CallableId;
use no_mistakes_core::codebase::dependencies::graph::{NodeId, ResolvedCallSite};
use no_mistakes_core::fx::{fx_map, FxHashMap, FxHashSet};
use no_mistakes_core::perf_trace::trace;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub(super) type CallerIndex = FxHashMap<PathBuf, FxHashMap<CallableId, NodeId>>;

pub(super) struct Index {
    by_site: Vec<usize>,
    nodes: Vec<NodeId>,
    allowed: Vec<bool>,
    callers: OnceLock<CallerIndex>,
}

impl Index {
    pub(super) fn new(sites: &[ResolvedCallSite], mut matches: impl FnMut(&Path) -> bool) -> Self {
        let mut by_site = Vec::with_capacity(sites.len());
        let mut nodes = Vec::new();
        let mut allowed = Vec::new();
        for file in sites.chunk_by(|a, b| a.file.as_os_str() == b.file.as_os_str()) {
            let include = matches(&file[0].file);
            let mut ids = fx_map();
            for site in file {
                let key = (site.caller.as_deref(), site.caller_id);
                let id = ids.entry(key).or_insert_with(|| {
                    let id = nodes.len();
                    nodes.push(site_source_node(site));
                    allowed.push(include);
                    id
                });
                by_site.push(*id);
            }
        }
        if let Some(observer) = no_mistakes_core::diagnostics::current() {
            observer.increment(
                "test-no-live-repository-scan.source-nodes",
                nodes.len() as u64,
            );
        }
        Self {
            by_site,
            nodes,
            allowed,
            callers: OnceLock::new(),
        }
    }

    pub(super) fn active(&self, reached: &FxHashSet<NodeId>) -> Active<'_> {
        let reachable = self
            .nodes
            .iter()
            .map(|node| reached.contains(node))
            .collect();
        Active {
            index: self,
            reachable,
        }
    }
}

pub(super) struct Active<'a> {
    index: &'a Index,
    reachable: Vec<bool>,
}

impl Active<'_> {
    pub(super) fn node(&self, site: usize) -> &NodeId {
        &self.index.nodes[self.index.by_site[site]]
    }

    pub(super) fn reachable(&self, site: usize) -> bool {
        self.reachable[self.index.by_site[site]]
    }

    pub(super) fn selected(&self, site: usize) -> bool {
        let id = self.index.by_site[site];
        self.reachable[id] && self.index.allowed[id]
    }

    // Registry dispatch adds reachable callers only after scanning all sites.
    pub(super) fn extend(&mut self, extra: &FxHashSet<NodeId>) {
        for (active, node) in self.reachable.iter_mut().zip(&self.index.nodes) {
            *active |= extra.contains(node);
        }
    }

    pub(super) fn callers(&self, sites: &[ResolvedCallSite]) -> &CallerIndex {
        self.index.callers.get_or_init(|| {
            trace("test-no-live-repository-scan.registry.caller-index", || {
                let mut callers: CallerIndex = fx_map();
                for (i, site) in sites.iter().enumerate() {
                    if let Some(id) = site.caller_id {
                        callers
                            .entry(site.file.to_path_buf())
                            .or_default()
                            .entry(id)
                            .or_insert_with(|| self.node(i).clone());
                    }
                }
                callers
            })
        })
    }
}

pub(super) fn record(nodes: &mut FxHashMap<PathBuf, FxHashMap<u32, NodeId>>, node: &NodeId) {
    if let NodeId::Symbol {
        file,
        callable_id: Some(id),
        ..
    } = node
    {
        let path: &Path = file.as_ref();
        let file_nodes = match nodes.get_mut(path) {
            Some(ids) => ids,
            None => nodes.entry(path.to_owned()).or_default(),
        };
        if file_nodes.get(&id.0) != Some(node) {
            file_nodes.insert(id.0, node.clone());
        }
    }
}

#[cfg(test)]
mod tests;
