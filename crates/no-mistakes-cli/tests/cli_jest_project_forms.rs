// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::PathBuf;
use std::process::Command;

fn run_plan(case: &str, config: Option<&str>, changed: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/jest-project-forms")
        .join(case);
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .args(["tests", "plan", "jest", "--full-suite-threshold=off", "--json", "--changed-file", changed])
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
    serde_json::from_slice(&output.stdout).unwrap()
}

/// What a plan says about each way of writing a `projects` entry.
fn plan(case: &str, config: Option<&str>, changed: &str) -> serde_json::Value {
    let plan = run_plan(case, config, changed);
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
        ("lone-own-folder", None, "src/login.js"),
        ("lone-own-folder-beside-default", None, "src/login.js"),
        ("lone-own-folder-subfolder", None, "src/login.js"),
        ("lone-dot", None, "src/login.js"),
        ("own-folder-and-packages", None, "src/login.js"),
        ("nested-projects-lost", None, "packages/a/lib/sum.js"),
        ("nested-projects-listed", None, "packages/a/lib/sum.js"),
        ("nested-projects-self", None, "packages/a/lib/sum.js"),
        ("lone-own-folder-in-package", None, "packages/a/src/login.js"),
        (
            "lone-own-folder-in-package-alone",
            None,
            "packages/a/src/login.js",
        ),
        (
            "lone-own-folder-in-package-default",
            None,
            "packages/a/src/login.js",
        ),
        ("nested-projects-under-root", None, "examples/a/sum.js"),
        ("nested-projects-under-root-setup", None, "setup.js"),
        ("missing-root-dir-token", None, "packages/a/sum.js"),
        ("root-dir-file", None, "packages/b/sum.js"),
        ("root-dir-folder", None, "packages/b/sum.js"),
    ]
    .map(|(case, config, changed)| plan(case, config, changed))
    .to_vec();
    insta::with_settings!({prepend_module_to_snapshot => false, omit_expression => true}, {
        insta::assert_snapshot!(
            "jest_project_forms",
            serde_json::to_string_pretty(&report).unwrap()
        );
    });
}

#[test]
fn ignored_projects_of_a_listed_config_are_named_in_the_warning() {
    let plan = run_plan("nested-projects-lost", None, "packages/a/lib/sum.js");
    assert_eq!(
        plan["warnings"],
        serde_json::json!([{
            "type": "test-config-fallback",
            "file": "packages/a/jest.config.js",
            "line": 1,
            "message": "Jest ignores the `projects` of this config because another config \
                        lists it as a project. Add it to `tests.jest.configs` to plan them.",
        }])
    );
    assert_eq!(
        plan["fallback_reason"],
        "Jest projects of a listed config are not planned"
    );
}

#[test]
fn a_missing_root_dir_and_an_unrunnable_config_have_their_own_warnings() {
    for (case, changed, message, reason) in [
        (
            "missing-root-dir",
            "packages/b/sum.js",
            "Jest project `rootDir` `packages/a` names no folder with a file in this plan, so \
             that project has no tests. Correct the path; write it as `<rootDir>/...` to read it \
             from this config's folder.",
            "A Jest project `rootDir` names no folder",
        ),
        (
            "missing-root-dir-token",
            "packages/a/sum.js",
            "Jest project `rootDir` `<rootDir>/pakages/b` names no folder with a file in this \
             plan, so that project has no tests. Correct the path.",
            "A Jest project `rootDir` names no folder",
        ),
        (
            "root-dir-file",
            "packages/a/sum.js",
            "Jest project `rootDir` `<rootDir>/packages/b/sum.js` names no folder with a file in \
             this plan, so that project has no tests. Correct the path.",
            "A Jest project `rootDir` names no folder",
        ),
        (
            "lone-own-folder-in-package-alone",
            "packages/a/src/login.js",
            "Jest uses `packages/a/jest.e2e.config.js` for its own `projects` list only when it \
             is started in that list's folder. Started at the plan root, it looks for the \
             folder's default config instead of this file, so the printed command does not run \
             this config's tests. Remove `projects` from it: a list that names only its own \
             folder adds nothing.",
            "A Jest config cannot be run from the plan root",
        ),
    ] {
        let plan = run_plan(case, None, changed);
        assert_eq!(plan["warnings"][0]["message"], message, "{case}");
        assert_eq!(plan["warnings"].as_array().unwrap().len(), 1, "{case}");
        assert_eq!(plan["fallback_reason"], reason, "{case}");
    }
}
