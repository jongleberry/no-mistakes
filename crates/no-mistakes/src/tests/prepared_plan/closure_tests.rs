// no-mistakes-disable-file test-correspondence: unit tests for prepared_plan closure snapshot reuse under src/tests/
use super::*;

#[test]
fn jest_project_mapper_selects_only_the_owner_of_the_adjacent_manual_mock() {
    use no_mistakes_invocation::RepoPath;
    let source = no_mistakes::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/jest-mapped-manual-mock",
    ));
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Jest);
    for changed in ["src/__mocks__/clock.ts", "src/__mocks__/clock.js"] {
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = crate::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1);
        assert_eq!(plan.selected_tests[0].test_file, "primary.test.ts");
        assert!(!plan.fallback_triggered);
    }
}

#[test]
fn local_manual_mock_follows_only_its_owning_jest_mapper() {
    use no_mistakes_invocation::RepoPath;
    let source = no_mistakes::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/jest-local-manual-mock",
    ));
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Jest);
    for (changed, expected) in [("dawn.ts", "fern.test.ts"), ("dusk.ts", "ash.test.ts")] {
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = crate::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{changed}");
        assert_eq!(plan.selected_tests[0].test_file, expected);
        assert!(!plan.fallback_triggered);
    }
}

#[test]
fn workspace_manual_mock_includes_its_dependencies_without_factory_consumers() {
    use no_mistakes_invocation::RepoPath;
    let source = no_mistakes::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/workspace-manual-mock",
    ));
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    for changed in ["src/__mocks__/clock.ts", "src/tick.ts"] {
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = crate::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{changed}");
        assert_eq!(plan.selected_tests[0].test_file, "willow.test.ts");
        assert!(!plan.fallback_triggered);
    }
}

#[test]
fn nested_manual_mocks_keep_all_visible_extensions_without_factory_consumers() {
    use no_mistakes_invocation::RepoPath;
    let source = no_mistakes::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/nested-manual-mocks",
    ));
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    for (framework, expected) in [
        (TestFramework::Vitest, vec!["elm.test.ts", "fern.test.ts"]),
        (
            TestFramework::Jest,
            vec!["moss.test.ts", "pine.test.ts", "reed.test.ts"],
        ),
    ] {
        let mut args = framework_args(&root, framework);
        for changed in ["__mocks__/clock.ts", "__mocks__/clock.js"] {
            args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
            let plan = crate::tests::plan::detailed_plan(&args).unwrap();
            let mut selected: Vec<_> = plan
                .selected_tests
                .iter()
                .map(|test| test.test_file.as_str())
                .collect();
            selected.sort_unstable();
            assert_eq!(selected, expected, "{changed}");
            assert!(!plan.fallback_triggered);
        }
    }
}

#[test]
fn deleted_manual_mocks_select_only_consumers_in_the_owning_project() {
    use no_mistakes_invocation::RepoPath;
    for (fixture_name, changed, framework, expected) in [
        (
            "manual-mock-impact",
            "__mocks__/clock.ts",
            TestFramework::Vitest,
            "manual-vitest.test.ts",
        ),
        (
            "manual-mock-impact",
            "__mocks__/clock.ts",
            TestFramework::Jest,
            "manual-jest.test.ts",
        ),
        (
            "jest-mapped-manual-mock",
            "src/__mocks__/clock.ts",
            TestFramework::Jest,
            "primary.test.ts",
        ),
    ] {
        let source =
            no_mistakes::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
                Path::new(env!("CARGO_MANIFEST_DIR")),
                &format!("../../fixtures/test-plan/{fixture_name}"),
            ));
        let fixture = crate::test_support::materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        crate::test_support::git_init(&root);
        crate::test_support::git_commit_all(&root, "baseline");
        std::fs::remove_file(RepoPath::resolve_os_path(&root, changed)).unwrap();
        crate::test_support::git_commit_all(&root, "delete manual mock");
        let mut args = framework_args(&root, framework);
        args.changed_file.clear();
        args.base = Some("HEAD~1".to_owned());
        args.head = Some("HEAD".to_owned());
        let plan = crate::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{fixture_name} {expected}");
        assert_eq!(plan.selected_tests[0].test_file, expected);
        assert_eq!(plan.selected_tests[0].reasons[0].changed_file, changed);
        assert!(!plan.fallback_triggered);
    }
}

#[test]
fn playwright_scoped_plan_reuses_snapshot_and_source_store_without_reclassifying() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/runner-isolation"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "init");

    let args = framework_args(&root, TestFramework::Playwright);
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        crate::tests::plan::detailed_plan(&args).unwrap()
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
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/resolve-check")
        .canonicalize()
        .unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.framework = None;
    args.changed_file = vec![root.join("web/app/routes/closure-0/page.tsx")];

    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        crate::tests::plan::generate_plan(&args).unwrap()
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
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/plan-scope-broad-closure");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "init");
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("app/src/main.ts")];

    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        crate::tests::plan::detailed_plan(&args).unwrap()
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
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/plan-scope-broad-closure");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "init");
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.entrypoints = vec!["app/src/generated.ts".to_string()];

    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let plan = no_mistakes::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        crate::tests::plan::generate_plan(&args).unwrap()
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

