use super::*;

fn fixture(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join("test-plan")
        .join(path)
}

#[path = "../edge_resources_tests/diagnostics.rs"]
mod diagnostics;
#[path = "../edge_resources_tests/emitted_urls.rs"]
mod emitted_urls;
#[path = "../edge_resources_tests/factory_constructors.rs"]
mod factory_constructors;
#[path = "../edge_resources_tests/literal_directories.rs"]
mod literal_directories;
#[path = "../edge_resources_tests/reachability.rs"]
mod reachability;
#[path = "../edge_resources_tests/resolution.rs"]
mod resolution;
#[path = "../edge_resources_tests/resolution_globs.rs"]
mod resolution_globs;

#[test]
fn resource_only_graph_retains_manual_mock_edges_without_test_correspondence() {
    let saved = fixture("nested-manual-mocks");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let config = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let allowed = [EdgeKind::Resource].into();
    let plan = GraphBuildPlan::from_allowed(Some(&allowed));
    assert!(!plan.tests);
    let graph = DepGraph::build_with_plan(&root, &config, plan).unwrap();
    let file = |name: &str| {
        NodeId::file(no_mistakes_invocation::RepoPath::resolve_os_path(
            &root, name,
        ))
    };
    for owner in ["fern.test.ts", "reed.test.ts", "moss.test.ts"] {
        let edges = graph.dependencies_of_node(&file(owner)).unwrap();
        assert_eq!(edges.len(), 2, "{owner}: {edges:?}");
        for mock in ["__mocks__/clock.js", "__mocks__/clock.ts"] {
            assert!(edges.contains(&(file(mock), EdgeKind::Resource)), "{owner}");
        }
    }
    for owner in ["birch.test.ts", "ash.test.ts"] {
        assert!(graph
            .dependencies_of_node(&file(owner))
            .is_none_or(|edges| edges.is_empty()));
    }
}

fn collect_resource_edges(
    root: &Path,
    files: &[PathBuf],
    facts: &dyn TsFactLookup,
    candidates: &[PathBuf],
    interner: &PathInterner,
) -> (Vec<Edge>, ResourceEdgeDetails, Vec<ResourceGraphDiagnostic>) {
    let config = TsConfig {
        dir: root.to_path_buf(),
        paths: Vec::new(),
        paths_dir: root.to_path_buf(),
        base_url: None,
    };
    let workspace = Default::default();
    let module_urls = |importer: &Path, call: &ResourceCall| {
        module_url_candidates(call, importer, &ImportResolver::new(&config), &workspace)
    };
    collect_timed_resource_edges(
        root,
        files,
        facts,
        candidates,
        interner,
        false,
        &module_urls,
    )
    .0
}
