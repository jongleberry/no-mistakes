#[test]
fn vitest_setup_edges_are_lazy_and_connect_setup_dependencies_to_tests() {
    let setup = p("/repo/test/setup.ts");
    let helper = p("/repo/test/setup-helper.ts");
    let test = p("/repo/src/widget.test.ts");
    let graph = from_raw_maps(
        p("/repo"),
        raw_fwd(&[
            ("/repo/test/setup.ts", &["/repo/test/setup-helper.ts"]),
            ("/repo/src/widget.test.ts", &[]),
        ]),
        raw_rev(&[("/repo/test/setup-helper.ts", &["/repo/test/setup.ts"])]),
    )
    .with_vitest_setup_projects(vec![VitestSetupProject {
        runner: crate::codebase::test_discovery::TestRunner::Vitest,
        config: Some("vitest.config.ts".to_string()),
        scope: Some(".".to_string()),
        filter: crate::codebase::test_discovery::compile_project_filter(
            &crate::integration_tests::types::ConfigProject {
                config: Some("vitest.config.ts".to_string()),
                run_config: None,
                workspace: false,
                policy_name: None,
                runner_project_arg: None,
                scope: Some(".".to_string()),
                include: vec!["src/**/*.test.ts".to_string()],
                exclude: Vec::new(),
                jest: None,
                directory_fallback: None,
                declared_deadlines: Default::default(),
                unproven_include: Vec::new(),
                any_folder: Default::default(),
                matcher_warnings: Vec::new(),
                vitest_conditions: Default::default(),
                jest_environment: Default::default(),
                runtime_aliases: Default::default(),
        unread_vitest_aliases: Vec::new(),
                additional_suites: Vec::new(),
                vitest_concurrent: false,
                playwright_storage_state: None,
                playwright_patterns: None,
                playwright_dependencies: Vec::new(),
                playwright_name_unresolved: false,
                vitest_setup: Vec::new(),
        module_name_mapper: Vec::new(),
            },
        )
        .unwrap(),
        tests: Vec::new(),
        any_folder_tests: Default::default(),
        playwright_setup: None,
        storage_state: None,
        runner_project: None,
        needs_confirmation: false,
        setups: vec![(setup.clone(), VitestSetupField::SetupFiles)],
        module_name_mapper: Vec::new(),
        alias_replacements: Vec::new(),
        linked_tests: Default::default(),
        jest_docblock: None,
    }]);

    assert!(!graph.vitest_setup_edges_materialized());
    assert_eq!(
        graph.dependents_of_node(&NodeId::file(setup.clone())).unwrap(),
        vec![(
            NodeId::file(test.clone()),
            EdgeKind::VitestSetup(VitestSetupField::SetupFiles),
        )],
    );
    assert!(graph.vitest_setup_edges_materialized());

    let impacted = graph.dependents_of(&[NodeId::file(helper)], None, None);
    assert!(
        impacted
            .iter()
            .any(|entry| entry.node == NodeId::file(test.clone()))
    );
}

#[test]
fn vitest_setup_edges_keep_explicit_non_indexable_project_matches() {
    let test = p("/repo/contracts/widget.snapshot");
    let setup = p("/repo/setup/contracts.ts");
    let mut project = vitest_project("contracts", Some("."), "contracts/**/*.snapshot", &setup);
    project.tests = vec![test.clone()];
    let graph = from_typed_maps(p("/repo"), EdgeMap::default(), EdgeMap::default())
        .with_vitest_setup_projects(vec![project]);

    assert_eq!(
        graph.dependents_of_node(&NodeId::file(setup)).unwrap(),
        vec![(
            NodeId::file(test),
            EdgeKind::VitestSetup(VitestSetupField::SetupFiles),
        )],
    );
}

#[test]
fn vitest_setup_edge_detail_and_sort_key_are_stable() {
    let setup = EdgeKind::VitestSetup(VitestSetupField::GlobalSetup);
    assert_eq!(setup.as_str(), "vitest-setup");
    assert_eq!(setup.detail(), Some("globalSetup"));
    assert_eq!(setup.sort_key(), (36, 1));
}

