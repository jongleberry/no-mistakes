// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const EXPECTED_DEPS: [&str; 5] = [
    "dep-alpha",
    "dep-beta",
    "dep-delta",
    "dep-epsilon",
    "dep-gamma",
];

fn git_cmd(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn setup_repo() -> tempfile::TempDir {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/plan-scope-workflow-devdeps");
    let repo = crate::saved_fixture::materialize_path(&source.join("fixture"));
    git_cmd(repo.path(), &["init", "-b", "main"]);
    git_cmd(
        repo.path(),
        &["config", "user.email", "test@example.invalid"],
    );
    git_cmd(repo.path(), &["config", "user.name", "Test"]);
    git_cmd(repo.path(), &["add", "."]);
    git_cmd(repo.path(), &["commit", "-m", "base"]);
    std::fs::copy(
        source.join("changes/package.json"),
        repo.path().join("package.json"),
    )
    .unwrap();
    git_cmd(repo.path(), &["add", "package.json"]);
    git_cmd(repo.path(), &["commit", "-m", "bump"]);
    repo
}

fn run_vitest_plan(root: &Path, extra: &[&str]) -> Value {
    let root_str = root.to_str().unwrap();
    let mut args = vec![
        "tests",
        "plan",
        "vitest",
        "--root",
        root_str,
        "--environment",
        "pullRequest",
        "--base",
        "HEAD~1",
        "--head",
        "HEAD",
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    let output = run(&args);
    assert!(
        output.status.success(),
        "command failed ({args:?}): {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn project_scoped_workflow_devdeps_warn_consistently_and_restore_with_ci_project() {
    let repo = setup_repo();

    let default_plan = run_vitest_plan(repo.path(), &[]);
    assert_eq!(default_plan["selected_tests"], serde_json::json!([]));
    assert_eq!(default_plan["fallback_triggered"], false);
    assert_eq!(default_plan["inventory"]["scope"], "projects");
    let warnings = default_plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), EXPECTED_DEPS.len(), "{default_plan:#}");
    for dep in EXPECTED_DEPS {
        assert!(
            warnings.iter().any(|warning| {
                warning["type"] == "package-dependency-untraceable"
                    && warning["file"] == "package.json"
                    && warning["message"]
                        .as_str()
                        .unwrap_or("")
                        .contains(&format!("`{dep}`"))
            }),
            "missing warning for {dep}: {default_plan:#}"
        );
    }

    let opted_in_plan = run_vitest_plan(repo.path(), &["--config", ".no-mistakes.with-ci-project.yml"]);
    assert_eq!(opted_in_plan["warnings"], serde_json::json!([]));
    assert_eq!(
        opted_in_plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["app/src/workflow.test.mts"],
        "{opted_in_plan:#}"
    );
}
