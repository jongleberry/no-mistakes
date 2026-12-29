use super::*;

fn vitest_setup_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/vitest-setup-dependencies"),
    )
}

fn impact(root: &std::path::Path, entrypoint: &str) -> serde_json::Value {
    let output = run(&[
        "tests",
        "impact",
        entrypoint,
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn tests_impact_keeps_unresolved_literal_vitest_setup_as_an_entrypoint() {
    let plan = impact(&vitest_setup_root(), "inherits/setup/missing.ts");
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan:#}");
    assert_eq!(selected[0]["test_file"], "inherits/inherited.test.ts");
    assert!(
        selected[0]["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| {
                reason["via"]
                    .as_array()
                    .is_some_and(|via| via.last().is_some_and(|edge| edge == "vitest-setup"))
            }),
        "{plan:#}"
    );
}

#[test]
fn tests_impact_keeps_explicit_non_code_vitest_project_matches() {
    let plan = impact(
        &vitest_setup_root(),
        "arbitrary-project-match/setup/arbitrary.ts",
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "arbitrary-project-match/arbitrary.fixture",
        "{plan:#}"
    );
}

#[test]
fn tests_impact_applies_owner_fallback_for_dynamic_vitest_setup() {
    let plan = impact(&vitest_setup_root(), "config/setup-selector.ts");
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "inherits/inherited.test.ts"
    );
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| { warning["type"] == "vitest-setup-dynamic" }),
        "{plan:#}"
    );
}

#[test]
fn tests_impact_reports_unresolved_config_for_added_vitest_tests() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/unresolved-config");
    let plan = impact(&root, "unit/setup.ts");
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "unit/example.test.ts"
    );
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| { warning["type"] == "test-config-fallback" }));
    insta::assert_snapshot!(
        "vitest_unresolved_config_impact",
        serde_json::to_string_pretty(&plan).unwrap()
    );

    let plan = impact(&root, "unit/example.test.ts");
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(plan["selected_tests"][0]["reasons"][0]["via"][0], "self");
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| { warning["type"] != "test-config-fallback" }));
}

#[test]
fn tests_impact_applies_owner_fallback_for_deleted_setup_helper() {
    let plan = impact(
        &vitest_setup_root(),
        "runtime-owner/setup/deleted-runtime-helper.ts",
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "runtime-owner/runtime-owner.test.ts",
        "{plan:#}"
    );
    assert!(
        plan["fallback_reason"].as_str().is_some_and(
            |reason| reason.contains("transitive dependency of a resolved setup was deleted")
        ),
        "{plan:#}"
    );
}

#[test]
fn tests_impact_discovers_configless_vitest_project_folders() {
    let root = vitest_setup_root();
    let plan = plan_for(&root, "configless-project/default.test.ts");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "configless-project/default.test.ts",
        "{plan:#}"
    );
}

#[test]
fn tests_plan_setup_fallback_spends_dependency_group_budget() {
    let root = vitest_setup_root();
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        "dependency-limit.no-mistakes.yml",
        "--changed-file",
        "setup/conditional-a.ts",
        "--changed-file",
        "config/setup-selector.ts",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(plan["groups"].as_array().unwrap().len(), 1, "{plan:#}");
    assert_eq!(plan["groups"][0]["type"], "dependencies");
    assert_eq!(plan["groups"][0]["limit"], 1);
    assert_eq!(plan["groups"][0]["selected"].as_array().unwrap().len(), 1);
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
}

#[test]
fn tests_impact_keeps_commonjs_object_setup_owners_exact() {
    let root = vitest_setup_root();
    for (entrypoint, test) in [
        (
            "shared-setup/destructured-commonjs.ts",
            "destructured-commonjs-require/destructured-commonjs-require.test.ts",
        ),
        (
            "shared-setup/module-exports-object.ts",
            "module-exports-object/module-exports-object.test.ts",
        ),
    ] {
        let plan = impact(&root, entrypoint);
        assert_eq!(plan["selected_tests"][0]["test_file"], test, "{plan:#}");
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            1,
            "{plan:#}"
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    }
}

#[test]
fn tests_impact_keeps_standalone_imported_setup_config_owner_exact() {
    let plan = impact(
        &vitest_setup_root(),
        "vitest.standalone-imported-project.ts",
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "standalone-imported-setup-owner/standalone-imported-setup.test.ts",
        "{plan:#}"
    );
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan:#}"
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
}

#[test]
fn vitest_coverage_include_keeps_importing_tests_reachable() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-coverage-include");
    let plan = impact(&root, "src/fern.ts");
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan:#}");
    assert_eq!(selected[0]["test_file"], "test/leaf.test.ts");

    assert_live_path(&root, "src/fern.ts", "test/leaf.test.ts");
}

