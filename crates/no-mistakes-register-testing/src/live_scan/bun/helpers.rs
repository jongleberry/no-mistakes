//! A helper inherits registration order from its entry calls, never from
//! comparing byte offsets across files.
use super::mocks::{key, PreloadCall, Target};
use super::preload::Order;
use super::{BTreeMap, Cuts, DepGraph, NodeId, PathBuf};
use no_mistakes_core::codebase::{
    dependencies::graph::{ResolvedCallTarget, TestRuntimeCalls},
    rules::call_policy::site_source_node,
};
use no_mistakes_core::fx::FxHashSet;

pub(super) type Replacements = BTreeMap<Target, Replacement>;

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Replacement {
    before: Vec<NodeId>,
    after: Vec<NodeId>,
    uncertain: Vec<NodeId>,
    opaque: Vec<NodeId>,
}

impl Replacement {
    pub(super) fn record(&mut self, node: &NodeId, order: Order, opaque: bool) {
        if opaque {
            self.opaque.push(node.clone());
        }
        let entries = match order {
            Order::Before => &mut self.before,
            Order::Unknown => &mut self.uncertain,
            Order::After => &mut self.after,
        };
        entries.push(node.clone());
    }
}

impl Cuts {
    pub(in super::super) fn suppress_helpers(
        &self,
        graph: &DepGraph,
        calls: &mut TestRuntimeCalls,
        roots: &[NodeId],
        initializers: &[NodeId],
        tests: &[PathBuf],
    ) -> bool {
        if self.blocked.is_empty() && self.replacements.is_empty() {
            return false;
        }
        let mut gap = false;
        let reached = calls.sources(graph, roots);
        let files: FxHashSet<_> = reached.iter().filter_map(NodeId::as_file).collect();
        let mut sites = BTreeMap::<_, Vec<_>>::new();
        let mut windows = BTreeMap::new();
        let mut timing = BTreeMap::new();
        let mut overrides = BTreeMap::new();
        for file in files {
            if tests.iter().any(|test| test == file) {
                continue;
            }
            for site in graph.call_sites_in_file(file) {
                let ResolvedCallTarget::ModuleExport {
                    export_path,
                    repository_target: Some(repo_target),
                    ..
                } = &site.target
                else {
                    continue;
                };
                let (path, _) = repo_target.as_ref();
                let caller = site_source_node(site);
                if !reached.contains(&caller) {
                    continue;
                }
                let local = key(&self.replacements, path, export_path);
                let preload = key(&self.windows, path, export_path);
                if let Some(window) = self.windows.get(&preload) {
                    let projection = windows
                        .entry(preload.clone())
                        .or_insert_with(|| window.project(graph, calls));
                    let order = projection.order(site, &caller);
                    if order == Order::Before {
                        continue;
                    }
                    // In the registering file the window knows the active factories.
                    // A later opaque mock must not taint a prior literal replacement.
                    let replacement =
                        if site.file.as_ref() == window.file.as_path() && order == Order::After {
                            PreloadCall::Replaced
                        } else {
                            self.preload_call(path, export_path)
                        };
                    if replacement != PreloadCall::Original {
                        let overridden = self.replacements.get(&local).is_some_and(|mock| {
                            overrides
                                .entry(local.clone())
                                .or_insert_with(|| calls.sources(graph, &mock.opaque))
                                .contains(&caller)
                        });
                        if order == Order::Unknown
                            || replacement == PreloadCall::Unknown
                            || overridden
                        {
                            gap = true;
                            if self.probe {
                                continue;
                            }
                        }
                        sites.entry(file).or_default().push(site.offset);
                        continue;
                    }
                }
                let Some(mock) = self.replacements.get(&local) else {
                    continue;
                };
                let (before, after, uncertain) = timing.entry(local.clone()).or_insert_with(|| {
                    let mut before = mock.before.clone();
                    before.extend_from_slice(initializers);
                    (
                        calls.sources(graph, &before),
                        calls.sources(graph, &mock.after),
                        calls.sources(graph, &mock.uncertain),
                    )
                });
                // One real invocation suffices, even when the helper runs again later.
                if before.contains(&caller) {
                    continue;
                }
                if uncertain.contains(&caller) || !after.contains(&caller) || local.1.is_none() {
                    gap = true;
                    if self.probe {
                        continue;
                    }
                }
                sites.entry(file).or_default().push(site.offset);
            }
        }
        calls.suppress_sites(
            graph,
            sites
                .iter()
                .map(|(&file, offsets)| (file, offsets.as_slice())),
        );
        gap
    }
}
