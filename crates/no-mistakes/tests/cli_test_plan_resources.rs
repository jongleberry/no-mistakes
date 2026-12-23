use crate::gitignore_fixture;

use std::path::PathBuf;
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

#[test]
fn resource_change_plan_json_keeps_resource_call_site_provenance() {
    assert_resource_plan("resources/page.txt", 3);
}

#[test]
fn ecosystem_lockfile_changes_keep_resource_graph_impact() {
    assert_resource_plan("resources/go.mod", 4);
}

fn assert_resource_plan(changed_file: &str, line: usize) {
    // Use a copied fixture root: repository inventories intentionally omit the
    // worktree's untracked fixture additions while they are under development.
    let fixture = gitignore_fixture::materialize_saved("../test-plan/resource-impact");
    let root = fixture.path();
    let output = Command::new(bin())
        .args(["test", "plan", "--root"])
        .arg(root)
        .args(["--changed-file", changed_file, "--json"])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan:#?}");
    let selected = plan["selected_tests"]
        .as_array()
        .expect("plan JSON must include selected tests");
    assert_eq!(selected.len(), 1, "{plan:#?}");
    assert_eq!(selected[0]["test_file"], "impact-consumer.test.ts");

    let reason = &selected[0]["reasons"][0];
    assert_eq!(reason["via"], serde_json::json!(["resource", "dependency"]));
    assert_eq!(reason["via_details"][0]["type"], "resource");
    assert_eq!(
        reason["via_details"][0]["consumer_file"],
        "impact-consumer.ts"
    );
    assert_eq!(
        reason["via_details"][0]["call_sites"],
        serde_json::json!([{"call_kind": "read-file-sync", "line": line}])
    );
}

#[test]
fn direct_test_owner_plan_reports_changed_resource_diagnostics() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/resource-impact");
    let root = fixture.path();
    let output = Command::new(bin())
        .args(["tests", "plan", "vitest", "--root"])
        .arg(root)
        .args([
            "--changed-file",
            "extractor-dynamic.ts",
            "--direct-test-owner",
            "--json",
        ])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let plan: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(plan["groups"][0]["type"], "direct-test-owner");
    assert_eq!(
        plan["warnings"],
        serde_json::json!([
            {
                "type": "dynamic-resource-path",
                "message": "Dynamic filesystem resource path in `extractor-dynamic.ts` at line 4 cannot be resolved statically; use a literal path or configure a test target trigger.",
                "file": "extractor-dynamic.ts",
                "line": 4,
            },
            {
                "type": "dynamic-resource-cwd",
                "message": "Dynamic filesystem resource cwd in `extractor-dynamic.ts` at line 6 cannot be resolved statically; use a literal cwd or configure a test target trigger.",
                "file": "extractor-dynamic.ts",
                "line": 6,
            },
        ])
    );
}

fn unsupported_glob_plan(changed_file: &str) -> serde_json::Value {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/resource-unsupported-glob");
    let output = Command::new(bin())
        .args(["tests", "plan", "vitest", "--root"])
        .arg(fixture.path())
        .args(["--changed-file", changed_file, "--json"])
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn plan_warns_about_every_glob_that_the_parser_rejects() {
    let warning = |file: &str, line: u32| {
        serde_json::json!({
            "type": "unsupported-resource-pattern",
            "message": format!("Filesystem glob pattern in `{file}` at line {line} cannot be parsed, so the files it reads are unknown; correct its brackets, braces and ranges, write a literal `[` as `[[]`, or configure a test target trigger."),
            "file": file,
            "line": line,
        })
    };
    let plan = unsupported_glob_plan("rejected.ts");
    assert_eq!(
        plan["warnings"],
        serde_json::json!([4, 5, 6, 7, 8].map(|line| warning("rejected.ts", line)))
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], "rejected.test.ts");
    let plan = unsupported_glob_plan("nested.ts");
    assert_eq!(
        plan["warnings"],
        serde_json::json!([warning("nested.ts", 3)])
    );
}

#[test]
fn plan_does_not_warn_about_a_parsed_or_uncalled_glob() {
    for changed in ["accepted.ts", "uncalled.ts"] {
        let plan = unsupported_glob_plan(changed);
        assert_eq!(plan["warnings"], serde_json::json!([]), "{changed}");
    }
    for changed in [
        "templates/draft.txt",
        "templates/intro.txt",
        "templates/[draft]-note.txt",
    ] {
        let plan = unsupported_glob_plan(changed);
        assert_eq!(plan["warnings"], serde_json::json!([]), "{changed}");
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), 1, "{plan:#?}");
        assert_eq!(selected[0]["test_file"], "accepted.test.ts");
    }
}
