// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::PathBuf;
use std::process::Command;

fn run_cli(args: &[&str]) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON")
}

fn selected_files(plan: &serde_json::Value) -> Vec<String> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["test_file"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn jest_skipped_package_entries_agree_in_plan_impact_and_reverse_queries() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-skipped-conditions");
    let query =
        |args: &[&str]| run_cli(&[args, &["--root", root.to_str().unwrap(), "--json"]].concat());
    for (file, expected) in [
        ("low.cts", vec!["classic.test.ts"]),
        ("high.mts", vec!["modern.test.ts"]),
        ("fallback.ts", vec![]),
    ] {
        let impact = query(&["tests", "impact", file]);
        assert_eq!(selected_files(&impact), expected, "{impact}");
        assert_eq!(impact["fallback_triggered"], false);
        let plan = query(&["tests", "plan", "jest", "--changed-file", file]);
        assert_eq!(selected_files(&plan), expected, "{plan}");
        let basic = query(&["importers", file]);
        let reverse = query(&["importers", file, "--tests"]);
        assert_eq!(reverse["directImporters"], basic["directImporters"]);
        assert_eq!(
            reverse["testImpact"]["tests"],
            serde_json::json!(expected),
            "{reverse}"
        );
    }
}

#[test]
fn jest_mapper_retains_import_and_require_package_targets() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-mapped-conditions");
    for (changed, expected) in [
        ("tide.mjs", ["async.test.ts", "static.test.mts"]),
        ("tide.cjs", ["static.test.cts", "sync.test.ts"]),
    ] {
        let plan = run_cli(&[
            "tests",
            "plan",
            "jest",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--json",
        ]);
        let mut selected = selected_files(&plan);
        selected.sort_unstable();
        assert_eq!(selected, expected, "{plan}");
        assert_eq!(plan["fallback_triggered"], false);
    }
}

#[test]
fn jest_setup_edit_selects_only_owning_project_and_excludes_ignored_tests() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-projects-ownership");
    let root_str = root.to_str().unwrap();

    // Editing alpha's transitive setup helper selects only alpha's non-ignored, in-roots test.
    let alpha_plan = run_cli(&[
        "test",
        "plan", "jest",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--changed-file",
        "packages/alpha/setup/env-helper.ts",
        "--json",
    ]);
    assert_eq!(selected_files(&alpha_plan), vec!["packages/alpha/src/alpha.test.ts"]);
    assert_eq!(alpha_plan["fallback_triggered"], false);
    let args = alpha_plan["selected_tests"][0]["targets"][0]["runner_args"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        args,
        vec![
            "--config",
            "jest.config.js",
            "--selectProjects",
            "alpha",
            "--runTestsByPath",
            "packages/alpha/src/alpha.test.ts"
        ]
    );

    // Editing beta's setup selects only beta's non-ignored test (excluding e2e/).
    let beta_plan = run_cli(&[
        "test",
        "plan", "jest",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--changed-file",
        "packages/beta/setup/beta-setup.ts",
        "--json",
    ]);
    assert_eq!(selected_files(&beta_plan), vec!["packages/beta/src/beta.test.ts"]);

    // Editing gamma's package.json jest setup selects only gamma's non-ignored test (excluding skip/).
    let gamma_plan = run_cli(&[
        "test",
        "plan", "jest",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--changed-file",
        "packages/gamma/setup/gamma-setup.ts",
        "--json",
    ]);
    assert_eq!(selected_files(&gamma_plan), vec!["packages/gamma/tests/gamma.test.ts"]);

    // Editing root globalSetup helper selects all three projects' non-ignored tests.
    let global_plan = run_cli(&[
        "test",
        "plan", "jest",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--changed-file",
        "shared/global-helper.ts",
        "--json",
    ]);
    assert_eq!(
        selected_files(&global_plan),
        vec![
            "packages/alpha/src/alpha.test.ts",
            "packages/beta/src/beta.test.ts",
            "packages/gamma/tests/gamma.test.ts",
        ]
    );
}

