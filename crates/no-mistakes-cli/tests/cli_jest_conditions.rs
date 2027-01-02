// no-mistakes-disable-file test-correspondence: exercises the CLI's prepared runner graph
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn query_in(root: PathBuf, args: &[&str], success: bool) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .arg("--root")
        .arg(root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(
        output.status.success(),
        success,
        "{:?} {} {}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn query(case: &str, args: &[&str], success: bool) -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(format!("jest-conditions-{case}"));
    query_in(root, args, success)
}

fn plan(case: &str, source: &str) -> Value {
    query(
        case,
        &[
            "tests",
            "plan",
            "jest",
            "--changed-file",
            source,
            "--full-suite-threshold",
            "off",
        ],
        true,
    )
}

fn selected(case: &str, source: &str) -> Vec<String> {
    let plan = plan(case, source);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_owned())
        .collect()
}

fn check_includes_test(case: &str, source: &str, test: &str) {
    let checks = query(case, &["impacted-checks", source], true);
    assert!(
        checks["checks"].as_array().unwrap().iter().any(|check| {
            check["name"] == "jest"
                && check["files"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|path| path == test)
        }),
        "{case}: {checks}"
    );
}

#[test]
fn jest_conditions_reach_workspace_consumers_without_changing_node_resolution() {
    let browser = "packages/lib/src/browser.js";
    let test = "packages/app/use.test.js";
    for case in ["exports", "imports"] {
        assert_eq!(selected(case, browser), [test], "{case}");
        check_includes_test(case, browser, test);
        let graph = query(case, &["dependents", browser], true);
        assert_eq!(graph["files"], serde_json::json!([]), "{graph}");
    }
    let exports = query("exports", &["resolve-check", "packages/app/use.test.js"], true);
    assert_eq!(
        exports["imports"][0]["runtimeTarget"],
        "packages/lib/src/node.js"
    );
    let imports = query("imports", &["resolve-check", "packages/lib/loader.js"], true);
    assert_eq!(
        imports["imports"][0]["runtimeTarget"],
        "packages/lib/src/default.js"
    );
}

#[test]
fn jest_conditions_keep_import_and_require_branches_separate() {
    assert_eq!(
        selected("import-require", "packages/lib/src/esm-browser.js"),
        ["packages/app/esm.test.mjs"]
    );
    assert_eq!(
        selected("import-require", "packages/lib/src/cjs-browser.js"),
        ["packages/app/cjs.test.cjs"]
    );
}

#[test]
fn jest_conditions_follow_projects_shared_config_and_environment_defaults() {
    assert_eq!(
        selected("projects", "packages/lib/src/browser.js"),
        [
            "packages/app/browser.test.js",
            "packages/app/dom-default.test.js"
        ]
    );
    assert_eq!(
        selected("projects", "packages/lib/src/server.js"),
        ["packages/app/server.test.js"]
    );
    assert_eq!(
        selected("projects", "packages/lib/src/tools.js"),
        ["packages/app/empty.test.js"]
    );
}

#[test]
fn unread_jest_conditions_keep_every_conditional_target_with_a_warning() {
    for source in ["browser", "node", "tools"] {
        assert_eq!(
            selected("unread", &format!("packages/lib/src/{source}.js")),
            ["packages/app/use.test.js"],
            "{source}"
        );
    }
    let plan = plan("unread", "packages/lib/src/browser.js");
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["message"]
                .as_str()
                .is_some_and(|message| message.contains("Cannot determine Jest export conditions"))
        }),
        "{plan}"
    );
}

#[test]
fn jest_conditions_do_not_change_the_vitest_control_plan() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-conditions-imports");
    let plan = query_in(
        root,
        &[
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "packages/lib/dev.js",
            "--full-suite-threshold",
            "off",
        ],
        true,
    );
    let files = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(files, ["packages/app/use.test.js"], "{plan}");
}
