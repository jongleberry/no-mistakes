use super::PreparedTestPlanRequest;
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::rust_test_facts::{
    materialize_rust_fixture_edges, RustFixtureSeeds,
};
use crate::codebase::dependencies::graph::{DepGraph, GraphFiles, NodeId};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::FxHashSet;
use crate::tests::configured_plan::lockfile_seeds::{
    package_scope::ScopedImporterStart, walks::package_starts,
};
use std::path::Path;

/// Returns `Some(seeds)` when Rust fixture edges can be demand-scoped to the
/// reverse-reachable subset of files for this plan request. Returns `None` for
/// deletions so removed-fixture tracing keeps full edge expansion.
pub(super) fn rust_fixture_seeds(request: &PreparedTestPlanRequest) -> Option<RustFixtureSeeds> {
    if !request.collected.deleted.is_empty() {
        return None;
    }
    let mut nodes: Vec<NodeId> = Vec::new();
    let mut seen: FxHashSet<NodeId> = FxHashSet::default();
    let mut push_file = |path: &Path| {
        let node = NodeId::file(normalize_path(path));
        if seen.insert(node.clone()) {
            nodes.push(node);
        }
    };
    for path in &request.changed_files {
        push_file(path);
    }
    for path in &request.collected.files {
        push_file(path);
    }
    for path in &request.seed_inventory.explicit_inputs {
        push_file(path);
    }
    for entry in &request.args.entrypoints {
        push_file(&request.root.join(entry));
    }
    for symbol in request.args.entrypoint_symbols.iter().flatten() {
        let file = symbol.split_once('#').map_or(symbol.as_str(), |(f, _)| f);
        push_file(&request.root.join(file));
    }
    Some(RustFixtureSeeds { nodes })
}

impl RustFixtureSeeds {
    pub(super) fn materialize(
        mut self,
        request: &PreparedTestPlanRequest,
        files: &GraphFiles,
        graph: &mut DepGraph,
        interner: &PathInterner,
    ) {
        crate::perf_trace::trace("graph.rust_fixture_edges", || {
            let packages = request.package_changes();
            let (_, starts) =
                package_starts(graph, request, &packages, &request.workspace_map, true);
            if starts.iter().any(Vec::is_empty) {
                // An untraceable package cannot justify pruning any fixture.
                self.nodes = files.all().iter().map(NodeId::file).collect();
            } else {
                for start in starts.into_iter().flatten() {
                    match start {
                        ScopedImporterStart::Direct(nodes) => self.nodes.extend(nodes),
                        ScopedImporterStart::Prefixed(entries) => self
                            .nodes
                            .extend(entries.into_iter().map(|(_, importer, _)| importer)),
                    }
                }
            }
            materialize_rust_fixture_edges(
                graph,
                &request.root,
                files.all(),
                &self,
                &request.sources,
                interner,
            );
        });
    }
}
