// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use serde_json::{json, Value};
use std::path::PathBuf;

fn fixture_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-missing-project")
        .join(name)
}

fn run_json(args: &[&str]) -> (Value, String) {
    let output = run(args);
    assert!(
        output.status.success(),
        "args={args:?} stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    (
        serde_json::from_slice(&output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn missing_warnings(report: &Value) -> Vec<&Value> {
    report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == "playwright-project-missing")
        .collect()
}

fn assert_missing_warning(warning: &Value, project: &str, configs: &[&str], file: &str) {
    assert_eq!(warning["type"], "playwright-project-missing", "{warning}");
    assert_eq!(warning["file"], file, "{warning}");
    assert!(warning.get("line").is_none_or(Value::is_null), "{warning}");
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains(project), "{message}");
    for cfg in configs {
        assert!(message.contains(cfg), "{message}");
    }
    assert!(message.contains("Declare"), "{message}");
    assert!(message.contains("remove or rename"), "{message}");
    assert!(
        message.contains(&format!("tests.playwright.projects.{project}")),
        "{message}"
    );
}

#[test]
fn repro_warns_and_keeps_commands_in_impacted_checks_and_tests_plan() {
    let root = fixture_dir("repro");
    let root_str = root.to_str().unwrap();

    let (impacted, _) = run_json(&[
        "impacted-checks",
        "--root",
        root_str,
        "--format",
        "json",
        "spec/basic.spec.ts",
    ]);
    assert_eq!(impacted["fallback_triggered"], false, "{impacted}");
    let checks = impacted["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 2, "{impacted}");
    assert!(checks
        .iter()
        .any(|c| c["command"].as_array().unwrap().contains(&json!("desktop"))));
    assert!(checks.iter().any(|c| c["command"]
        .as_array()
        .unwrap()
        .contains(&json!("obsolete"))));
    let warnings = missing_warnings(&impacted);
    assert_eq!(warnings.len(), 1, "{impacted}");
    assert_missing_warning(
        warnings[0],
        "obsolete",
        &["playwright.config.ts"],
        "playwright.config.ts",
    );

    let (plan, _) = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "spec/basic.spec.ts",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert!(plan["fallback_reason"].is_null(), "{plan}");
    assert!(plan.get("incomplete").is_none(), "{plan}");
    let targets = plan["selected_tests"][0]["targets"].as_array().unwrap();
    assert_eq!(targets.len(), 2, "{plan}");
    assert!(targets.iter().any(|t| t["project"] == "desktop"));
    assert!(targets.iter().any(|t| t["project"] == "obsolete"));
    let plan_warnings = missing_warnings(&plan);
    assert_eq!(plan_warnings.len(), 1, "{plan}");
    assert_eq!(plan_warnings[0], warnings[0], "{plan} vs {impacted}");

    let (strict, _) = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "spec/basic.spec.ts",
        "--full-suite-threshold",
        "off",
        "--unresolved-config",
        "error",
        "--format",
        "json",
    ]);
    assert_eq!(strict["fallback_triggered"], false, "{strict}");
    assert_eq!(missing_warnings(&strict).len(), 1, "{strict}");

    let cmd_output = run(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "spec/basic.spec.ts",
        "--full-suite-threshold",
        "off",
        "--format",
        "commands",
    ]);
    assert!(cmd_output.status.success(), "{cmd_output:?}");
    let cmd_stdout = stdout(&cmd_output);
    assert!(cmd_stdout.contains("--project desktop"), "{cmd_stdout}");
    assert!(cmd_stdout.contains("--project obsolete"), "{cmd_stdout}");
    let cmd_stderr = String::from_utf8_lossy(&cmd_output.stderr);
    assert!(cmd_stderr.contains("obsolete"), "{cmd_stderr}");
    assert!(cmd_stderr.contains("playwright.config.ts"), "{cmd_stderr}");

    let paths_output = run(&[
        "impacted-checks",
        "--root",
        root_str,
        "--format",
        "paths",
        "spec/basic.spec.ts",
    ]);
    assert!(paths_output.status.success(), "{paths_output:?}");
    let paths_stdout = stdout(&paths_output);
    assert!(paths_stdout.contains("--project desktop"), "{paths_stdout}");
    assert!(
        paths_stdout.contains("--project obsolete"),
        "{paths_stdout}"
    );
    let paths_stderr = String::from_utf8_lossy(&paths_output.stderr);
    assert!(paths_stderr.contains("obsolete"), "{paths_stderr}");
    assert!(
        paths_stderr.contains("playwright.config.ts"),
        "{paths_stderr}"
    );

    // Default threshold compacts the plan but preserves the advisory warning.
    let (compact, _) = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "spec/basic.spec.ts",
        "--format",
        "json",
    ]);
    assert_eq!(missing_warnings(&compact).len(), 1, "{compact}");
}