#[test]
fn jest_module_name_mapper_scopes_aliases_per_project() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-projects-ownership");
    let root_str = root.to_str().unwrap();

    let alpha_alias_plan = run_cli(&[
        "test",
        "plan",
        "jest",
        "--root",
        root_str,
        "--changed-file",
        "packages/alpha/src/aliased/token.ts",
        "--json",
    ]);
    assert_eq!(
        selected_files(&alpha_alias_plan),
        vec!["packages/alpha/src/alpha.test.ts"]
    );

    let beta_alias_plan = run_cli(&[
        "test",
        "plan",
        "jest",
        "--root",
        root_str,
        "--changed-file",
        "packages/beta/lib/helper.ts",
        "--json",
    ]);
    assert_eq!(
        selected_files(&beta_alias_plan),
        vec!["packages/beta/src/beta.test.ts"]
    );
}

#[test]
fn jest_dynamic_setup_warns_and_falls_back_to_owning_project_only() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-projects-dynamic");
    let plan = run_cli(&[
        "test",
        "plan",
        "jest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "packages/dynamic/setup/dynamic.ts",
        "--json",
    ]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning["type"] == "jest-setup-dynamic"
            && warning["message"].as_str().unwrap().contains("setupFilesAfterEnv")));
    assert_eq!(
        selected_files(&plan),
        ["packages/dynamic/src/dynamic.test.ts"]
    );
}

#[test]
fn jest_walks_shared_sources_per_project_and_reports_only_dynamic_spreads() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-projects-spread");
    for (changed, expected) in [
        ("alpha/helper.ts", "alpha/example.test.ts"),
        ("beta/helper.ts", "beta/example.test.ts"),
        ("alpha/setup.ts", "alpha/example.test.ts"),
    ] {
        let plan = run_cli(&[
            "test", "plan", "jest", "--root", root.to_str().unwrap(), "--changed-file", changed, "--json",
        ]);
        assert_eq!(selected_files(&plan), vec![expected], "{plan}");
        let warnings = plan["warnings"].as_array().unwrap();
        assert!(warnings.iter().any(|w| w["type"] == "jest-setup-dynamic"));
        assert!(warnings.iter().any(|w| w["type"] == "test-config-fallback"));
    }
}

#[test]
fn jest_warns_for_each_unresolved_spread_and_terminates_import_cycles() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-spread-fallback");
    let plan = run_cli(&[
        "test",
        "plan",
        "jest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "jest.config.js",
        "--json",
    ]);
    let lines = plan["warnings"].as_array().unwrap().iter()
        .filter(|warning| warning["type"] == "jest-setup-dynamic")
        .map(|warning| warning["line"].as_u64().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(lines, [8, 9, 10, 11].into_iter().collect(), "{plan}");
}

#[test]
fn jest_policy_keeps_shared_aliases_and_directory_globs_respect_roots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-projects-review");
    for (changed, expected) in [
        ("packages/web/spec/nested.ts", vec![]),
        (
            "packages/app/value.ts",
            vec![
                "packages/app/src/spec/one.test.ts",
                "packages/app/src/spec/two.test.ts",
            ],
        ),
        (
            "packages/web/setup.ts",
            vec!["packages/web/src/spec/inside.test.ts"],
        ),
    ] {
        let plan = run_cli(&[
            "test",
            "plan", "jest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--json",
        ]);
        assert_eq!(selected_files(&plan), expected, "{plan:#}");
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    }
}

#[test]
fn jest_config_file_glob_owns_setup_changes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-config-glob");
    let plan = run_cli(&[
        "test",
        "plan", "jest",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "packages/app/setup.js",
        "--json",
    ]);
    assert_eq!(selected_files(&plan), vec!["packages/app/app.test.js"]);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        plan["selected_tests"][0]["targets"][0]["runner_args"][3],
        "app"
    );
}

#[test]
fn jest_lookaround_preserves_valid_matches_and_setup_edge_fields() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-lookaround");
    let root = root.to_str().unwrap();
    let plan = run_cli(&[
        "test", "plan", "jest", "--full-suite-threshold=off", "--root", root, "--changed-file", "after.js", "--json",
    ]);
    let impact = run_cli(&["tests", "impact", "down.js", "--root", root, "--json"]);
    assert_eq!(selected_files(&plan), ["keep.test.js"]);
    assert_eq!(selected_files(&impact), ["keep.test.js"]);
    assert_eq!(plan["warnings"], impact["warnings"]);
    let report = serde_json::json!({
        "after": plan["selected_tests"][0]["reasons"],
        "teardown": impact["selected_tests"][0]["reasons"],
        "warnings": plan["warnings"],
    });
    insta::with_settings!({prepend_module_to_snapshot => false, omit_expression => true}, {
        insta::assert_snapshot!("jest_lookaround", serde_json::to_string_pretty(&report).unwrap());
    });
}