/// Following page objects reads the facts of the plan's own parse.
#[test]
fn playwright_plan_parses_each_page_object_once() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/playwright-page-objects"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Playwright);
    args.changed_file = vec![root.join("app/settings/page.tsx")];

    crate::ast::begin_parse_count(&root);
    let plan = crate::tests::plan::generate_plan(&args).unwrap();
    let counts = crate::ast::finish_parse_count(&root);

    let selected: Vec<_> = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect();
    assert_eq!(selected, ["e2e/settings.spec.ts"]);
    assert_eq!(counts[&root.join("e2e/settings-page.ts")], 1);
    assert!(counts.values().all(|count| *count == 1), "{counts:#?}");
}

/// Following injected `require` calls reads the compact record kept on the first parse.
#[test]
fn vitest_plan_parses_injected_require_files_once() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/json-asset-bindings/injected-origin"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("reader/captions.ts")];

    crate::ast::begin_parse_count(&root);
    let plan = crate::tests::plan::generate_plan(&args).unwrap();
    let counts = crate::ast::finish_parse_count(&root);

    let selected: Vec<_> = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect();
    assert_eq!(
        selected,
        ["forwarded.test.ts", "imported.test.ts", "star.test.ts"]
    );
    assert_eq!(counts[&root.join("shared/load.ts")], 1);
    assert_eq!(counts[&root.join("imported.test.ts")], 1);
    assert!(counts.values().all(|count| *count == 1), "{counts:#?}");
}

#[test]
fn generic_plan_repository_graph_parses_each_playwright_page_object_once() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/playwright-page-objects"),
    );
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Playwright);
    args.framework = None;
    args.changed_file = vec![root.join("app/settings/page.tsx")];

    crate::ast::begin_parse_count(&root);
    let plan = crate::tests::plan::generate_plan(&args).unwrap();
    let counts = crate::ast::finish_parse_count(&root);

    let selected: Vec<_> = plan
        .selected_tests
        .iter()
        .map(|test| test.test_file.as_str())
        .collect();
    assert!(selected.contains(&"e2e/settings.spec.ts"), "{selected:?}");
    for rel in [
        "e2e/settings.spec.ts",
        "e2e/settings-page.ts",
        "e2e/support/base-page.ts",
        "e2e/support/navigation.ts",
        "e2e/support/test.ts",
        "e2e/support/routes.ts",
        "e2e/support/invoices-page.ts",
    ] {
        assert_eq!(
            counts.get(&root.join(rel)),
            Some(&1),
            "{rel} parse count mismatch: {counts:#?}"
        );
    }
    assert!(counts.values().all(|count| *count == 1), "{counts:#?}");
}

#[test]
fn skipped_import_plans_follow_only_reachable_files_in_both_scopes() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/fern-skipped-imports");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "init");
    for (config, expected, imports) in [
        (None, vec!["app/grove.test.ts"], 2),
        (
            Some("enabled.yml"),
            vec!["app/canopy.test.ts", "app/grove.test.ts"],
            6,
        ),
        (Some("excluded.yml"), vec![], 1),
    ] {
        let mut args = framework_args(&root, TestFramework::Vitest);
        args.changed_file = vec![root.join("app/leaf.ts")];
        args.config = config.map(|file| root.join(file));
        let plan = crate::tests::plan::detailed_plan(&args).unwrap();
        let selected: Vec<_> = plan
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect();
        assert_eq!(selected, expected, "{config:?}");
        assert_eq!(
            plan.inventory.unwrap().sources.imports,
            imports,
            "{config:?}"
        );
        assert_eq!(
            plan.warnings
                .iter()
                .filter(|w| w.r#type == "build-output-imports-skipped")
                .count(),
            usize::from(config.is_none()),
            "{config:?}"
        );
    }
}

#[test]
fn skipped_import_jest_plan_prefers_first_mapped_target() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/jest-skipped-imports"),
    );
    let mut args = framework_args(&root, TestFramework::Jest);
    args.changed_file = vec![root.join("seed.ts")];
    let plan = crate::tests::plan::generate_plan(&args).unwrap();
    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(plan.selected_tests[0].test_file, "mapped.test.ts");
}

#[test]
fn skipped_import_jest_impact_respects_mapper_and_exclusions() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/jest-skipped-imports"),
    );
    for (file, expected) in [
        ("leaf.ts", vec!["fixtures.test.ts"]),
        ("seed.ts", vec!["mapped.test.ts"]),
        ("fallback.ts", vec![]),
    ] {
        let plan = crate::tests::impact::generate_impact_plan(&crate::tests::ImpactArgs {
            entrypoints: vec![file.into()],
            entrypoint_symbols: Vec::new(),
            include_symbols: false,
            root: root.clone(),
            config: None,
            tsconfig: None,
            format: None,
            json: true,
        })
        .unwrap();
        let selected: Vec<_> = plan
            .selected_tests
            .iter()
            .map(|test| test.test_file.as_str())
            .collect();
        assert_eq!(selected, expected, "{file}");
    }
}

#[path = "json_manual_mock_tests.rs"]
mod json_manual_mock_tests;

#[path = "intercept_index_tests.rs"]
mod intercept_index_tests;