#[test]
fn edge_kind_sort_keys_preserve_resource_order_and_append_vitest() {
    let kinds = [
        EdgeKind::Import,
        EdgeKind::TypeImport,
        EdgeKind::DynamicImport,
        EdgeKind::RouteImport,
        EdgeKind::Require,
        EdgeKind::TestOf,
        EdgeKind::RouteRef,
        EdgeKind::QueueEnqueue,
        EdgeKind::QueueWorker,
        EdgeKind::RouteTest,
        EdgeKind::Layout,
        EdgeKind::MarkdownLink,
        EdgeKind::WorkspaceImport,
        EdgeKind::PackageDependency,
        EdgeKind::CiInvocation,
        EdgeKind::HttpCall,
        EdgeKind::ProcessSpawn,
        EdgeKind::AssetImport,
        EdgeKind::Resource,
        EdgeKind::ReactRender,
        EdgeKind::Selector,
        EdgeKind::SwiftImport,
        EdgeKind::SwiftReference,
        EdgeKind::SwiftPackageDependency,
        EdgeKind::DotnetUsing,
        EdgeKind::DotnetReference,
        EdgeKind::DotnetProjectDependency,
        EdgeKind::TerraformReference,
        EdgeKind::TerraformModuleRef,
        EdgeKind::TerraformOutputRef,
        EdgeKind::WorkflowJob,
        EdgeKind::WorkflowStep,
        EdgeKind::WorkflowNeeds,
        EdgeKind::WorkflowUses,
        EdgeKind::WorkflowRun,
        EdgeKind::WorkflowArtifact,
        EdgeKind::VitestSetup(VitestSetupField::SetupFiles),
        EdgeKind::VitestSetup(VitestSetupField::GlobalSetup),
    ];
    let keys: Vec<_> = kinds.into_iter().map(EdgeKind::sort_key).collect();
    assert_eq!(
        keys,
        (0..=36)
            .map(|key| (key, 0))
            .chain([(36, 1)])
            .collect::<Vec<_>>()
    );
}

#[test]
fn vitest_setup_prefers_nested_owner_without_suppressing_unscoped_owner() {
    let test = p("/repo/src/nested/widget.test.ts");
    let root_setup = p("/repo/setup/root.ts");
    let nested_setup = p("/repo/setup/nested.ts");
    let unscoped_setup = p("/repo/setup/unscoped.ts");
    let graph = from_typed_maps(
        p("/repo"),
        [
            (NodeId::file(test.clone()), Vec::new()),
            (NodeId::module("vitest"), Vec::new()),
        ]
        .into_iter()
        .collect(),
        EdgeMap::default(),
    )
    .with_vitest_setup_projects(vec![
        vitest_project("root", Some("src"), "src/**/*.test.ts", &root_setup),
        vitest_project(
            "nested",
            Some("src/nested"),
            "src/nested/**/*.test.ts",
            &nested_setup,
        ),
        vitest_project(
            "unscoped",
            None,
            "src/nested/**/*.test.ts",
            &unscoped_setup,
        ),
    ]);

    assert_eq!(
        graph.dependencies_of_node(&NodeId::file(test)).unwrap(),
        vec![
            (
                NodeId::file(nested_setup),
                EdgeKind::VitestSetup(VitestSetupField::SetupFiles),
            ),
            (
                NodeId::file(unscoped_setup),
                EdgeKind::VitestSetup(VitestSetupField::SetupFiles),
            ),
        ],
    );
}

#[test]
fn vitest_setup_root_scope_is_an_ancestor_of_nested_projects() {
    let test = p("/repo/src/widget.test.ts");
    let root_setup = p("/repo/setup/root.ts");
    let nested_setup = p("/repo/setup/nested.ts");
    let graph = from_typed_maps(
        p("/repo"),
        [
            (NodeId::file(test.clone()), Vec::new()),
            (NodeId::module("vitest"), Vec::new()),
        ]
        .into_iter()
        .collect(),
        EdgeMap::default(),
    )
    .with_vitest_setup_projects(vec![
        vitest_project("root", Some("."), "src/**/*.test.ts", &root_setup),
        vitest_project("nested", Some("src"), "src/**/*.test.ts", &nested_setup),
    ]);

    assert_eq!(
        graph.dependencies_of_node(&NodeId::file(test)).unwrap(),
        vec![(
            NodeId::file(nested_setup),
            EdgeKind::VitestSetup(VitestSetupField::SetupFiles),
        )],
    );
}

