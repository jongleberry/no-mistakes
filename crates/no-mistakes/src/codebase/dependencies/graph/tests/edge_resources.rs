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

#[test]
fn resource_only_graph_keeps_jest_mapped_manual_mocks_without_imports() {
    use crate::codebase::test_discovery::TestRunner;
    use crate::integration_tests::test_config::jest::mapper::expand_root_dir_in_value;
    use crate::integration_tests::types::ModuleNameMapping;
    use no_mistakes_invocation::RepoPath;

    let saved = fixture("jest-mapped-manual-mock");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let config = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let plan = GraphBuildPlan::from_allowed(Some(&[EdgeKind::Resource].into()));
    assert!(!plan.imports);
    let mut project = runner_project(
        TestRunner::Jest,
        "primary",
        "config.json",
        Some("."),
        "*.test.ts",
        &root,
    );
    project.setups.clear();
    project.tests = ["primary.test.ts", "sprig.test.ts", "plain.test.ts"]
        .map(|name| RepoPath::resolve_os_path(&root, name))
        .to_vec();
    bind_test_mapper(
        &mut project,
        &root,
        ModuleNameMapping {
            pattern: "^@src/(.*)$".to_owned(),
            replacements: vec![expand_root_dir_in_value("<rootDir>/src/$1", &root)],
            require_from: None,
            resource_site: None,
        },
    );
    let graph = DepGraph::build_with_plan(&root, &config, plan)
        .unwrap()
        .with_vitest_setup_projects(vec![project]);
    let file = |name: &str| NodeId::file(RepoPath::resolve_os_path(&root, name));
    for test in ["primary.test.ts", "sprig.test.ts"] {
        let edges = graph.dependencies_of_node(&file(test)).unwrap();
        assert_eq!(edges.len(), 2, "{test}: {edges:?}");
        for mock in ["src/__mocks__/clock.ts", "src/__mocks__/clock.js"] {
            assert!(
                edges.contains(&(file(mock), EdgeKind::Resource)),
                "{test}: {mock}"
            );
        }
    }
    assert!(graph
        .dependencies_of_node(&file("plain.test.ts"))
        .is_none_or(|edges| edges.is_empty()));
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
        ResourceResolvers {
            links: None,
            module_urls: &module_urls,
            session: &crate::codebase::analysis_session::AnalysisSession::disabled(),
        },
    )
    .0
}

#[test]
fn resource_only_graph_keeps_configured_snapshot_owner_edges() {
    let saved = fixture("external-snapshot-owner");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let config = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let plan = GraphBuildPlan::from_allowed(Some(&[EdgeKind::Resource].into()));
    assert!(!plan.tests);
    let graph = DepGraph::build_with_plan(&root, &config, plan).unwrap();
    let file = |name: &str| {
        NodeId::file(no_mistakes_invocation::RepoPath::resolve_os_path(
            &root, name,
        ))
    };
    for (name, expected) in [("reader", true), ("excluded", false)] {
        let owner = file(&format!("{name}.test.ts"));
        let snapshot = file(&format!("__snapshots__/{name}.test.ts.snap"));
        let found = graph
            .dependencies_of_node(&owner)
            .is_some_and(|edges| edges.contains(&(snapshot, EdgeKind::Resource)));
        assert_eq!(found, expected, "{name}");
    }
}

#[test]
fn adjacent_mock_paths_keeps_exact_json_without_duplicates() {
    assert!(adjacent_mock_paths(Path::new("")).is_empty());
    assert_eq!(
        adjacent_mock_paths(Path::new("dir/meadow.json")),
        [PathBuf::from("dir/__mocks__/meadow.json")]
    );
    for target in ["dir/meadow.ts", "dir/meadow.js"] {
        let candidates = adjacent_mock_paths(Path::new(target));
        let unique: HashSet<_> = candidates.iter().collect();
        let file_name = Path::new(target).file_name().unwrap();
        assert_eq!(
            candidates.first(),
            Some(&Path::new("dir/__mocks__").join(file_name)),
            "{target}"
        );
        assert_eq!(
            candidates.len(),
            crate::codebase::ts_source::TS_JS_EXTENSIONS.len(),
            "{target}"
        );
        assert_eq!(unique.len(), candidates.len(), "{target}: {candidates:?}");
        assert!(
            !candidates.contains(&PathBuf::from("dir/__mocks__/meadow.json")),
            "{target}"
        );
    }
}

