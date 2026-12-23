// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::PathBuf;
use std::process::Command;

/// What a plan says about each way of writing a `projects` entry.
fn plan(case: &str, config: Option<&str>, changed: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-project-forms")
        .join(case);
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .args(["tests", "plan", "jest", "--json", "--changed-file", changed])
        .arg("--root")
        .arg(&root);
    if let Some(config) = config {
        command.args(["--config", config]);
    }
    let output = command.output().expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let selected = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| {
            let runs = test["targets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|target| {
                    target["runner_args"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|arg| arg.as_str().unwrap())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect::<Vec<_>>();
            serde_json::json!({ "test_file": test["test_file"], "runs": runs })
        })
        .collect::<Vec<_>>();
    let warnings = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| serde_json::json!([warning["type"], warning["file"]]))
        .collect::<Vec<_>>();
    serde_json::json!({
        "case": format!("{case} {} {changed}", config.unwrap_or(".no-mistakes.yml")),
        "selected": selected,
        "warnings": warnings,
        "unaccounted_changed_files": plan["unaccounted_changed_files"],
        "fallback_triggered": plan["fallback_triggered"],
    })
}

#[test]
fn jest_project_entries_select_the_tests_jest_would_run() {
    let report = [
        ("inline-root-dir", None, "packages/a/sum.js"),
        ("inline-root-dir", Some("outside.yml"), "packages/a/sum.js"),
        ("root-project", None, "src/sum.js"),
        ("root-project", None, "examples/a/sum.js"),
        ("package-folders", None, "packages/a/sum.js"),
        (
            "package-folders",
            Some("glob-files.yml"),
            "packages/a/sum.js",
        ),
        ("dot", None, "src/sum.js"),
        ("both", None, "src/sum.js"),
        ("both", None, "setup.js"),
        ("nested-self", None, "packages/a/sum.js"),
        ("nested-self", None, "setup.js"),
        ("package-folders", None, "packages/b/sum.js"),
        ("cycle", None, "two/sum.js"),
        ("own-projects", None, "packages/a/sum.js"),
        ("parent-root-dir", None, "packages/a/sum.js"),
        ("parent-root-dir", None, "src/setup.js"),
        ("parent-root-dir", Some("roots.yml"), "packages/a/sum.js"),
        ("relative-root-dir", None, "packages/a/sum.js"),
        ("parent-base-root-dir", None, "packages/x/sub/a/sum.js"),
        ("missing-root-dir", None, "packages/b/sum.js"),
        ("dot-root-dir", None, "packages/a/sum.js"),
        ("mixed", None, "src/sum.js"),
        ("malformed", None, "packages/ok/sum.js"),
    ]
    .map(|(case, config, changed)| plan(case, config, changed));
    insta::with_settings!({prepend_module_to_snapshot => false, omit_expression => true}, {
        insta::assert_snapshot!(
            "jest_project_forms",
            serde_json::to_string_pretty(&report).unwrap()
        );
    });
}
