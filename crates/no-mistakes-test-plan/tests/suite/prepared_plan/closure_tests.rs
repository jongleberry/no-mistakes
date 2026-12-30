// no-mistakes-disable-file test-correspondence: unit tests for prepared_plan closure snapshot reuse under src/tests/
use super::*;

#[test]
fn jest_project_mapper_selects_only_the_owner_of_the_adjacent_manual_mock() {
    use no_mistakes_invocation::RepoPath;
    let source =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/jest-mapped-manual-mock",
        ));
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Jest);
    for changed in ["src/__mocks__/clock.ts", "src/__mocks__/clock.js"] {
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1);
        assert_eq!(plan.selected_tests[0].test_file, "primary.test.ts");
        assert!(!plan.fallback_triggered);
    }
}

#[test]
fn local_manual_mock_follows_only_its_owning_jest_mapper() {
    use no_mistakes_invocation::RepoPath;
    let source =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/jest-local-manual-mock",
        ));
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Jest);
    for (changed, expected) in [("dawn.ts", "fern.test.ts"), ("dusk.ts", "ash.test.ts")] {
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{changed}");
        assert_eq!(plan.selected_tests[0].test_file, expected);
        assert!(!plan.fallback_triggered);
    }
}

#[test]
fn workspace_manual_mock_includes_its_dependencies_without_factory_consumers() {
    use no_mistakes_invocation::RepoPath;
    let source =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/workspace-manual-mock",
        ));
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    for changed in ["src/__mocks__/clock.ts", "src/tick.ts"] {
        args.changed_file = vec![RepoPath::resolve_os_path(&root, changed)];
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{changed}");
        assert_eq!(plan.selected_tests[0].test_file, "willow.test.ts");
        assert!(!plan.fallback_triggered);
    }
}

#[test]
fn nested_manual_mocks_keep_all_visible_extensions_without_factory_consumers() {
    use no_mistakes_invocation::RepoPath;
    let source =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../fixtures/test-plan/nested-manual-mocks",
        ));
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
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
            let plan = no_mistakes_core::tests::plan::detailed_plan(&args).unwrap();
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
            no_mistakes_core::codebase::ts_resolver::normalize_path(&RepoPath::resolve_os_path(
                Path::new(env!("CARGO_MANIFEST_DIR")),
                &format!("../../fixtures/test-plan/{fixture_name}"),
            ));
        let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
        let root = fixture.path().canonicalize().unwrap();
        no_mistakes_core::test_support::git_init(&root);
        no_mistakes_core::test_support::git_commit_all(&root, "baseline");
        std::fs::remove_file(RepoPath::resolve_os_path(&root, changed)).unwrap();
        no_mistakes_core::test_support::git_commit_all(&root, "delete manual mock");
        let mut args = framework_args(&root, framework);
        args.changed_file.clear();
        args.base = Some("HEAD~1".to_owned());
        args.head = Some("HEAD".to_owned());
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{fixture_name} {expected}");
        assert_eq!(plan.selected_tests[0].test_file, expected);
        assert_eq!(plan.selected_tests[0].reasons[0].changed_file, changed);
        assert!(!plan.fallback_triggered);
    }
}

/// Following page objects reads the facts of the plan's own parse.
#[test]
fn playwright_plan_parses_each_page_object_once() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/playwright-page-objects"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Playwright);
    args.changed_file = vec![root.join("app/settings/page.tsx")];

    no_mistakes_core::ast::begin_parse_count(&root);
    let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);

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
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/json-asset-bindings/injected-origin"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("reader/captions.ts")];

    no_mistakes_core::ast::begin_parse_count(&root);
    let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);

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
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/playwright-page-objects"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Playwright);
    args.framework = None;
    args.changed_file = vec![root.join("app/settings/page.tsx")];

    no_mistakes_core::ast::begin_parse_count(&root);
    let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);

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
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "init");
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
        let plan = no_mistakes_core::tests::plan::detailed_plan(&args).unwrap();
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
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/jest-skipped-imports"),
    );
    let mut args = framework_args(&root, TestFramework::Jest);
    args.changed_file = vec![root.join("seed.ts")];
    let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(plan.selected_tests[0].test_file, "mapped.test.ts");
}

#[test]
fn skipped_import_jest_impact_respects_mapper_and_exclusions() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/jest-skipped-imports"),
    );
    for (file, expected) in [
        ("leaf.ts", vec!["fixtures.test.ts"]),
        ("seed.ts", vec!["mapped.test.ts"]),
        ("fallback.ts", vec![]),
    ] {
        let plan = no_mistakes_test_plan::impact::generate_impact_plan(
            &no_mistakes_core::tests::ImpactArgs {
                entrypoints: vec![file.into()],
                entrypoint_symbols: Vec::new(),
                include_symbols: false,
                root: root.clone(),
                config: None,
                tsconfig: None,
                format: None,
                json: true,
            },
        )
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