#[test]
fn resource_only_graph_retains_json_manual_mock_edges_and_ts_precedence() {
    use crate::codebase::test_discovery::TestRunner;
    use crate::integration_tests::test_config::jest::mapper::expand_root_dir_in_value;
    use crate::integration_tests::types::ModuleNameMapping;
    use no_mistakes_invocation::RepoPath;

    let saved = fixture("json-manual-mock");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let config = TsConfig {
        dir: root.clone(),
        paths: Vec::new(),
        paths_dir: root.clone(),
        base_url: None,
    };
    let plan = GraphBuildPlan::from_allowed(Some(&[EdgeKind::Resource].into()));
    assert!(!plan.imports);
    let mut project = runner_project(
        TestRunner::Jest,
        "jest",
        "jest.config.json",
        Some("."),
        "*.test.ts",
        &root,
    );
    project.setups.clear();
    project.tests = [
        "alder-jest.test.ts",
        "birch-jest.test.ts",
        "cedar-jest.test.ts",
        "hazel-jest.test.ts",
        "larch-jest.test.ts",
    ]
    .map(|name| RepoPath::resolve_os_path(&root, name))
    .to_vec();
    bind_test_mapper(
        &mut project,
        &root,
        ModuleNameMapping {
            pattern: "^@catalog/(.*)$".to_owned(),
            replacements: vec![expand_root_dir_in_value("<rootDir>/mapped/$1", &root)],
            require_from: None,
            resource_site: None,
        },
    );
    let graph = DepGraph::build_with_plan(&root, &config, plan)
        .unwrap()
        .with_vitest_setup_projects(vec![project]);
    let file = |name: &str| NodeId::file(RepoPath::resolve_os_path(&root, name));
    for (owner, mock) in [
        ("alder-jest.test.ts", "__mocks__/meadow.json"),
        ("alder-vitest.test.ts", "__mocks__/meadow.json"),
        ("birch-jest.test.ts", "__mocks__/meadow.ts"),
        ("birch-vitest.test.ts", "__mocks__/meadow.ts"),
        ("larch-jest.test.ts", "mapped/__mocks__/pebble.json"),
    ] {
        let edges = graph.dependencies_of_node(&file(owner)).unwrap();
        assert_eq!(
            edges,
            [(file(mock), EdgeKind::Resource)].as_slice(),
            "{owner}"
        );
    }
    for control in [
        "cedar-jest.test.ts",
        "cedar-vitest.test.ts",
        "hazel-jest.test.ts",
        "hazel-vitest.test.ts",
    ] {
        assert!(
            graph
                .dependencies_of_node(&file(control))
                .is_none_or(|edges| edges.is_empty()),
            "{control}"
        );
    }
}

fn bind_test_mapper(
    project: &mut VitestSetupProject,
    root: &Path,
    mapping: crate::integration_tests::types::ModuleNameMapping,
) {
    use crate::codebase::ts_resolver::ScopedImportResolver;
    use crate::integration_tests::test_config::jest::mapper::ModuleNameMapperResolver;

    let files = crate::codebase::ts_source::discover_visible_paths(root);
    let catalog = TsConfigCatalog::from_visible(root, &[root.to_path_buf()], &files);
    let visible = files.into_iter().collect::<crate::fx::PathSet>();
    let resolver = ScopedImportResolver::from_visible(&catalog, &visible);
    project.module_name_mapper = ModuleNameMapperResolver::new(&resolver, &[mapping])
        .unwrap()
        .bind_for_graph(&root.join("jest.config.js"));
}

#[test]
fn bun_html_read_failure_keeps_script_targets_unknown() {
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::dependencies::graph::html_scripts;

    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/bun-resource-forms/fixture");
    let copy = crate::test_support::materialize_saved_fixture(&saved);
    let root = copy.path().canonicalize().unwrap();
    let page = root.join("urls.html");
    let scripts = [root.join("query.ts")];
    let session = AnalysisSession::disabled();

    // Simulate a page disappearing between discovery and the first read.
    // The session must retain that failure even if the page reappears.
    let moved = root.join("moved.html");
    std::fs::rename(&page, &moved).unwrap();
    assert_eq!(html_scripts::targets(&page, &scripts, &session), None);
    std::fs::rename(&moved, &page).unwrap();
    assert_eq!(html_scripts::targets(&page, &scripts, &session), None);
    assert_eq!(
        html_scripts::targets(&page, &scripts, &AnalysisSession::disabled()),
        Some(scripts.to_vec())
    );
}
