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

#[test]
fn jest_docblock_environment_partitions_tests_in_one_project() {
    // A docblock jsdom test resolves the browser branch; the plain node test
    // beside it keeps the node branch of the same workspace import. Runner
    // edges are additive over the base graph, so the node target also keeps
    // the base edge into the jsdom test: over-selected, never missed.
    assert_eq!(
        selected("docblock", "packages/lib/src/browser.js"),
        ["packages/app/dom.test.js"]
    );
    assert_eq!(
        selected("docblock", "packages/lib/src/node.js"),
        ["packages/app/dom.test.js", "packages/app/plain.test.js"]
    );
}

#[test]
fn jest_docblock_strict_parsing_follows_jest() {
    // Jest reads only the first block comment: a line-comment pragma and a
    // docblock behind a license comment leave both tests under the project's
    // node environment, so the browser target selects neither. A multi-line
    // `@jest-environment-options` value joins into valid JSON, selects the
    // browser branch, and raises no warning.
    assert_eq!(
        selected("docblock-strict", "packages/lib/src/browser.js"),
        ["packages/app/multiline-options.test.js"]
    );
    let node = selected("docblock-strict", "packages/lib/src/node.js");
    for test in [
        "packages/app/line-comment.test.js",
        "packages/app/second-comment.test.js",
    ] {
        assert!(node.iter().any(|path| path == test), "{test}: {node:?}");
    }
    let plan = plan("docblock-strict", "packages/lib/src/browser.js");
    assert!(
        plan["warnings"].as_array().unwrap().is_empty(),
        "{plan}"
    );
}

#[test]
fn jest_docblock_options_merge_over_project_environment_options() {
    // Project conditions still apply when the docblock options do not replace
    // them; an explicit empty list in the docblock replaces them instead.
    assert_eq!(
        selected("docblock-options", "packages/lib/src/browser.js"),
        ["packages/app/opts.test.js"]
    );
    assert_eq!(
        selected("docblock-options", "packages/lib/src/tools.js"),
        ["packages/app/replaced.test.js"]
    );
}

#[test]
fn jest_docblock_unknown_environment_keeps_everything_with_a_warning() {
    for source in ["browser", "node", "tools"] {
        assert_eq!(
            selected("docblock-unknown", &format!("packages/lib/src/{source}.js")),
            ["packages/app/unknown.test.js"],
            "{source}"
        );
    }
    let plan = plan("docblock-unknown", "packages/lib/src/browser.js");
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
fn jest_preset_environment_applies_unless_the_project_overrides_it() {
    assert_eq!(
        selected("preset", "packages/lib/src/browser.js"),
        ["packages/app/dom.test.js"]
    );
    // Additive runner edges: the node target also keeps the base edge into
    // the jsdom test.
    assert_eq!(
        selected("preset", "packages/lib/src/node.js"),
        ["packages/app/dom.test.js", "packages/app/node.test.js"]
    );
}

#[test]
fn unreadable_jest_preset_keeps_every_conditional_target_with_a_warning() {
    for source in ["browser", "node", "tools"] {
        assert_eq!(
            selected("preset-unread", &format!("packages/lib/src/{source}.js")),
            ["packages/app/use.test.js"],
            "{source}"
        );
    }
    let plan = plan("preset-unread", "packages/lib/src/browser.js");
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
fn unreadable_jest_preset_without_conditional_targets_stays_silent() {
    let plan = plan("preset-plain", "packages/lib/src/tools.js");
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan}");
}

#[test]
fn dynamic_jest_preset_keeps_every_conditional_target_with_config_warning() {
    for source in ["browser", "node", "tools"] {
        assert_eq!(
            selected("preset-dynamic", &format!("packages/lib/src/{source}.js")),
            ["packages/app/use.test.js"],
            "{source}"
        );
    }
    let dynamic = plan("preset-dynamic", "packages/lib/src/browser.js");
    assert!(
        dynamic["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "test-config-fallback"
                && warning["file"] == "jest.config.cjs"
                && warning["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("Cannot determine Jest export conditions"))
        }),
        "{dynamic}"
    );
    let plain = plan("preset-dynamic-plain", "packages/lib/src/tools.js");
    assert_eq!(plain["warnings"], serde_json::json!([]), "{plain}");
}

#[test]
fn jest_docblock_in_unowned_file_does_not_warn_while_owned_docblock_still_applies() {
    assert_eq!(
        selected("docblock-unowned", "packages/lib/src/browser.js"),
        ["packages/app/dom.test.js"]
    );
    let plan = plan("docblock-unowned", "packages/lib/src/browser.js");
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan}");
    let checks = query("docblock-unowned", &["impacted-checks", "packages/lib/src/browser.js"], true);
    assert_eq!(checks["warnings"], serde_json::json!([]), "{checks}");
}

#[test]
fn repeated_jest_docblock_options_reports_pragma_line_and_mentions_repeated_pragma() {
    for source in ["browser", "node", "tools"] {
        assert_eq!(
            selected("docblock-repeated", &format!("packages/lib/src/{source}.js")),
            ["packages/app/repeated.test.js"],
            "{source}"
        );
    }
    let plan = plan("docblock-repeated", "packages/lib/src/browser.js");
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["file"] == "packages/app/repeated.test.js"
                && warning["line"] == 3
                && warning["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("repeats a pragma"))
        }),
        "{plan}"
    );
}
