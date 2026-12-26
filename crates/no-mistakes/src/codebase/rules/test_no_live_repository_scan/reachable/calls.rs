//! Only replace calls whose import was redirected by the runner. Several
//! occurrences can contribute the same canonical edge, even via different imports.
use super::{DepGraph, EdgeKind, FxHashSet, NodeId, PathBuf};
use crate::codebase::dependencies::graph::{
    CallTraversal, KnownCallTargetRef, ResolvedCallSite, TestRuntimeEdges,
};
use crate::codebase::rules::call_policy::site_source_node;
use crate::fx::FxHashMap;

#[derive(Default)]
pub(crate) struct Calls {
    sites: FxHashMap<usize, Vec<NodeId>>,
    rows: FxHashMap<NodeId, Vec<(NodeId, EdgeKind)>>,
}

impl Calls {
    pub(super) fn new(
        graph: &DepGraph,
        runtime: &TestRuntimeEdges,
        loaded: &FxHashSet<PathBuf>,
    ) -> Self {
        let mut calls = Self::default();
        for (file, imports) in &runtime.call_entries {
            let mut removed = FxHashMap::<NodeId, FxHashSet<NodeId>>::default();
            let mut kept = FxHashMap::<NodeId, FxHashSet<NodeId>>::default();
            for index in graph.call_site_indices(file) {
                let site = &graph.resolved_call_sites()[index];
                let mut redirected = false;
                let mut targets = Vec::new();
                for candidate in site.targets() {
                    let redirect = match candidate.target {
                        KnownCallTargetRef::ModuleExport {
                            specifier,
                            export_path,
                            ..
                        } => imports.get(specifier).map(|entry| (entry, export_path)),
                        _ => None,
                    };
                    let Some((entry, export)) = redirect else {
                        targets.extend(candidate.node.cloned());
                        continue;
                    };
                    redirected = true;
                    // A full mock cuts the entry from this root's load closure.
                    if loaded.contains(entry.as_ref()) {
                        targets.extend(
                            graph
                                .resolve_exported_callable_root(entry, export)
                                .unwrap_or_default(),
                        );
                    }
                }
                let caller = site_source_node(site);
                if redirected {
                    removed
                        .entry(caller.clone())
                        .or_default()
                        .extend(site.target_nodes().cloned());
                    targets.sort();
                    targets.dedup();
                    calls.sites.insert(index, targets);
                }
                kept.entry(caller)
                    .or_default()
                    .extend(calls.targets(index, site).cloned());
            }
            for (caller, old) in removed {
                // Keep synthetic edges and any ordinary occurrence that still
                // calls the mapped function from this same caller.
                let mut nodes = kept.remove(&caller).unwrap_or_default();
                if let Some(neighbors) = graph.dependencies_of_node(&caller) {
                    for (target, kind) in neighbors {
                        if *kind == EdgeKind::Call && !old.contains(target) {
                            nodes.insert(target.clone());
                        }
                    }
                }
                let row = nodes
                    .into_iter()
                    .map(|node| (node, EdgeKind::Call))
                    .collect();
                calls.rows.insert(caller, row);
            }
        }
        calls
    }

    pub(crate) fn targets<'a>(
        &'a self,
        index: usize,
        site: &'a ResolvedCallSite,
    ) -> impl Iterator<Item = &'a NodeId> {
        let replacement = self.sites.get(&index);
        replacement
            .into_iter()
            .flatten()
            .chain(site.target_nodes().filter(move |_| replacement.is_none()))
    }

    pub(crate) fn sources(&self, graph: &DepGraph, roots: &[NodeId]) -> FxHashSet<NodeId> {
        graph.call_source_nodes_with_rows(roots, CallTraversal::Transitive, None, &self.rows)
    }
}
