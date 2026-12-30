// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn plan(runner: &str, case: &str, changed: &str, setting: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(format!("partial-{runner}-{case}"));
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["tests", "plan", runner, "--root"])
        .arg(root)
        .args([
            "--changed-file",
            changed,
            "--full-suite-threshold",
            "off",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    let config = if case.starts_with("workspace") {
        "vitest.workspace.mjs".to_owned()
    } else {
        format!("{runner}.config.mjs")
    };
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["file"] == config && warning["message"].as_str().unwrap().contains(setting)
        }),
        "{case} {plan}"
    );
    plan["selected_tests"].clone()
}

#[test]
fn jest_keeps_the_child_target_and_plans_the_dynamic_sibling() {
    let tests = plan("jest", "projects", "source.js", "projects");
    assert_eq!(tests[0]["test_file"], "added/case.test.js");
    assert_eq!(tests[0]["targets"][0]["config"], "jest.config.mjs");
    assert_eq!(tests[1]["test_file"], "known/case.custom.js");
    assert_eq!(tests[1]["targets"][0]["config"], "known/jest.config.cjs");
}

#[test]
fn imported_setup_changes_only_select_the_owning_project() {
    let tests = plan("vitest", "setupFiles-import", "added.js", "setupFiles");
    assert_eq!(tests.as_array().unwrap().len(), 1);
    assert_eq!(tests[0]["test_file"], "known/case.test.js");
    assert_eq!(tests[0]["targets"][0]["project"], "one");
}

#[test]
fn partial_settings_keep_readable_tests_and_cover_unread_entries() {
    for (runner, case, change, setting) in [
        ("vitest", "include-import", "source.js", "include"),
        ("vitest", "include-callback", "source.js", "include"),
        ("vitest", "workspace-import", "source.js", "projects"),
        ("vitest", "projects-barrel", "source.js", "projects"),
        ("vitest", "projects-package", "source.js", "projects"),
        (
            "jest",
            "moduleNameMapper-spread",
            "added.js",
            "moduleNameMapper",
        ),
        ("jest", "setupFiles-callback", "added.js", "setupFiles"),
    ] {
        let tests = plan(runner, case, change, setting);
        let added = if setting == "include" {
            "added/case.check.js"
        } else {
            "added/case.test.js"
        };
        assert_eq!(tests[0]["test_file"], added, "{case} {tests}");
        assert_eq!(
            tests[1]["test_file"], "known/case.test.js",
            "{case} {tests}"
        );
    }
}

#[test]
fn workspace_reports_the_partial_include_only_on_its_child_config() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/vitest-config-owners");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["tests", "plan", "vitest", "--root"])
        .arg(root)
        .args([
            "--config",
            "forms/workspace-json.yml",
            "--changed-file",
            "packages/ui/src/label.ts",
            "--full-suite-threshold",
            "off",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan}");
    assert_eq!(warnings[0]["file"], "packages/ui/vitest.config.ts");
    assert!(warnings[0]["message"].as_str().unwrap().contains("include"));
}