#[test]
fn jest_custom_factory_glob_keeps_scoped_and_deleted_mapper_dependencies() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-review-cases");
    let diff = root.join("deleted.diff");
    for (option, input) in [
        ("--changed-file", "shared/leaf.js"),
        ("--diff", diff.to_str().unwrap()),
    ] {
        let plan = run_cli(&[
            "tests", "plan", "jest", "--full-suite-threshold=off", "--root", root.to_str().unwrap(), option, input, "--json",
        ]);
        assert_eq!(
            selected_files(&plan),
            ["app/order.contract.js", "app/order.integration.js"],
            "{plan:#}"
        );
        assert_eq!(plan["warnings"], serde_json::json!([]));
        let grouped = &plan["execution_targets"][0];
        assert_eq!(grouped["runner_args"].as_array().unwrap().last().unwrap(), "--runTestsByPath");
        assert_eq!(grouped["test_files"].as_array().unwrap().len(), 2);
    }
}

#[test]
fn jest_dynamic_projects_warn_or_fail_under_strict_policy() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-review-cases");
    let args = [
        "tests", "plan", "jest", "--root", root.to_str().unwrap(), "--config", "dynamic.yml",
        "--changed-file", "shared/leaf.js", "--json",
    ];
    let plan = run_cli(&args);
    assert_eq!(plan["fallback_triggered"], true);
    assert!(plan["warnings"].as_array().unwrap().iter().any(|warning| {
        warning["type"] == "test-config-fallback"
            && warning["message"].as_str().unwrap().contains("Jest")
    }), "{plan:#}");
    let impact = run_cli(&[
        "tests", "impact", "shared/leaf.js", "--root", root.to_str().unwrap(),
        "--config", "dynamic.yml", "--json",
    ]);
    assert_eq!(impact["warnings"], plan["warnings"]);
    assert_eq!(impact["fallback_triggered"], true);
    assert_eq!(impact["fallback_reason"], plan["fallback_reason"]);
    let strict = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--unresolved-config", "error"])
        .output()
        .unwrap();
    assert!(!strict.status.success());
    assert!(String::from_utf8_lossy(&strict.stderr).contains("Jest"));
}

#[test]
fn jest_unresolved_spreads_keep_literal_siblings_and_opaque_factories_warn() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-review-cases");
    let plan = run_cli(&[
        "tests", "plan", "jest", "--root", root.to_str().unwrap(), "--config", "partial.yml",
        "--changed-file", "app/order.contract.js", "--json",
    ]);
    assert_eq!(selected_files(&plan), ["app/order.contract.js"]);
    let files = plan["warnings"].as_array().unwrap().iter()
        .filter(|warning| warning["type"] == "test-config-fallback")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(files, ["opaque.config.js", "partial.config.js"]);
}

#[test]
fn jest_single_star_matches_the_root_component_without_selecting_siblings() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/jest-root-star");
    let plan = run_cli(&[
        "test",
        "plan", "jest",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "setup.js",
        "--json",
    ]);
    assert_eq!(selected_files(&plan), vec!["src/example.test.js"]);
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jest_replaces_setup_fields_and_resolves_workspace_targets() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-review-recovery");
    for (changed, expected) in [
        ("old.js", vec![]),
        ("new.js", vec!["example.test.js"]),
        ("packages/theme/index.js", vec!["example.test.js"]),
    ] {
        let plan = run_cli(&[
            "tests",
            "plan", "jest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--json",
        ]);
        assert_eq!(plan["warnings"], serde_json::json!([]), "{plan}");
        assert_eq!(selected_files(&plan), expected, "{plan}");
    }
}

#[test]
fn jest_unreadable_options_follow_the_config_policy() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-review-recovery");
    for config in [
        "dynamic.js.yml",
        "spread.js.yml",
        "root.js.yml",
        "projects.js.yml",
        "invalid.json.yml",
    ] {
        let args = [
            "tests",
            "plan", "jest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--changed-file",
            "example.test.js",
            "--json",
        ];
        let plan = run_cli(&args);
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["type"] == "test-config-fallback"),
            "{config} {plan}"
        );
        assert_eq!(selected_files(&plan), ["example.test.js"]);
        let strict = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(args)
            .args(["--unresolved-config", "error"])
            .output()
            .unwrap();
        assert!(!strict.status.success(), "{config}");
    }
}
