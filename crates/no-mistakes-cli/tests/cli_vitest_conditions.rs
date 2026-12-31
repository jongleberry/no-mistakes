// no-mistakes-disable-file test-correspondence: exercises the CLI's prepared runner graph
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn query(case: &str, args: &[&str], success: bool) -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(format!("vitest-conditions-{case}"));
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

fn selected(case: &str, source: &str) -> Vec<String> {
    let plan = query(
        case,
        &[
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            source,
            "--full-suite-threshold",
            "off",
        ],
        true,
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn vitest_conditions_reach_workspace_consumers_without_changing_node_resolution() {
    let dev = "packages/lib/dev.js";
    let test = "packages/app/use.test.js";
    for case in ["imports", "exports"] {
        assert_eq!(selected(case, dev), [test], "{case}");
        let checks = query(case, &["impacted-checks", dev], true);
        assert!(
            checks["checks"].as_array().unwrap().iter().any(|check| {
                check["name"] == "vitest"
                    && check["files"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|path| path == test)
            }),
            "{case}: {checks}"
        );
        let graph = query(case, &["dependents", dev], true);
        assert_eq!(graph["files"], serde_json::json!([]), "{graph}");
    }
    let imports = query("imports", &["resolve-check", "packages/lib/tool.js"], true);
    assert_eq!(
        imports["imports"][0]["runtimeTarget"],
        "packages/lib/prod.js"
    );
    let exports = query("exports", &["resolve-check", test], false);
    assert_eq!(exports["unresolved"], serde_json::json!(["kit/tool"]));
}

#[test]
fn vitest_conditions_follow_project_ownership_and_unknown_lists() {
    for (source, expected) in [
        ("server", vec!["opaque", "server", "shared"]),
        ("client", vec!["client", "opaque", "shared"]),
        ("hidden", vec!["opaque"]),
        ("dev", vec!["mode", "opaque"]),
        ("prod", vec!["mode", "opaque"]),
    ] {
        let files = selected("projects", &format!("packages/lib/{source}.js"));
        let wanted = expected
            .iter()
            .map(|name| format!("packages/app/{name}.test.js"))
            .collect::<Vec<_>>();
        assert_eq!(files, wanted, "{source}");
    }
}

#[test]
fn vitest_conditions_apply_without_a_config_file() {
    assert_eq!(
        selected("defaults", "packages/lib/dev.js"),
        ["packages/app/use.test.js"]
    );
}

#[test]
fn vitest_conditions_follow_private_redirects_in_json_workspaces() {
    assert_eq!(
        selected("json", "packages/lib/worker.js"),
        ["packages/app/use.test.js"]
    );
}

#[test]
fn vitest_browser_projects_skip_node_branches_in_exports_and_imports() {
    for source in ["packages/ui/browser.js", "packages/ui/view.js", "local.js"] {
        assert_eq!(
            selected("node", source),
            ["first.test.js", "inherited.test.js", "last.test.js"],
            "{source}"
        );
    }
    for source in ["packages/ui/node.js", "node.js"] {
        let files = selected("node", source);
        for test in ["dom.test.js", "happy.test.js"] {
            assert!(files.iter().any(|file| file == test), "{source}: {files:?}");
        }
    }
}

#[test]
fn vitest_dynamic_extends_keeps_both_condition_lists() {
    for source in ["foo.js", "bar.js"] {
        assert_eq!(selected("extends", source), ["use.test.js"], "{source}");
    }
}
