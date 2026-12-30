use no_mistakes_core::codebase::queries::importers::{compute_with_config, ImportersArgs};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use no_mistakes_core::tests::{PlanArgs, TestFramework};
use no_mistakes_test_plan::impact::generate_impact_plan;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

static OBSERVER_LOCK: Mutex<()> = Mutex::new(());

fn lock_observer() -> MutexGuard<'static, ()> {
    no_mistakes_core::tests::hooks::install(&no_mistakes_test_plan::CLI_HOOKS);
    OBSERVER_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn framework_args(root: &Path, framework: TestFramework) -> PlanArgs {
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
        include_comment: false,
        include_glob: Vec::new(),
    }
}

fn queries_fixture_root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/queries/fixture"),
    )
}

fn importers_fixture_root(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/importers")
            .join(name),
    )
}

#[test]
fn playwright_scoped_plan_reuses_snapshot_and_source_store_without_reclassifying() {
    let _lock = lock_observer();
    let source = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/runner-isolation"),
    );
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "init");

    let args = framework_args(&root, TestFramework::Playwright);
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        no_mistakes_core::tests::plan::detailed_plan(&args).unwrap()
    });

    let snapshot = observer.snapshot();
    assert!(
        !snapshot
            .timings
            .iter()
            .any(|timing| timing.label == "discovery.inventory_classify"),
        "tests_plan.facts must not run discovery.inventory_classify on prepared paths: {:#?}",
        snapshot.timings
    );
    assert_eq!(
        plan.selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect::<Vec<_>>(),
        ["e2e/unit.spec.mts"]
    );
    assert!(
        plan.selected_tests
            .iter()
            .all(|test| !test.reasons.is_empty()),
        "selected Playwright tests must keep graph provenance"
    );
    let reads = snapshot.work.get("source.reads").copied().unwrap_or(0);
    let requests = snapshot.work.get("source.requests").copied().unwrap_or(0);
    assert!(
        reads > 0 && reads <= requests,
        "expected observed source reads from the shared SourceStore (reads={reads}, requests={requests})"
    );
    let per_file_reads = observer.source_read_snapshot();
    assert!(
        !per_file_reads.is_empty(),
        "expected per-file read counts from the shared SourceStore"
    );
    for (path, count) in &per_file_reads {
        assert!(
            *count <= 1,
            "{} was read {count} times from the shared SourceStore",
            path.display()
        );
    }
}

#[test]
fn repository_plan_reuses_snapshot_and_preserves_resolve_check_output_parity() {
    let _lock = lock_observer();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/resolve-check")
        .canonicalize()
        .unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.framework = None;
    args.changed_file = vec![root.join("web/app/routes/closure-0/page.tsx")];

    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        no_mistakes_core::tests::plan::generate_plan(&args).unwrap()
    });

    let snapshot = observer.snapshot();
    assert!(
        !snapshot
            .timings
            .iter()
            .any(|timing| timing.label == "discovery.inventory_classify"),
        "repository tests_plan must not run discovery.inventory_classify: {:#?}",
        snapshot.timings
    );
    assert_eq!(
        snapshot.work.get("source.reads").copied().unwrap_or(0),
        2121,
        "each file in resolve-check should be physically read at most once: {:#?}",
        snapshot.work
    );
    let json = serde_json::to_string(&plan).unwrap();
    assert_eq!(
        json,
        r#"{"changed_files":["web/app/routes/closure-0/page.tsx"],"unaccounted_changed_files":["web/app/routes/closure-0/page.tsx"],"selected_tests":[],"warnings":[],"fallback_triggered":false,"fallback_reason":null,"inventory":{"scope":"repository","total_files":2121,"skipped_files":0,"sources":{"repository":2121,"projects":0,"runner_tests":0,"runner_setups":0,"framework_scope":0,"imports":0,"explicit_inputs":0}}}"#
    );
}

#[test]
fn broad_project_scope_collects_facts_once_and_preserves_plan_output() {
    let _lock = lock_observer();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/plan-scope-broad-closure");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "init");
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("app/src/main.ts")];

    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        no_mistakes_core::tests::plan::detailed_plan(&args).unwrap()
    });

    let snapshot = observer.snapshot();
    assert_eq!(
        snapshot
            .work
            .get("ts_facts.collections")
            .copied()
            .unwrap_or(0),
        1,
        "broad project scopes should parse the discovery set in one collection: {:#?}",
        snapshot.work
    );
    let json = serde_json::to_string(&plan).unwrap();
    assert_eq!(
        json,
        r#"{"changed_files":["app/src/main.ts"],"selected_tests":[{"test_file":"app/src/main.test.ts","confidence":"high","reasons":[{"changed_file":"app/src/main.ts","path":["app/src/main.ts","app/src/main.test.ts"],"via":["dependency"]},{"changed_file":"app/src/main.ts","path":["app/src/main.ts","app/src/main.test.ts"],"via":["test"]}],"targets":[{"runner":"vitest","config":"app/vitest.config.ts","base_command":["vitest"],"runner_args":["--config","app/vitest.config.ts","app/src/main.test.ts"]}]}],"groups":[{"type":"direct","selected":["app/src/main.test.ts"],"remaining":0,"limit":null}],"warnings":[],"fallback_triggered":false,"fallback_reason":null,"execution_targets":[{"runner":"vitest","config":"app/vitest.config.ts","base_command":["vitest"],"runner_args":["--config","app/vitest.config.ts"],"test_files":["app/src/main.test.ts"]}],"inventory":{"scope":"projects","total_files":6,"skipped_files":0,"sources":{"repository":0,"projects":5,"runner_tests":0,"runner_setups":0,"framework_scope":0,"imports":1,"explicit_inputs":0},"projects":[{"name":"app","files":5}]}}"#
    );
}