#[test]
fn dynamic_project_lists_emit_no_warning() {
    let root = fixture_dir("dynamic-list");
    let root_str = root.to_str().unwrap();
    let mut unexpected = Vec::new();
    for cfg in [
        "spread.yml",
        "call.yml",
        "env.yml",
        "mutated-project.yml",
        "bound-call.yml",
        "call-alias.yml",
        "call-spread.yml",
        "assign.yml",
        "import-call.yml",
        "import-spread.yml",
        "factory.yml",
        "list-factory.yml",
        "empty-factory.yml",
        "project-alias.yml",
        "alias-spread.yml",
        "import-alias.yml",
        "member-call.yml",
        "root-call.yml",
        "direct-call.yml",
        "write-through-alias.yml",
        "import-write.yml",
        "import-write-alias.yml",
        "double-import.yml",
        "reexport.yml",
        "import-stable.yml",
        "import-default.yml",
        "root-factory.yml",
        "array-spread.yml",
        "stable-list.yml",
        "stable.yml",
    ] {
        let expected = usize::from(matches!(
            cfg,
            "stable.yml" | "import-stable.yml" | "stable-list.yml"
        ));
        let (plan, _) = run_json(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root_str,
            "--config",
            cfg,
            "--changed-file",
            "spec/basic.spec.ts",
            "--full-suite-threshold",
            "off",
            "--format",
            "json",
        ]);
        if missing_warnings(&plan).len() != expected {
            unexpected.push((cfg, "plan"));
        }
        assert!(
            plan["selected_tests"][0]["targets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["project"] == "obsolete"),
            "{cfg}: {plan}"
        );

        let (impacted, _) = run_json(&[
            "impacted-checks",
            "--root",
            root_str,
            "--config",
            cfg,
            "--format",
            "json",
            "spec/basic.spec.ts",
        ]);
        if missing_warnings(&impacted).len() != expected {
            unexpected.push((cfg, "impacted"));
        }
        assert!(
            impacted["checks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|c| c["command"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("obsolete"))),
            "{cfg}: {impacted}"
        );
    }
    assert!(
        unexpected.is_empty(),
        "incorrect warning counts: {unexpected:?}"
    );
}

#[test]
fn no_projects_config_warns_only_when_whole_config_is_read() {
    let root = fixture_dir("no-projects");
    let root_str = root.to_str().unwrap();

    for (cfg, runner_cfg) in [
        ("plain.yml", "plain.config.ts"),
        ("top-level-name.yml", "top-level-name.config.ts"),
    ] {
        let (plan, _) = run_json(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root_str,
            "--config",
            cfg,
            "--changed-file",
            "spec/basic.spec.ts",
            "--full-suite-threshold",
            "off",
            "--format",
            "json",
        ]);
        assert_eq!(plan["fallback_triggered"], false, "{cfg}: {plan}");
        assert!(plan.get("incomplete").is_none(), "{cfg}: {plan}");
        let warnings = missing_warnings(&plan);
        assert_eq!(warnings.len(), 1, "{cfg}: {plan}");
        assert_missing_warning(warnings[0], "obsolete", &[runner_cfg], runner_cfg);
        assert!(plan["selected_tests"][0]["targets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["project"] == "obsolete"));
    }

    for cfg in ["opaque-root.yml", "wrapped.yml"] {
        let (plan, _) = run_json(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root_str,
            "--config",
            cfg,
            "--changed-file",
            "spec/basic.spec.ts",
            "--full-suite-threshold",
            "off",
            "--format",
            "json",
        ]);
        assert!(missing_warnings(&plan).is_empty(), "{cfg}: {plan}");
    }
}

#[test]
fn several_configs_emits_one_warning_per_missing_project_and_respects_dynamic_sibling() {
    let root = fixture_dir("several-configs");
    let root_str = root.to_str().unwrap();

    let (impacted, _) = run_json(&[
        "impacted-checks",
        "--root",
        root_str,
        "--format",
        "json",
        "spec/basic.spec.ts",
        "spec/second.spec.ts",
    ]);
    assert_eq!(impacted["fallback_triggered"], false, "{impacted}");
    let warnings = missing_warnings(&impacted);
    assert_eq!(warnings.len(), 1, "{impacted}");
    assert_missing_warning(
        warnings[0],
        "obsolete",
        &["playwright.a.config.ts", "playwright.b.config.ts"],
        ".no-mistakes.yml",
    );

    let (two, _) = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        "two-missing.yml",
        "--changed-file",
        "spec/basic.spec.ts",
        "--changed-file",
        "spec/second.spec.ts",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert_eq!(two["fallback_triggered"], false, "{two}");
    assert!(two.get("incomplete").is_none(), "{two}");
    let two_warnings = missing_warnings(&two);
    assert_eq!(two_warnings.len(), 2, "{two}");
    assert_missing_warning(
        two_warnings[0],
        "obsolete_a",
        &["playwright.a.config.ts", "playwright.b.config.ts"],
        "two-missing.yml",
    );
    assert_missing_warning(
        two_warnings[1],
        "obsolete_b",
        &["playwright.a.config.ts", "playwright.b.config.ts"],
        "two-missing.yml",
    );

    let (unrelated, _) = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "notes.md",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(missing_warnings(&unrelated).is_empty(), "{unrelated}");

    let (dynamic, _) = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        "one-dynamic.yml",
        "--changed-file",
        "spec/basic.spec.ts",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert!(missing_warnings(&dynamic).is_empty(), "{dynamic}");
}

#[test]
fn project_declared_in_another_config_emits_no_warning() {
    let root = fixture_dir("other-config");
    let root_str = root.to_str().unwrap();

    let (plan, _) = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "spec/basic.spec.ts",
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert!(missing_warnings(&plan).is_empty(), "{plan}");
    assert!(plan["selected_tests"][0]["targets"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t["config"] == "playwright.b.config.ts" && t["project"] == "mobile"));

    let (impacted, _) = run_json(&[
        "impacted-checks",
        "--root",
        root_str,
        "--format",
        "json",
        "spec/basic.spec.ts",
    ]);
    assert_eq!(impacted["fallback_triggered"], false, "{impacted}");
    assert!(missing_warnings(&impacted).is_empty(), "{impacted}");
}
