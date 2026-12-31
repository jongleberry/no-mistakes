use super::{fixture, plan, run, selected_files, stdout};

#[test]
fn test_plan_unconfigured_runner_warns_on_empty_plan() {
    let root = fixture("jest-test-plan");
    let output = run(&[
        "test",
        "plan",
        "jest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("vitest-only.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "src/value.ts",
        "--json",
    ]);
    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(selected_files(&plan).is_empty(), "{plan:#}");
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan:#}");
    assert_eq!(warnings[0]["type"], "unconfigured-test-runner");
    assert_eq!(warnings[0]["file"], "tests.jest");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.contains("`jest`"), "{message}");
    assert!(message.contains("`vitest`"), "{message}");
}

#[test]
fn test_plan_unconfigured_runner_warning_reaches_stderr_for_paths() {
    let root = fixture("jest-test-plan");
    let output = run(&[
        "test",
        "plan",
        "jest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("vitest-only.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "src/value.ts",
        "--format",
        "paths",
    ]);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unconfigured runner `jest`"), "{stderr}");
    assert!(stderr.contains("`vitest`"), "{stderr}");
}

#[test]
fn test_plan_no_configured_runners_stays_quiet() {
    let root = fixture("no-runner-test-plan");
    let plan = plan("jest", &root, "src/value.ts");
    assert!(selected_files(&plan).is_empty(), "{plan:#}");
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan:#}");
}

#[test]
fn test_plan_configured_runner_stays_quiet_on_empty_plan() {
    let root = fixture("jest-test-plan");
    let plan = plan("jest", &root, "empty.no-mistakes.yml");
    assert!(selected_files(&plan).is_empty(), "{plan:#}");
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan:#}");
}

