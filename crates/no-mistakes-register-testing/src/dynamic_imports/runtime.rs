use no_mistakes_core::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(crate) type Runtime<'a> = Option<(
    &'a no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges,
    &'a dashmap::DashSet<PathBuf>,
)>;

pub(crate) fn runtime_deps(
    graph: &DepGraph,
    runtime: Runtime<'_>,
    target: PathBuf,
    file_universe: Option<&no_mistakes_core::fx::PathSet>,
) -> Vec<PathBuf> {
    runtime_deps_with_cuts(graph, runtime, target, file_universe, None)
}

pub(crate) fn runtime_deps_excluding_mocks(
    graph: &DepGraph,
    runtime: Runtime<'_>,
    target: PathBuf,
    file_universe: Option<&no_mistakes_core::fx::PathSet>,
    mocks: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    runtime_deps_with_cuts(graph, runtime, target, file_universe, Some(mocks))
}

fn runtime_deps_with_cuts(
    graph: &DepGraph,
    runtime: Runtime<'_>,
    target: PathBuf,
    file_universe: Option<&no_mistakes_core::fx::PathSet>,
    mocks: Option<&HashSet<PathBuf>>,
) -> Vec<PathBuf> {
    let allowed = [
        EdgeKind::Import,
        EdgeKind::DynamicImport,
        EdgeKind::Require,
        EdgeKind::WorkspaceImport,
    ]
    .into();
    let roots = [NodeId::file(&target)];
    let files: Vec<_> = graph
        .test_runtime_deps(runtime.map(|r| r.0), &roots, &allowed, file_universe, mocks)
        .into_iter()
        .filter_map(|entry| entry.node.as_file().map(Path::to_path_buf))
        .collect();
    if let Some((edges, gaps)) = runtime {
        for path in std::iter::once(&target).chain(&files) {
            if edges.uncertain.contains(path) {
                gaps.insert(path.clone());
            }
        }
    }
    files
}

pub(in super::super) fn resolve_loads(
    specifiers: &[String],
    file: &Path,
    resolver: &dyn no_mistakes_core::codebase::ts_resolver::ImportResolution,
    files: &no_mistakes_core::codebase::dependencies::graph::GraphFiles,
    runtime: &no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges,
) -> HashSet<PathBuf> {
    let mut targets = HashSet::new();
    for specifier in specifiers {
        let source = super::standalone::resolve_one(specifier, file, resolver, Some(files));
        targets.extend(
            runtime
                .entries_for(&source, specifier)
                .map(Path::to_path_buf),
        );
        targets.insert(source);
    }
    targets
}
