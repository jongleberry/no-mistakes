use super::*;
use no_mistakes_core::codebase::dependencies::graph::NodeId;
use no_mistakes_core::codebase::test_discovery::TestRunner;

mod fixture_parity_tests;

pub(super) fn framework_args(root: &Path, framework: TestFramework) -> PlanArgs {
    PlanArgs {
        framework: Some(framework),
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: vec![root.join("src/unit.ts")],
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pre-push".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: None,
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
        configuration: None,
    }
}

#[test]
fn prepared_request_keeps_dotnet_semantic_records_and_filters_only_handled_paths() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-dependency-diff");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mixed = root.join("mixed.csproj");
    let outside = tempfile::tempdir().unwrap();
    let mixed_saved = outside.path().join("mixed.csproj");
    std::fs::copy(&mixed, &mixed_saved).unwrap();
    std::fs::copy(root.join("base.csproj"), &mixed).unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");
    std::fs::copy(root.join("project-add.csproj"), root.join("base.csproj")).unwrap();
    std::fs::copy(&mixed_saved, &mixed).unwrap();
    let mut args = framework_args(&root, TestFramework::Dotnet);
    args.base = Some("HEAD".to_string());
    args.changed_file = vec![root.join("base.csproj"), mixed.clone()];
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
    assert_eq!(prepared.dotnet_dependency_analysis.artifacts.len(), 1);
    assert_eq!(
        prepared.dotnet_dependency_analysis.artifacts[0].changed_dependencies,
        std::collections::BTreeSet::from(["Beta".to_string()])
    );
    let planning = prepared.planning_changed_files(Some(TestFramework::Dotnet));
    assert!(!planning.contains(&root.join("base.csproj")));
    assert!(planning.contains(&mixed));
}

#[test]
fn direct_test_owner_rejects_explicit_entrypoints_before_preparing_analysis() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/test-plan-config/fixture");
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.direct_test_owner = true;
    args.entrypoints = vec!["source.ts".to_string()];

    let error = super::helpers::resolve_args(&args).unwrap_err();
    assert!(error
        .to_string()
        .contains("--direct-test-owner conflicts with --entrypoint"));
    assert!(error.to_string().contains("tests impact"));
}

#[test]
fn direct_test_owner_rejects_unresolved_config_before_preparing_analysis() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/test-plan-config/fixture");
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.direct_test_owner = true;
    args.unresolved_config =
        Some(no_mistakes_core::config::v2::schema::UnresolvedTestConfig::Error);

    let error = super::helpers::resolve_args(&args).unwrap_err();
    assert!(error
        .to_string()
        .contains("--direct-test-owner conflicts with --unresolved-config"));
}

#[test]
fn complete_prepared_graph_keeps_standard_skipped_playwright_sources_outside_its_universe() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/check-discovery/project-pattern-reopen/fixture"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let changed = root.join("web/next.config.ts");
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![changed.clone()];
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
    no_mistakes_core::ast::begin_parse_count(&root);
    let graph = prepared.graph().unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    assert!(graph.dependencies_of_node(&NodeId::file(changed)).is_some());
    assert!(graph
        .dependencies_of_node(&NodeId::file(root.join("web/fixtures/included.ts")))
        .is_none());
    assert!(!counts.contains_key(&root.join("web/fixtures/included.ts")));
}

#[test]
fn framework_plan_leaves_invalid_unrequested_runner_untouched() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/framework-demand-invalid-unrequested"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let args = framework_args(&root, TestFramework::Vitest);
    no_mistakes_core::ast::begin_parse_count(&root);
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
    let discovered = prepared.discover_tests(TestFramework::Vitest).unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    assert!(discovered.tests.contains(&root.join("src/unit.test.ts")));
    assert_eq!(counts.get(&root.join("vitest.config.ts")), Some(&1));
    // Vitest fallback ownership depends on Playwright projects. A malformed
    // Playwright config is prepared once but remains a lossy ownership input,
    // so it does not fail the requested Vitest discovery.
    assert_eq!(counts.get(&root.join("playwright.config.ts")), Some(&1));
}

