//! A helper inherits registration order from its entry calls, never from
//! comparing byte offsets across files.
use super::mocks::PreloadCall;
use super::preload::Order;
use super::{BTreeMap, Cuts, DepGraph, NodeId, PathBuf};
use no_mistakes_core::codebase::{
    dependencies::graph::{ResolvedCallTarget, TestRuntimeCalls},
    rules::call_policy::site_source_node,
};
use no_mistakes_core::fx::FxHashSet;

pub(super) type Replacements = BTreeMap<PathBuf, Replacement>;

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Replacement {
    pub exports: Vec<String>,
    pub opaque: bool,
    before: Vec<NodeId>,
    after: Vec<NodeId>,
    uncertain: Vec<NodeId>,
}

impl Replacement {
    pub(super) fn omits(&self, export: &str) -> bool {
        !self.opaque && !self.exports.iter().any(|name| name == export)
    }

    pub(super) fn record(&mut self, node: &NodeId, possible: bool, certain: bool) {
        let entries = if certain {
            &mut self.after
        } else if possible {
            &mut self.uncertain
        } else {
            &mut self.before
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
        for file in files {
            if tests.iter().any(|test| test == file) {
                continue;
            }
            for site in graph.call_sites_in_file(file) {
                let ResolvedCallTarget::ModuleExport {
                    export_path,
                    repository_target: Some((path, _)),
                    ..
                } = &site.target
                else {
                    continue;
                };
                let caller = site_source_node(site);
                if !reached.contains(&caller) {
                    continue;
                }
                if let Some(window) = self.windows.get(path) {
                    let projection = windows
                        .entry(path)
                        .or_insert_with(|| window.project(graph, calls));
                    let order = projection.order(site, &caller);
                    if order == Order::Before {
                        continue;
                    }
                    let replacement = self.preload_call(path, export_path);
                    if replacement != PreloadCall::Original {
                        if order == Order::Unknown || matches!(replacement, PreloadCall::Unknown) {
                            gap = true;
                            if self.probe {
                                continue;
                            }
                        }
                        sites.entry(file).or_default().push(site.offset);
                        continue;
                    }
                }
                let Some(mock) = self.replacements.get(path) else {
                    continue;
                };
                if self.windows.contains_key(path) && mock.omits(export_path) {
                    continue;
                }
                let (before, after, uncertain) = timing.entry(path).or_insert_with(|| {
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
                if uncertain.contains(&caller)
                    || !after.contains(&caller)
                    || !mock.exports.contains(export_path)
                {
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
