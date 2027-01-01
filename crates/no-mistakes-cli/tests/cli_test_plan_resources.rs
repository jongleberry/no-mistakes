use crate::gitignore_fixture;

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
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
        .args(["test", "plan", "--full-suite-threshold=off", "--root"])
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
                "message": "Dynamic filesystem resource path cannot be resolved statically; use a static path or configure `testPlan.vitest.fullSuiteTriggers`.",
                "file": "extractor-dynamic.ts",
                "line": 4,
            },
            {
                "type": "dynamic-resource-cwd",
                "message": "Dynamic filesystem resource cwd in `extractor-dynamic.ts` at line 6 cannot be resolved statically; use a literal cwd or configure `testPlan.vitest.fullSuiteTriggers`.",
                "file": "extractor-dynamic.ts",
                "line": 6,
            },
        ])
    );
}

fn unsupported_glob_plan(changed_file: &str) -> serde_json::Value {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/resource-unsupported-glob");
    let output = Command::new(bin())
        .args(["tests", "plan", "vitest", "--full-suite-threshold=off", "--root"])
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
            "message": format!("Filesystem glob pattern in `{file}` at line {line} cannot be parsed, so the files it reads are unknown; correct its brackets, braces and ranges, write a literal `[` as `[[]`, or configure `testPlan.vitest.fullSuiteTriggers`."),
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

fn run(root: &Path, args: &[&str]) -> Value {
    let output = Command::new(bin())
        .args(args)
        .arg("--root")
        .arg(root)
        .args(["--jobs", "1", "--json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn selected(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

fn body_resources() -> tempfile::TempDir {
    gitignore_fixture::materialize_saved("../test-plan/test-body-resources")
}

fn plan_change(root: &Path, framework: &str, changed: &str) -> Value {
    run(
        root,
        &["tests", "plan", "--full-suite-threshold=off", framework, "--changed-file", changed],
    )
}

#[test]
fn data_file_read_in_a_test_body_selects_every_reader() {
    let fixture = body_resources();
    let plan = plan_change(fixture.path(), "vitest", "data/shared.json");
    assert_eq!(
        selected(&plan),
        ["src/shared-body.test.ts", "src/shared-module.test.ts"],
        "{plan:#}"
    );
    assert_eq!(plan["warnings"], json!([]));
    assert_eq!(
        plan["selected_tests"][0]["reasons"][0]["via_details"][0]["call_sites"],
        json!([{ "call_kind": "read-file-sync", "line": 5 }])
    );

    let plan = plan_change(fixture.path(), "playwright", "data/shared.json");
    assert_eq!(selected(&plan), ["e2e/order.spec.ts"], "{plan:#}");

    let plan = plan_change(fixture.path(), "vitest", "data/server.json");
    assert_eq!(selected(&plan), ["src/server.test.ts"], "{plan:#}");
}

#[test]
fn every_module_level_callback_form_links_the_files_it_reads() {
    let fixture = body_resources();
    let report = run(
        fixture.path(),
        &[
            "dependencies",
            "src/forms.test.ts",
            "--relationship",
            "resource",
        ],
    );
    let files: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "data/array-argument.json",
            "data/arrow.json",
            "data/async.json",
            "data/conditional-argument.json",
            "data/describe.json",
            "data/directory/order.json",
            "data/early-return.json",
            "data/function.json",
            "data/globbed/order.json",
            "data/hook.json",
            "data/local-helper.json",
            "data/nested.json",
            "data/object-loader.json",
            "data/options.json",
            "data/reference.json",
            "data/url.json",
            "data/wrapped.json",
        ]
    );
}

/// The analyzer does not resolve what these forms run, and a guess would link
/// functions that nothing calls.
#[test]
fn reads_in_unresolved_forms_stay_reported_as_unaccounted() {
    let fixture = body_resources();
    for changed in [
        "data/class-instance.json",
        "data/named-function.json",
        "data/object-argument.json",
    ] {
        let plan = plan_change(fixture.path(), "vitest", changed);
        assert_eq!(selected(&plan), [""; 0], "{plan:#}");
        assert_eq!(plan["unaccounted_changed_files"], json!([changed]));
    }
}

/// `expect(x).toBe(y)` and `response.status(200).json(body)` are calls on an
/// unknown value, and they must not make every read in the file count.
#[test]
fn uncalled_reads_stay_unlinked_beside_a_callback_with_an_unresolved_call() {
    let fixture = body_resources();
    let readers = |file: &str| {
        let report = run(
            fixture.path(),
            &["dependents", file, "--relationship", "resource"],
        );
        report["files"].clone()
    };
    assert_eq!(readers("data/uncalled.json"), json!([]));
    assert_eq!(readers("data/route.json")[0]["path"], "src/api.ts");
    let plan = plan_change(fixture.path(), "vitest", "src/uncalled.test.ts");
    assert_eq!(plan["warnings"], json!([]));
    let plan = plan_change(fixture.path(), "vitest", "data/uncalled.json");
    assert_eq!(selected(&plan), [""; 0], "{plan:#}");
    assert_eq!(
        plan["unaccounted_changed_files"],
        json!(["data/uncalled.json"])
    );
}

#[test]
fn a_read_behind_an_unresolved_call_in_a_test_body_is_reported_as_unaccounted() {
    let fixture = body_resources();
    let plan = plan_change(fixture.path(), "vitest", "data/unknown-call.json");
    assert_eq!(selected(&plan), [""; 0], "{plan:#}");
    assert_eq!(
        plan["unaccounted_changed_files"],
        json!(["data/unknown-call.json"])
    );
}

#[test]
fn dynamic_reads_in_a_selected_test_body_are_reported() {
    let fixture = body_resources();
    let plan = plan_change(fixture.path(), "vitest", "src/dynamic.test.ts");
    let warnings: Vec<_> = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| (warning["type"].as_str().unwrap(), warning["line"].as_u64()))
        .collect();
    assert_eq!(
        warnings,
        [
            ("dynamic-resource-path", Some(6)),
            ("dynamic-resource-path", Some(10)),
        ]
    );
    let output = Command::new(bin())
        .args(["impacted-checks", "src/dynamic.test.ts", "--format", "md", "--root"])
        .arg(fixture.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap();
    for line in [6, 10] {
        let expected = format!("warning: src/dynamic.test.ts:{line}: Dynamic filesystem resource path cannot be resolved statically; use a static path or configure `testPlan.vitest.fullSuiteTriggers`.");
        assert_eq!(text.lines().filter(|row| *row == expected).count(), 1, "{text}");
    }
    let plan = plan_change(fixture.path(), "vitest", "src/shared-body.test.ts");
    assert_eq!(plan["warnings"], json!([]));
}

/// A read in a test body is a use of the catalog that key analysis cannot
/// trace, so every test that uses the catalog runs. The twin catalog is read by
/// no body and is still narrowed to the tests of the changed key.
#[test]
fn a_catalog_read_in_a_test_body_is_not_narrowed_by_key() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/json-asset-body-reads");
    let plan_diff = |name: &str| {
        let diff = fixture.path().join(name);
        let diff = diff.to_str().unwrap();
        run(fixture.path(), &["tests", "plan", "vitest", "--full-suite-threshold=off", "--diff", diff])
    };

    let read = plan_diff("edit-read.diff");
    assert_eq!(
        selected(&read),
        [
            "src/entries.test.ts",
            "src/read-forest.test.ts",
            "src/read-harbor.test.ts",
        ],
        "{read:#}"
    );
    assert_eq!(
        read["warnings"],
        json!([{
            "type": "json-asset-key-fallback",
            "message": "Using whole-file test selection for labels/read.json: \
                        untraceable catalog access in src/entries.test.ts.",
            "file": "labels/read.json",
        }])
    );

    let unread = plan_diff("edit-unread.diff");
    assert_eq!(selected(&unread), ["src/unread-harbor.test.ts"], "{unread:#}");
    assert_eq!(unread["warnings"], json!([]));
}

/// An unread page can link to any changed file, so the tests behind it run. The
/// changed file stays unaccounted for, which keeps the configured fallback.
#[test]
fn a_page_with_unknown_links_selects_the_tests_that_read_it() {
    let fixture = gitignore_fixture::materialize_saved(
        "../../test-cases/codebase-analysis/markdown-unread/fixture",
    );
    let run = |args: &[&str]| run(fixture.path(), args);
    let warnings = json!([{
        "type": "unreadable-markdown",
        "message": "cannot read this Markdown page, so its links are missing: \
                    it starts as UTF-16 but is not valid UTF-16. \
                    The tests that depend on the page are selected.",
        "file": "docs/broken.md",
    }]);
    for args in [
        &["tests", "plan", "vitest", "--full-suite-threshold=off", "--changed-file", "docs/setup.md"][..],
        &["tests", "plan", "--full-suite-threshold=off", "--changed-file", "docs/setup.md"],
        &["tests", "impact", "docs/setup.md"],
    ] {
        let plan = run(args);
        assert_eq!(
            selected(&plan),
            ["src/broken.test.ts", "src/guide.test.ts"],
            "{args:?}: {plan:#}"
        );
        assert_eq!(plan["warnings"], warnings, "{args:?}: {plan:#}");
        let reason = &plan["selected_tests"][0]["reasons"][0];
        assert_eq!(reason["changed_file"], "docs/broken.md", "{args:?}");
        assert_eq!(
            reason["path"],
            json!(["docs/broken.md", "src/broken.test.ts"]),
            "{args:?}"
        );
    }

    let other = run(&["tests", "plan", "vitest", "--full-suite-threshold=off", "--changed-file", "docs/index.md"]);
    assert_eq!(selected(&other), ["src/broken.test.ts"], "{other:#}");
    assert_eq!(
        other["unaccounted_changed_files"],
        json!(["docs/index.md"]),
        "{other:#}"
    );
}

#[test]
fn cargo_plans_and_explanations_reach_a_test_through_an_unread_page() {
    let fixture = gitignore_fixture::materialize_saved(
        "../../test-cases/codebase-analysis/markdown-unread/cargo-fixture",
    );
    let plan = plan_change(fixture.path(), "cargo", "docs/setup.md");
    assert_eq!(selected(&plan), ["tests/page.rs"], "{plan:#}");
    assert_eq!(plan["warnings"][0]["type"], "unreadable-markdown");

    let output = Command::new(bin())
        .args(["tests", "why", "tests/page.rs", "--framework", "cargo"])
        .args(["--changed", "docs/setup.md", "--format", "json", "--root"])
        .arg(fixture.path())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let why: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(why["docs/broken.md"][0]["node"], "docs/broken.md", "{why:#}");
    assert_eq!(why["docs/broken.md"][1]["node"], "tests/page.rs", "{why:#}");
}

/// Paths and commands have no `warnings` field, so stderr says why more tests run.
#[test]
fn plain_output_names_the_gap_on_stderr() {
    let run = |fixture: &str, args: &str| {
        let fixture = gitignore_fixture::materialize_saved(fixture);
        let output = Command::new(bin())
            .args(args.split(' '))
            .arg("--root")
            .arg(fixture.path())
            .output()
            .unwrap();
        (
            output.status.code(),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let page = "../../test-cases/codebase-analysis/markdown-unread/fixture";
    let warning = "warning: docs/broken.md: cannot read this Markdown page";
    for args in [
        "tests plan --full-suite-threshold=off vitest --changed-file docs/setup.md --format paths",
        "tests plan --full-suite-threshold=off vitest --changed-file docs/setup.md --format commands",
        "tests impact docs/setup.md --format paths",
        "impacted-checks docs/setup.md --format paths",
    ] {
        let (code, stdout, stderr) = run(page, args);
        assert_eq!(code, Some(0), "{args}: {stderr}");
        assert!(stderr.contains(warning), "{args}: {stderr}");
        assert!(stdout.contains("src/broken.test.ts"), "{args}: {stdout}");
    }

    // These plans have no run targets, so the format fails after the warning. For
    // docs/index.md, the test behind the page is the only selected one.
    for args in [
        "tests plan --full-suite-threshold=off --changed-file docs/index.md --format commands",
        "tests impact docs/index.md --format commands",
        "tests impact docs/setup.md --format commands",
    ] {
        let (code, stdout, stderr) = run(page, args);
        assert_eq!((code, stdout.as_str()), (Some(2), ""), "{args}: {stderr}");
        let (before, _) = stderr.split_once("framework execution targets").unwrap();
        assert!(before.contains(warning), "{args}: {stderr}");
    }

    let (code, stdout, stderr) = run(
        "../../fixtures/unreadable-launch-plan",
        "tests plan --full-suite-threshold=off --changed-file launched.mjs --format paths",
    );
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains("guessed for this test plan"), "{stderr}");
    assert!(stdout.contains("direct.test.ts"), "{stdout}");
}

#[path = "cli_test_plan_reader_arguments.rs"]
mod reader_arguments;