#[test]
fn requested_runner_projects_reuses_the_prepared_vitest_catalog() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/framework-demand-invalid-unrequested"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let args = framework_args(&root, TestFramework::Vitest);
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();

    let projects = prepared
        .requested_runner_projects(TestRunner::Vitest)
        .unwrap();

    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].config.as_deref(), Some("vitest.config.ts"));
    assert!(prepared
        .requested_runner_projects(TestRunner::Playwright)
        .is_err());
}

#[test]
fn prepared_vitest_setup_projects_retain_visible_test_candidates() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/vitest-setup-dependencies"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("setup/root.ts")];
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();

    let projects = prepared.prepared_test_projects.vitest_setup_projects();
    let arbitrary_project = projects
        .iter()
        .find(|project| {
            project
                .setups
                .iter()
                .any(|(path, _)| path == &root.join("arbitrary-project-match/setup/arbitrary.ts"))
        })
        .expect("explicit project retains its static setup file");
    assert!(arbitrary_project
        .tests
        .contains(&root.join("arbitrary-project-match/arbitrary.fixture")));
}

#[test]
fn prepared_vitest_setup_projects_skip_builtin_and_configured_directories() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/vitest-setup-skipped"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.config = Some(root.join(".no-mistakes.yml"));
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
    let projects = prepared.prepared_test_projects.vitest_setup_projects();

    assert!(projects.is_empty());
}

#[test]
fn requested_runner_failure_is_memoized() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/framework-demand-invalid-unrequested"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let args = framework_args(&root, TestFramework::Playwright);
    no_mistakes_core::ast::begin_parse_count(&root);
    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();
    let first = prepared
        .discover_tests(TestFramework::Playwright)
        .unwrap_err();
    let second = prepared
        .discover_tests(TestFramework::Playwright)
        .unwrap_err();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    assert_eq!(first.to_string(), second.to_string());
    assert_eq!(prepared.framework_discovery_count(), 1);
    assert_eq!(counts.get(&root.join("playwright.config.ts")), Some(&1));
    assert_eq!(counts.get(&root.join("vitest.config.ts")), Some(&1));
}

#[test]
fn native_framework_plans_reuse_discovery_facts_in_the_graph() {
    let dotnet_source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/dotnet-test-plan/fixture"),
    );
    let dotnet_fixture = no_mistakes_core::test_support::materialize_saved_fixture(&dotnet_source);
    let dotnet_root = dotnet_fixture.path().canonicalize().unwrap();
    let mut dotnet_args = framework_args(&dotnet_root, TestFramework::Dotnet);
    dotnet_args.changed_file = vec![dotnet_root.join("dotnet-clients/src/App/FeedClient.cs")];
    no_mistakes_core::codebase::dotnet::test_support::begin_fact_collection_count(&dotnet_root);
    let dotnet = PreparedTestPlanRequest::prepare(&dotnet_args).unwrap();
    dotnet.graph().unwrap();
    assert_eq!(
        no_mistakes_core::codebase::dotnet::test_support::finish_fact_collection_count(
            &dotnet_root
        ),
        1
    );

    let swift_source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/swift-test-plan/fixture"),
    );
    let swift_fixture = no_mistakes_core::test_support::materialize_saved_fixture(&swift_source);
    let swift_root = swift_fixture.path().canonicalize().unwrap();
    let mut swift_args = framework_args(&swift_root, TestFramework::Swift);
    swift_args.changed_file = vec![swift_root.join("backend/api/feeds.mts")];
    no_mistakes_core::codebase::swift::test_support::begin_fact_collection_count(&swift_root);
    let swift = PreparedTestPlanRequest::prepare(&swift_args).unwrap();
    swift.graph().unwrap();
    assert_eq!(
        no_mistakes_core::codebase::swift::test_support::finish_fact_collection_count(&swift_root),
        1
    );
}

#[test]
fn vitest_keeps_dotnet_dependency_files_in_its_changed_inventory() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-dependency-diff");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");
    let project = root.join("base.csproj");
    std::fs::copy(root.join("project-add.csproj"), &project).unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.base = Some("HEAD".to_string());
    args.changed_file = vec![project.clone()];

    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();

    assert!(prepared.dotnet_dependency_analysis.handles(&project));
    assert!(prepared
        .planning_changed_files(Some(TestFramework::Vitest))
        .contains(&project));
}