fn vitest_project(
    config: &str,
    scope: Option<&str>,
    include: &str,
    setup: &Path,
) -> VitestSetupProject {
    runner_project(
        crate::codebase::test_discovery::TestRunner::Vitest,
        config,
        "config.ts",
        scope,
        include,
        setup,
    )
}

fn runner_project(
    runner: crate::codebase::test_discovery::TestRunner,
    config: &str,
    ext: &str,
    scope: Option<&str>,
    include: &str,
    setup: &Path,
) -> VitestSetupProject {
    let project = crate::integration_tests::types::ConfigProject {
        config: Some(format!("{config}.{ext}")),
        run_config: None,
        workspace: false,
        policy_name: None,
        runner_project_arg: None,
        scope: scope.map(str::to_string),
        include: vec![include.to_string()],
        exclude: Vec::new(),
        jest: None,
        directory_fallback: None,
        declared_deadlines: Default::default(),
        unproven_include: Vec::new(),
        any_folder: Default::default(),
        matcher_warnings: Vec::new(),
        vitest_conditions: Default::default(),
        jest_environment: Default::default(),
        runtime_aliases: Default::default(),
        unread_vitest_aliases: Vec::new(),
        additional_suites: Vec::new(),
        vitest_concurrent: false,
        playwright_storage_state: None,
        playwright_patterns: None,
        playwright_dependencies: Vec::new(),
        playwright_name_unresolved: false,
        vitest_setup: Vec::new(),
        module_name_mapper: Vec::new(),
    };
    VitestSetupProject {
        runner,
        config: project.config.clone(),
        scope: project.scope.clone(),
        filter: crate::codebase::test_discovery::compile_project_filter(&project)
            .unwrap(),
        tests: Vec::new(),
        any_folder_tests: Default::default(),
        playwright_setup: None,
        storage_state: None,
        runner_project: None,
        needs_confirmation: false,
        setups: vec![(setup.to_path_buf(), VitestSetupField::SetupFiles)],
        module_name_mapper: Vec::new(),
        alias_replacements: Vec::new(),
        linked_tests: Default::default(),
        jest_docblock: None,
    }
}

#[test]
fn setup_scope_dominance_is_isolated_per_runner_in_both_nesting_orders() {
    use crate::codebase::test_discovery::TestRunner;
    let test = p("/repo/unit/shared.test.ts");
    let outer_setup = p("/repo/outer.ts");
    let inner_setup = p("/repo/inner.ts");

    for (outer, inner) in [
        (TestRunner::Bun, TestRunner::Vitest),
        (TestRunner::Vitest, TestRunner::Bun),
    ] {
        let graph = from_typed_maps(
            p("/repo"),
            [(NodeId::file(test.clone()), Vec::new())]
                .into_iter()
                .collect(),
            EdgeMap::default(),
        )
        .with_vitest_setup_projects(vec![
            runner_project(outer, "outer", "cfg", Some("."), "unit/**/*.test.ts", &outer_setup),
            runner_project(inner, "inner", "cfg", Some("unit"), "unit/**/*.test.ts", &inner_setup),
        ]);
        let deps = graph.dependencies_of_node(&NodeId::file(test.clone())).unwrap();
        assert!(
            deps.contains(&(NodeId::file(outer_setup.clone()), EdgeKind::VitestSetup(VitestSetupField::SetupFiles))),
            "outer {outer:?} suppressed by inner {inner:?}: {deps:?}"
        );
        assert!(
            deps.contains(&(NodeId::file(inner_setup.clone()), EdgeKind::VitestSetup(VitestSetupField::SetupFiles))),
            "inner {inner:?} missing with outer {outer:?}: {deps:?}"
        );
    }

    let same_runner = from_typed_maps(
        p("/repo"),
        [(NodeId::file(test.clone()), Vec::new())]
            .into_iter()
            .collect(),
        EdgeMap::default(),
    )
    .with_vitest_setup_projects(vec![
        runner_project(TestRunner::Bun, "root-bunfig", "toml", Some("."), "**/*.test.ts", &outer_setup),
        runner_project(TestRunner::Bun, "unit/bunfig", "toml", Some("unit"), "unit/**/*.test.ts", &inner_setup),
    ]);
    assert_eq!(
        same_runner.dependencies_of_node(&NodeId::file(test)).unwrap(),
        vec![(
            NodeId::file(inner_setup),
            EdgeKind::VitestSetup(VitestSetupField::SetupFiles),
        )],
    );
}

