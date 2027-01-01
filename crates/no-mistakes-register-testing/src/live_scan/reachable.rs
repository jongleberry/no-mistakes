//! Call sources a test root executes: its calls plus module scope of everything it imports.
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
    cuts: &super::bun::Cuts,
) -> anyhow::Result<Scope> {
    let mut setup_files: Vec<PathBuf> = setups
        .setup_files()
        .unwrap_or_default()
        .into_iter()
        .collect();
    setup_files.extend_from_slice(&cuts.preloads);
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
    let entries: Vec<_> = root_files.iter().map(NodeId::file).collect();
    let mut test_modules: FxHashSet<_> = if let Some(modules) = cuts.test_modules() {
        modules.iter().cloned().collect()
    } else {
        graph
            .import_sources_excluding(
                &entries,
                None,
                Some(runtime.unwrap_or_else(|| graph.test_runtime_overlay())),
                &cuts.blocked,
            )
            .into_iter()
            .collect()
    };
    for file in root_files {
        test_modules.remove(file);
    }
    let modules: Vec<CallRoot> = test_modules.iter().cloned().map(CallRoot::Module).collect();
    let setup_modules = if cuts.preloads.is_empty() {
        module_files(graph, runtime, &setup_files)
    } else {
        cuts.setup_modules().iter().cloned().collect()
    };
    let mut initializers = graph.expand_call_roots(&modules);
    initializers.extend(
        graph.expand_call_roots(
            &setup_modules
                .iter()
                .cloned()
                .map(CallRoot::Module)
                .collect::<Vec<_>>(),
        ),
    );
    let mut all = roots.to_vec();
    all.extend_from_slice(&initializers);
    all.extend(cuts.factory_roots());
    all.sort();
    all.dedup();
    let mut gate_roots = root_files.to_vec();
    gate_roots.extend(setup_files.iter().cloned());
    if let Some(globals) = setups.global_setup_files() {
        gate_roots.extend(globals);
    }
    let test_closure =
        if cuts.blocked.is_empty() && cuts.test_modules().is_none() && cuts.preloads.is_empty() {
            module_files(graph, runtime, &gate_roots)
        } else {
            // Reuse the imports that survived registration at each load.
            test_modules
                .iter()
                .chain(root_files)
                .chain(&setup_modules)
                .cloned()
                .collect()
        };
    let mut calls = runtime
        .unwrap_or_else(|| graph.test_runtime_overlay())
        .calls(graph, &test_closure, &all);
    // Direct cuts determine which helpers are reachable. Groups with
    // test-local cuts always contain just the registering test.
    if !cuts.sites.is_empty() {
        calls.suppress_sites(graph, [(root_files[0].as_path(), cuts.sites.as_slice())]);
    }
    let gap = cuts.suppress_helpers(graph, &mut calls, &all, &initializers, root_files);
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
        gap,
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
    pub(super) gap: bool,
    pub(super) calls: TestRuntimeCalls,
    pub(super) links: std::sync::Arc<super::links::Links>,
    pub(super) sources: FxHashSet<NodeId>,
    pub(super) files: FxHashSet<PathBuf>,
    /// Test execution sources before config evidence widens the env-write scope.
    pub(super) proof_files: FxHashSet<PathBuf>,
    pub(super) config_files: Option<FxHashSet<PathBuf>>,
    /// Tests, setupFiles, globalSetup and their imports. Bun loads respect registration order.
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
