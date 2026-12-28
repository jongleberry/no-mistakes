//! Call sources a Vitest root executes: its calls plus module scope of everything it imports.
use no_mistakes_core::codebase::dependencies::graph::{
    CallRoot, DepGraph, EdgeKind, NodeId, TestRuntimeCalls,
};
use no_mistakes_core::fx::FxHashSet;
use std::collections::HashSet;
use std::path::PathBuf;

pub(super) fn sources(
    graph: &DepGraph,
    roots: &[NodeId],
    root_files: &[PathBuf],
    graph_files: &[PathBuf],
    setups: &super::owned::setups::ConfiguredSetups,
) -> anyhow::Result<Scope> {
    let setup_files: Vec<PathBuf> = setups
        .setup_files()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let config_roots = setups
        .config_files()
        .map(|files| files.into_iter().collect::<Vec<_>>());
    let runtime = setups.runtime.as_deref();
    let required: Vec<NodeId> = root_files
        .iter()
        .chain(&setup_files)
        .chain(config_roots.iter().flatten())
        .chain(setups.global_setup_files().iter().flatten())
        .map(NodeId::file)
        .collect();
    no_mistakes_core::codebase::rules::graph_source_prerequisites::require_sources(
        super::RULE_ID,
        graph,
        &required,
        None,
        Some(runtime.unwrap_or_else(|| graph.test_runtime_overlay())),
    )?;
    // Each imported module runs its top level unless the root mocks it.
    let mut test_modules = module_files(graph, runtime, root_files);
    for file in root_files {
        test_modules.remove(file);
    }
    let modules: Vec<CallRoot> = test_modules.iter().cloned().map(CallRoot::Module).collect();
    let setup_modules = module_files(graph, runtime, &setup_files);
    let mut all = roots.to_vec();
    all.extend(graph.expand_call_roots(&modules));
    all.extend(
        graph.expand_call_roots(
            &setup_modules
                .iter()
                .cloned()
                .map(CallRoot::Module)
                .collect::<Vec<_>>(),
        ),
    );
    all.sort();
    all.dedup();
    let mut gate_roots = root_files.to_vec();
    gate_roots.extend(setup_files.iter().cloned());
    if let Some(globals) = setups.global_setup_files() {
        gate_roots.extend(globals);
    }
    let test_closure = module_files(graph, runtime, &gate_roots);
    let calls = runtime
        .unwrap_or_else(|| graph.test_runtime_overlay())
        .calls(graph, &test_closure, &all);
    // Keep called functions available for the vi.mock parameter-provenance advisory.
    let sources = calls.sources(graph, &all);
    let mut files: FxHashSet<PathBuf> = root_files.iter().cloned().collect();
    files.extend(test_modules);
    files.extend(setup_modules);
    files.extend(
        sources
            .iter()
            .filter_map(NodeId::as_file)
            .map(std::path::Path::to_path_buf),
    );
    let mut proof_files = files.clone();
    proof_files.extend(test_closure.iter().cloned());
    let config_files = config_roots
        .as_ref()
        .map(|configs| module_files(graph, runtime, configs));
    if let Some(configs) = &config_files {
        files.extend(configs.iter().cloned());
    } else {
        files.extend(graph_files.iter().cloned());
    }
    Ok(Scope {
        calls,
        links: Default::default(),
        sources,
        files,
        proof_files,
        config_files,
        test_closure,
        gate_roots,
    })
}

pub(super) struct Scope {
    pub(super) calls: TestRuntimeCalls,
    pub(super) links: std::sync::Arc<super::links::Links>,
    pub(super) sources: FxHashSet<NodeId>,
    pub(super) files: FxHashSet<PathBuf>,
    /// Test execution sources before config evidence widens the env-write scope.
    pub(super) proof_files: FxHashSet<PathBuf>,
    pub(super) config_files: Option<FxHashSet<PathBuf>>,
    /// Test files, `setupFiles`, `globalSetup`, and their import closure.
    pub(super) test_closure: FxHashSet<PathBuf>,
    /// Those roots before `test_closure` follows their imports.
    pub(super) gate_roots: Vec<PathBuf>,
}

pub(super) fn module_files(
    graph: &DepGraph,
    runtime: Option<&no_mistakes_core::codebase::dependencies::graph::TestRuntimeEdges>,
    roots: &[PathBuf],
) -> FxHashSet<PathBuf> {
    let entries: Vec<NodeId> = roots.iter().map(NodeId::file).collect();
    let projection = runtime.unwrap_or_else(|| graph.test_runtime_overlay());
    graph
        .import_sources_with_projection(&entries, None, Some(projection))
        .into_iter()
        .collect()
}

pub(super) fn load_kinds() -> HashSet<EdgeKind> {
    [
        EdgeKind::Import,
        EdgeKind::WorkspaceImport,
        EdgeKind::Require,
        EdgeKind::ConditionalRequire,
        EdgeKind::DynamicImport,
        EdgeKind::ConditionalDynamicImport,
    ]
    .into()
}
