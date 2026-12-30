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