#[test]
fn shared_fanout_projects_native_files_for_each_requested_framework() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/dotnet-dependency-diff");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "base");
    let project = root.join("base.csproj");
    std::fs::copy(root.join("project-add.csproj"), &project).unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.framework = None;
    args.base = Some("HEAD".to_string());
    args.changed_file = vec![project.clone()];

    let prepared = PreparedTestPlanRequest::prepare(&args).unwrap();

    assert!(prepared
        .planning_changed_files(Some(TestFramework::Vitest))
        .contains(&project));
    assert!(!prepared
        .planning_changed_files(Some(TestFramework::Dotnet))
        .contains(&project));
}

#[test]
fn cargo_plan_requests_no_rust_item_index() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan/includes-fixture")
        .canonicalize()
        .unwrap();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.changed_file = vec![root.join("fixtures/cat/case/data.txt")];
    let request = PreparedTestPlanRequest::prepare(&args).unwrap();
    let facts = no_mistakes_core::codebase::lang_frontends::collect_rust_facts(
        &root,
        request.root_visible_paths(),
        &[".".into()],
        &request.sources,
    );
    assert!(facts.rust_members.contains_key(&root.join("src/lib.rs")));
    let indexed_items: usize = facts
        .rust_members
        .values()
        .map(|members| members.items.definitions.len() + members.items.uses.len())
        .sum();
    assert_eq!(indexed_items, 0);
}

#[test]
fn jest_closure_keeps_unbuilt_outputs_visible_but_indexes_only_the_source() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/emitted-test-sources/jest-closure");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let input = root.join("lib/src/value.ts");
    let output = root.join("lib/dist/value.js");
    let mut args = framework_args(&root, TestFramework::Jest);
    // impacted-checks prepares one shared graph, even for a Jest-only config.
    args.framework = None;
    args.changed_file = vec![input.clone()];
    let request = PreparedTestPlanRequest::prepare(&args).unwrap();
    let prepared = closure::build_prepared_graph(&request).unwrap();
    assert!(prepared.graph_files.contains_visible(&output));
    assert!(!prepared.graph_files.indexable().contains(&output));
    assert!(prepared.graph_files.indexable().contains(&input));
}

fn queue_projection_plan(root: &Path, changed: &str) -> (no_mistakes_core::tests::TestPlan, u64) {
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(observer.clone());
    let mut args = framework_args(root, TestFramework::Vitest);
    args.changed_file = vec![root.join(changed)];
    let plan = crate::plan::detailed_plan(&args).unwrap();
    let count = observer
        .snapshot()
        .work
        .get("ts_facts.queue_project_files")
        .copied()
        .unwrap_or_default();
    (plan, count)
}

fn queue_fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/queue-ast-hop")
            .join(name)
            .join("fixture"),
    )
}

#[test]
fn automatic_queue_projection_is_skipped_without_glide_evidence() {
    let root = queue_fixture("no-glide-worker-impact");
    let (plan, queue_files) = queue_projection_plan(&root, "src/plain.ts");

    assert_eq!(
        plan.selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect::<Vec<_>>(),
        ["src/plain.test.ts"],
        "{plan:#?}"
    );
    assert_eq!(queue_files, 0);
}

#[test]
fn automatic_queue_projection_remains_for_imported_or_declared_glide_mq() {
    for (fixture, changed, expected_test) in [
        (
            "glide-worker-impact",
            "src/own-worker.ts",
            "src/add.test.ts",
        ),
        (
            "glide-declared-no-import",
            "src/plain.ts",
            "src/plain.test.ts",
        ),
    ] {
        let root = queue_fixture(fixture);
        let (plan, queue_files) = queue_projection_plan(&root, changed);
        assert!(
            plan.selected_tests
                .iter()
                .any(|test| test.test_file == expected_test),
            "{fixture} {plan:#?}"
        );
        assert!(
            queue_files > 0,
            "{fixture} collected no project queue facts"
        );
    }
}