#[test]
fn broad_project_scope_parses_explicit_ignored_seed() {
    let _lock = lock_observer();
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/plan-scope-broad-closure");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    git_init(&root);
    git_commit_all(&root, "init");
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.entrypoints = vec!["app/src/generated.ts".to_string()];

    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        no_mistakes_core::tests::plan::generate_plan(&args).unwrap()
    });

    assert_eq!(
        observer
            .snapshot()
            .work
            .get("ts_facts.collections")
            .copied()
            .unwrap_or(0),
        1
    );
    assert!(!plan.fallback_triggered, "{plan:#?}");
    assert_eq!(
        plan.inventory.as_ref().unwrap().sources.explicit_inputs,
        1,
        "{plan:#?}"
    );
}

#[test]
fn playwright_builds_one_intercepted_page_index_per_frontend() {
    let _lock = lock_observer();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-intercept-index");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Playwright);
    args.changed_file = vec![root.join("app/feed/today/recent/page.tsx")];

    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        no_mistakes_core::tests::plan::generate_plan(&args).unwrap()
    });

    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(plan.selected_tests[0].test_file, "specs/confirmed.spec.ts");
    let partial_lines: Vec<_> = plan
        .warnings
        .iter()
        .filter(|w| {
            w.r#type == "playwright-navigation-unresolved" && w.file == "specs/partial.spec.ts"
        })
        .filter_map(|w| w.line)
        .collect();
    assert_eq!(partial_lines, [4, 5, 6]);
    assert_eq!(
        observer.snapshot().work["playwright.intercept_index_builds"],
        1
    );
}

#[test]
fn tests_flag_keeps_recovered_imports_from_malformed_runner_helpers() {
    let _lock = lock_observer();
    let fixture = materialize_saved_fixture(&importers_fixture_root("malformed-runner-helper"));
    let root = fixture.path().canonicalize().unwrap();
    let base = ImportersArgs {
        file: PathBuf::from("src/subject.ts"),
        tests: false,
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: false,
    };
    let ordinary = compute_with_config(&base, None).unwrap();
    assert_eq!(ordinary.direct_importers, ["setup.ts"]);

    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));
    no_mistakes_core::ast::begin_parse_count(&root);
    let with_tests = no_mistakes_core::ast::with_request_parse_cache(|| {
        compute_with_config(
            &ImportersArgs {
                tests: true,
                ..base
            },
            None,
        )
        .unwrap()
    });
    let parse_counts = no_mistakes_core::ast::finish_parse_count(&root);
    let work = observer.snapshot().work;
    assert_eq!(with_tests.direct_importers, ordinary.direct_importers);
    assert_eq!(with_tests.dependents_count, ordinary.dependents_count);
    assert_eq!(
        serde_json::to_value(&with_tests.diagnostics).unwrap(),
        serde_json::to_value(&ordinary.diagnostics).unwrap()
    );
    let importer_impact = with_tests.test_impact.expect("test impact present");
    assert_eq!(importer_impact.tests, ["tests/owner.test.ts"]);
    let standalone = generate_impact_plan(&no_mistakes_core::tests::ImpactArgs {
        entrypoints: vec![root.join("src/subject.ts").display().to_string()],
        entrypoint_symbols: vec![Some(String::new())],
        include_symbols: false,
        root: root.clone(),
        config: None,
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap();
    assert_eq!(
        standalone
            .selected_tests
            .into_iter()
            .map(|test| test.test_file)
            .collect::<Vec<_>>(),
        importer_impact.tests
    );
    assert_eq!(work["ts_facts.collections"], 1, "{work:#?}");
    assert_eq!(parse_counts.get(&root.join("vitest.config.ts")), Some(&1));
    assert_eq!(parse_counts.get(&root.join("setup.ts")), Some(&1));
}

#[test]
fn tests_flag_reuses_one_discovery_parse_and_graph_pipeline() {
    let _lock = lock_observer();
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(Arc::clone(&observer));

    compute_with_config(
        &ImportersArgs {
            file: PathBuf::from("util.ts"),
            tests: true,
            root: Some(queries_fixture_root()),
            tsconfig: None,
            format: None,
            json: false,
        },
        None,
    )
    .unwrap();

    let work = observer.snapshot().work;
    assert_eq!(work["discovery.roots"], 1, "{work:#?}");
    assert_eq!(work["graph.builds"], 1, "{work:#?}");
    assert_eq!(work["symbol_index.builds"], 1, "{work:#?}");
    assert_eq!(work["ts_facts.files"], work["parse.files"], "{work:#?}");
    assert_eq!(work["parse.requests"], work["parse.files"], "{work:#?}");
}
