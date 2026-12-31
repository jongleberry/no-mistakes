//! Tests for emitted-output links that cross forced tsconfig and skipped-source boundaries.

use std::path::Path;
use std::process::Command;

fn run_cli(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run no-mistakes")
}

fn materialize(name: &str) -> tempfile::TempDir {
    super::saved_fixture::materialize("emitted-test-sources", name)
}

fn commit_change(root: &Path, diff: &str) {
    crate::git_tracked_rule::git(root, &["init", "-q", "--initial-branch=main"]);
    crate::git_tracked_rule::git(root, &["add", "."]);
    let identity = [
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.invalid",
        "-c",
        "commit.gpgsign=false",
    ];
    let base = ["commit", "-qm", "base"];
    crate::git_tracked_rule::git(root, &[&identity[..], &base[..]].concat());
    crate::git_tracked_rule::git(root, &["apply", diff]);
    let change = ["commit", "-qam", "change"];
    crate::git_tracked_rule::git(root, &[&identity[..], &change[..]].concat());
}

fn json_output(output: std::process::Output) -> serde_json::Value {
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn selected_tests(plan: &serde_json::Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["test_file"].as_str())
        .collect()
}

fn dependent_paths(report: &serde_json::Value) -> Vec<&str> {
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["path"].as_str())
        .collect()
}

fn tests_plan(root: &Path, config: &str, extra: &[&str]) -> serde_json::Value {
    let mut args = vec![
        "tests",
        "plan",
        "node",
        "--root",
        ".",
        "--config",
        config,
        "--base",
        "HEAD~1",
        "--head",
        "HEAD",
        "--full-suite-threshold",
        "off",
        "--json",
    ];
    args.extend_from_slice(extra);
    json_output(run_cli(root, &args))
}

fn dependents(root: &Path, source: &str, extra: &[&str]) -> serde_json::Value {
    let mut args = vec!["dependents", "--root", ".", source, "--format", "json"];
    args.extend_from_slice(extra);
    json_output(run_cli(root, &args))
}

fn impacted_checks(root: &Path, config: &str, extra: &[&str]) -> serde_json::Value {
    let mut args = vec![
        "impacted-checks",
        "--root",
        ".",
        "--config",
        config,
        "--base",
        "HEAD~1",
        "--head",
        "HEAD",
        "--json",
    ];
    args.extend_from_slice(extra);
    json_output(run_cli(root, &args))
}

fn check_includes_test(report: &serde_json::Value, test_file: &str) -> bool {
    report["checks"].as_array().unwrap().iter().any(|check| {
        check["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file.as_str() == Some(test_file))
    })
}

#[test]
fn forced_tsconfig_in_subfolder_selects_test_importing_emitted_output() {
    let fixture = materialize("forced-tsconfig-subdir");
    let root = fixture.path();
    commit_change(root, "pure.change.diff");

    let plan = tests_plan(
        root,
        "no-mistakes.yml",
        &["--tsconfig", "config/tsconfig.json"],
    );
    assert_eq!(selected_tests(&plan), vec!["test/pure.test.js"], "{plan}");
    assert!(plan.get("unaccounted_changed_files").is_none(), "{plan}");

    let deps = dependents(root, "src/pure.ts", &["--tsconfig", "config/tsconfig.json"]);
    let paths = dependent_paths(&deps);
    assert!(paths.contains(&"dist/pure.js"), "{deps}");
    assert!(paths.contains(&"test/pure.test.js"), "{deps}");

    let impacted = impacted_checks(
        root,
        "no-mistakes.yml",
        &["--tsconfig", "config/tsconfig.json"],
    );
    assert!(
        check_includes_test(&impacted, "test/pure.test.js"),
        "{impacted}"
    );
}

#[test]
fn builtin_skipped_source_under_rootdir_selects_test_importing_emitted_output() {
    let fixture = materialize("builtin-skipped-source");
    let root = fixture.path();
    commit_change(root, "generated.change.diff");

    let plan = tests_plan(root, ".no-mistakes.yml", &[]);
    assert_eq!(
        selected_tests(&plan),
        vec!["test/generated.test.js"],
        "{plan}"
    );
    assert!(plan.get("unaccounted_changed_files").is_none(), "{plan}");

    let deps = dependents(root, "src/build/generated.ts", &[]);
    let paths = dependent_paths(&deps);
    assert!(paths.contains(&"dist/build/generated.js"), "{deps}");
    assert!(paths.contains(&"test/generated.test.js"), "{deps}");
    assert!(!paths.contains(&"dist/generated/hidden.js"), "{deps}");
    assert!(!paths.contains(&"test/hidden.test.js"), "{deps}");

    let impacted = impacted_checks(root, ".no-mistakes.yml", &[]);
    assert!(
        check_includes_test(&impacted, "test/generated.test.js"),
        "{impacted}"
    );
}

#[test]
fn configured_skipped_source_gets_no_emitted_output_link() {
    let fixture = materialize("builtin-skipped-source");
    let root = fixture.path();
    commit_change(root, "hidden.change.diff");

    let plan = tests_plan(root, ".no-mistakes.yml", &[]);
    assert!(selected_tests(&plan).is_empty(), "{plan}");

    let deps = dependents(root, "src/generated/hidden.ts", &[]);
    let paths = dependent_paths(&deps);
    assert!(!paths.contains(&"dist/generated/hidden.js"), "{deps}");
    assert!(!paths.contains(&"test/hidden.test.js"), "{deps}");

    let impacted = impacted_checks(root, ".no-mistakes.yml", &[]);
    assert!(
        !check_includes_test(&impacted, "test/hidden.test.js"),
        "{impacted}"
    );
}

#[test]
fn jest_impact_follows_an_unbuilt_output_to_its_source() {
    let fixture = materialize("jest-closure");
    let root = fixture.path();
    assert!(!root.join("lib/dist/value.js").exists());
    let report = json_output(run_cli(
        root,
        &["impacted-checks", "lib/src/value.ts", "--root", "."],
    ));
    assert_eq!(
        report["checks"][0]["files"],
        serde_json::json!(["e2e/value.test.ts"]),
        "{report}"
    );
    assert_eq!(report["fallback_triggered"], false, "{report}");
}