#[test]
fn runner_candidates_are_probed_once_per_visibility_scope() {
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::dependencies::extract::ImportKind;
    use crate::diagnostics::InvocationObserver;
    use crate::integration_tests::test_config::jest::mapper::BoundMapper;

    let (root, resolver) = condition_project();
    let mapper = BoundMapper::Vitest(std::sync::Arc::new(resolver));
    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let package = root.join("packages/lib");
    let target = package.join("default.js");
    let mut files = super::GraphFiles::from_files(Vec::new());
    let resolve = |files: &super::GraphFiles, source: &str| {
        files.runner_targets(
            &package.join(source),
            &mapper,
            "#tool",
            ImportKind::Static,
            &session,
        )
    };
    let probes = || observer.snapshot().work["graph.runner_candidate_lookups"];

    assert!(resolve(&files, "tool.js").is_empty());
    let misses = probes();
    assert!(misses > 1);
    assert!(resolve(&files, "client.js").is_empty());
    assert_eq!(probes(), misses);

    assert!(files.add_explicit_root(&target));
    for source in ["tool.js", "client.js"] {
        assert_eq!(resolve(&files, source), std::slice::from_ref(&target));
    }
    assert_eq!(probes(), misses + 1);
}

fn condition_project() -> (PathBuf, crate::codebase::workspace_resolution::VitestResolver) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/vitest-conditions-projects"),
    );
    let manifests = [
        root.join("package.json"),
        root.join("packages/lib/package.json"),
    ];
    let workspace =
        crate::codebase::workspaces::load_indexed_from_files(&root, &manifests).unwrap();
    (root, workspace.vitest_resolver(&[], false, false).unwrap())
}

#[test]
fn vitest_condition_ownership_skips_idle_projects_but_preserves_nested_owners() {
    use crate::integration_tests::test_config::jest::mapper::BoundMapper;
    let (_, resolver) = condition_project();
    let setup = p("/repo/setup.ts");
    let idle = |scope: &str| {
        let pattern = format!("{scope}/**/*.test.ts");
        let mut project = vitest_project(scope, Some(scope), &pattern, &setup);
        project.setups.clear();
        project.module_name_mapper =
            vec![BoundMapper::Vitest(std::sync::Arc::new(resolver.clone()))];
        project
    };
    let graph = from_typed_maps(
        p("/repo"),
        [
            (NodeId::file(p("/repo/lib/nested/x.test.ts")), Vec::new()),
            (NodeId::file(p("/repo/lib/y.test.ts")), Vec::new()),
        ]
        .into_iter()
        .collect(),
        EdgeMap::default(),
    )
    .with_vitest_setup_projects(vec![
        idle("unrelated"),
        vitest_project("parent", Some("lib"), "lib/**/*.test.ts", &setup),
        idle("lib/nested"),
    ]);
    let overrides = graph.vitest_overrides(&Default::default());
    let candidates = super::setup_owner_candidates(&graph.vitest_setup_projects, &overrides);
    assert_eq!(
        candidates.iter().map(|(i, _)| *i).collect::<Vec<_>>(),
        [1, 2]
    );
    assert!(graph
        .dependencies_of_node(&NodeId::file(p("/repo/lib/nested/x.test.ts")))
        .is_none_or(|edges| edges.is_empty()));
    assert_eq!(
        graph
            .dependencies_of_node(&NodeId::file(p("/repo/lib/y.test.ts")))
            .unwrap(),
        vec![(
            NodeId::file(setup),
            EdgeKind::VitestSetup(VitestSetupField::SetupFiles)
        )]
    );
}

#[test]
fn vitest_condition_ownership_preserves_type_suites_and_snapshot_exclusions() {
    use crate::codebase::testing_analysis::project_filter::ProjectTestFilter;
    let suite = |pattern: &str| ProjectTestFilter::vitest(&[pattern.to_owned()], &[], &[]).unwrap();
    let filter = suite("unit/**")
        .with_typecheck(suite("types/**"), None, false)
        .unwrap();
    assert!(filter.is_match("unit/widget.test.ts"));
    assert!(filter.is_match("types/widget.test-d.ts"));
    assert!(!filter.is_match("types/example.snap"));
    assert!(!filter.is_match("unit/__snapshots__/widget.test.ts"));
    assert!(!filter.is_match("other/widget.test.ts"));
}