#[test]
fn test_plan_unconfigured_runner_with_selected_tests_stays_quiet() {
    let root = fixture("no-runner-test-plan");
    let output = run(&[
        "test",
        "plan",
        "--full-suite-threshold=off",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("jest-only.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "src/value.ts",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(selected_files(&plan), vec!["src/value.test.ts"], "{plan:#}");
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan:#}");
}

#[test]
fn test_plan_jest_selects_owning_import_test() {
    let root = fixture("jest-test-plan");
    let plan = plan("jest", &root, "src/value.ts");
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(selected_files(&plan), vec!["src/value.test.ts"]);
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan:#}");
    let target = &plan["selected_tests"][0]["targets"][0];
    assert_eq!(target["runner"], "jest");
    assert_eq!(target["base_command"], serde_json::json!(["jest"]));
    assert_eq!(target["config"], "jest.config.js");
    assert_eq!(
        target["runner_args"],
        serde_json::json!(["--config", "jest.config.js", "src/value.test.ts"])
    );
}

#[test]
fn test_plan_jest_empty_configs_selects_nothing() {
    let root = fixture("jest-test-plan");
    let output = run(&[
        "test",
        "plan",
        "jest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("empty.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "src/value.ts",
        "--json",
    ]);
    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(selected_files(&plan).is_empty());
}

#[test]
fn test_plan_discovered_vitest_layouts_stay_quiet_for_unrelated_changes() {
    let cases = [
        (
            "vitest-discovery-vite-config",
            "src/a.ts",
            "src/a.test.ts",
        ),
        (
            "vitest-discovery-nested-config",
            "packages/p/src/a.ts",
            "packages/p/src/a.test.ts",
        ),
        (
            "vitest-discovery-workspace",
            "src/a.ts",
            "src/a.test.ts",
        ),
    ];
    for (name, changed, test_file) in cases {
        let root = fixture(name);
        let impacted = plan("vitest", &root, changed);
        assert_eq!(selected_files(&impacted), vec![test_file], "{impacted:#}");
        assert_eq!(impacted["warnings"], serde_json::json!([]), "{impacted:#}");

        let unrelated = plan("vitest", &root, "README.md");
        assert!(selected_files(&unrelated).is_empty(), "{unrelated:#}");
        assert_eq!(unrelated["warnings"], serde_json::json!([]), "{unrelated:#}");
    }
}

#[test]
fn test_plan_discovered_nested_playwright_stays_quiet_for_unrelated_changes() {
    let root = fixture("playwright-discovery-nested");
    let impacted = plan(
        "playwright",
        &root,
        "packages/e2e/playwright/helper.ts",
    );
    assert_eq!(
        selected_files(&impacted),
        vec!["packages/e2e/playwright/a.spec.ts"],
        "{impacted:#}"
    );
    assert_eq!(impacted["warnings"], serde_json::json!([]), "{impacted:#}");

    let unrelated = plan("playwright", &root, "README.md");
    assert!(selected_files(&unrelated).is_empty(), "{unrelated:#}");
    assert_eq!(unrelated["warnings"], serde_json::json!([]), "{unrelated:#}");
}

#[test]
fn test_plan_unconfigured_jest_lists_discovered_vitest_and_playwright() {
    for name in [
        "vitest-discovery-vite-config",
        "vitest-discovery-nested-config",
        "vitest-discovery-workspace",
        "playwright-discovery-nested",
    ] {
        let root = fixture(name);
        let plan = plan("jest", &root, "README.md");
        assert!(selected_files(&plan).is_empty(), "{plan:#}");
        let warnings = plan["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{plan:#}");
        assert_eq!(warnings[0]["type"], "unconfigured-test-runner");
        assert_eq!(warnings[0]["file"], "tests.jest");
        let message = warnings[0]["message"].as_str().unwrap();
        assert!(message.contains("`vitest`"), "{message}");
        assert!(message.contains("`playwright`"), "{message}");
    }
}

#[test]
fn test_plan_vite_config_without_a_test_block_is_not_vitest_evidence() {
    let root = fixture("vite-without-test-block");
    let output = run(&[
        "test",
        "plan",
        "jest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("playwright-only.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "README.md",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan:#}");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.contains("`playwright`"), "{message}");
    assert!(!message.contains("`vitest`"), "{message}");
}

#[test]
fn test_plan_nested_plugin_test_block_is_not_vitest_evidence() {
    let root = fixture("vite-nested-test-block");
    let output = run(&[
        "test",
        "plan",
        "jest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("playwright-only.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "README.md",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan:#}");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.contains("`playwright`"), "{message}");
    assert!(!message.contains("`vitest`"), "{message}");
}

#[test]
fn test_plan_vite_test_reference_and_merge_config_count_as_vitest_evidence() {
    for name in ["vite-test-shorthand", "vite-test-merge-config"] {
        let root = fixture(name);
        let output = run(&[
            "test",
            "plan",
            "jest",
            "--root",
            root.to_str().unwrap(),
            "--config",
            root.join("playwright-only.no-mistakes.yml").to_str().unwrap(),
            "--changed-file",
            "README.md",
            "--json",
        ]);
        assert!(
            output.status.success(),
            "{name}: stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let warnings = plan["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{name}: {plan:#}");
        let message = warnings[0]["message"].as_str().unwrap();
        assert!(message.contains("`playwright`"), "{name}: {message}");
        assert!(message.contains("`vitest`"), "{name}: {message}");
    }
}

#[cfg(unix)]
#[test]
fn test_plan_unreadable_vite_config_keeps_jest_plan_quiet() {
    use std::os::unix::fs::PermissionsExt;

    let source = fixture("vitest-unreadable-config");
    let materialized = crate::saved_fixture::materialize_path(&source);
    let root = materialized.path();
    let vite_config = root.join("vite.config.ts");
    std::fs::set_permissions(&vite_config, std::fs::Permissions::from_mode(0o000)).unwrap();
    let output = run(&[
        "test",
        "plan",
        "jest",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("playwright-only.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "README.md",
        "--json",
    ]);
    std::fs::set_permissions(&vite_config, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(selected_files(&plan).is_empty(), "{plan:#}");
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan:#}");
}

#[test]
fn test_plan_unconfigured_cargo_points_to_tests_rust() {
    let root = fixture("cargo-runner-warning");
    let output = run(&[
        "test",
        "plan",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("vitest-only.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "README.md",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(selected_files(&plan).is_empty(), "{plan:#}");
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan:#}");
    assert_eq!(warnings[0]["type"], "unconfigured-test-runner");
    assert_eq!(warnings[0]["file"], "tests.rust");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.contains("Configure `tests.rust`"), "{message}");
    assert!(!message.contains("tests.cargo"), "{message}");
}

#[test]
fn test_plan_cargo_loads_the_tests_rust_configuration_the_warning_names() {
    let root = fixture("cargo-runner-warning");
    let output = run(&[
        "test",
        "plan",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--config",
        root.join("rust.no-mistakes.yml").to_str().unwrap(),
        "--changed-file",
        "app/src/lib.rs",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(
        !plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "unconfigured-test-runner"
        }),
        "{plan:#}"
    );
}