fn assert_live_path(root: &std::path::Path, changed: &str, test: &str) {
    let why = run(&[
        "tests",
        "why",
        test,
        "--changed",
        changed,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(why.status.success(), "{why:?}");
    let path: serde_json::Value = serde_json::from_str(&stdout(&why)).unwrap();
    assert_eq!(path[changed][1]["node"], test);
}

#[test]
fn vitest_helper_under_tests_reaches_importers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-helper-import");
    let plan = impact(&root, "__tests__/helper.ts");
    let selected = plan["selected_tests"].as_array().unwrap();
    assert!(
        selected
            .iter()
            .any(|test| test["test_file"] == "__tests__/leaf.test.ts"),
        "{plan:#}"
    );
    assert_live_path(&root, "__tests__/helper.ts", "__tests__/leaf.test.ts");
}

#[test]
fn vitest_nested_suites_keep_independent_exclusions() {
    let all = &["src/a.test-d.ts", "src/leaf.speed.ts", "src/leaf.unit.ts"][..];
    for (fixture, expected) in [
        (
            "vitest-dynamic-suite",
            &["src/leaf.speed.ts", "src/leaf.unit.ts"][..],
        ),
        ("vitest-empty-suite", &["src/leaf.unit.ts"][..]),
        ("vitest-nested-project", &["src/a.test-d.ts"][..]),
        ("vitest-nested", all),
        ("vitest-suite-extends", all),
        ("vitest-suite-policy", all),
        (
            "vitest-nested-json",
            &["src/a.test-d.ts", "src/leaf.unit.ts"][..],
        ),
        (
            "vitest-type-default",
            &["src/a.test-d.ts", "src/b.spec-d.mts"][..],
        ),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture);
        let plan = impact(&root, "src/fern.ts");
        let files: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "{plan:#}");
        for test in expected {
            let direct = impact(&root, test);
            assert_eq!(
                direct["selected_tests"][0]["test_file"], *test,
                "{direct:#}"
            );
            assert_live_path(&root, "src/fern.ts", test);
        }
    }
}

#[test]
fn vitest_nested_suites_do_not_create_plain_execution_targets() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/vitest-nested");
    let output = run(&[
        "tests",
        "targets",
        "vitest",
        "src/a.test-d.ts",
        "src/leaf.speed.ts",
        "src/leaf.unit.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["tests"].as_array().unwrap().len(), 1, "{report:#}");
    assert_eq!(report["tests"][0]["testFile"], "src/leaf.unit.ts");
}

#[test]
fn vitest_nested_suites_keep_unread_patterns_out_of_project_diagnostics() {
    for (fixture, config) in [
        ("vitest-dynamic-suite", "vitest.config.mjs"),
        ("vitest-opaque-suite", "vitest.config.mjs"),
        ("vitest-json-suite", "vitest.workspace.json"),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture);
        let dir = root.to_str().unwrap();
        let check = run(&["check", "--root", dir, "--format", "json"]);
        assert!(check.status.success(), "{fixture}: {check:?}");
        let mut args = vec![
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--root",
            dir,
            "--changed-file",
            "src/fern.ts",
            "--format",
            "json",
        ];
        let strict = root.join("strict.yml");
        if fixture == "vitest-dynamic-suite" {
            args.extend(["--config", strict.to_str().unwrap()]);
        }
        let output = run(&args);
        assert!(output.status.success(), "{fixture}: {output:?}");
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            1,
            "{plan:#}"
        );
        assert_eq!(plan["selected_tests"][0]["test_file"], "src/leaf.unit.ts");
        assert_eq!(plan["warnings"], serde_json::json!([]), "{plan:#}");

        let report = impact(&root, "src/fern.ts");
        let warnings = report["warnings"].as_array().unwrap();
        for suite in ["test.typecheck", "test.benchmark"] {
            assert!(
                warnings.iter().any(|warning| {
                    warning["type"] == "vitest-suite-unresolved"
                        && warning["file"] == config
                        && warning["message"].as_str().unwrap().contains(suite)
                }),
                "{fixture}: {report:#}"
            );
        }
    }
}

#[test]
fn vitest_coverage_include_does_not_select_dynamic_import_entrypoints() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-coverage-include");
    for (config, expected) in [
        ("dynamic.yml", &[][..]),
        ("explicit.yml", &["src/fern.ts"][..]),
        (
            "mixed.no-mistakes.yml",
            &[
                "modes/measure.speed.ts",
                "modes/other.jest.ts",
                "modes/types.test-d.ts",
            ][..],
        ),
    ] {
        let output = run(&[
            "check",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--format",
            "json",
        ]);
        assert_eq!(
            output.status.code(),
            Some(i32::from(!expected.is_empty())),
            "{config}: {output:?}"
        );
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let files = report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["file"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(files, expected, "{config}: {report:#}");
    }
}

#[test]
fn vitest_source_selection_keeps_marker_files_and_optional_module_extensions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-source-selection");
    let project_config = root.join("projects.yml");
    for extra in [vec![], vec!["--config", project_config.to_str().unwrap()]] {
        let mut args = vec![
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "src/price.ts",
            "--full-suite-threshold",
            "100",
            "--format",
            "paths",
        ];
        args.extend(extra);
        let output = run(&args);
        assert!(output.status.success(), "{output:?}");
        let paths = stdout(&output);
        let mut selected = paths.lines().collect::<Vec<_>>();
        selected.sort_unstable();
        assert_eq!(
            selected,
            [
                "spec/price.test.cts",
                "spec/price.test.mts",
                "spec/price.test.ts",
                "spec/price.test.tsx",
                "src/total.ts",
            ]
        );
    }
}
