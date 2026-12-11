// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::gitignore_fixture;
use serde_json::{json, Value};
use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

const FIXTURE: &str = "../test-plan/json-asset-keys";

#[test]
fn json_asset_keys_select_only_affected_tests_in_each_runner() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    for (runner, expected) in [
        ("vitest", json!(["harbor.test.ts"])),
        ("playwright", json!(["harbor.spec.ts"])),
    ] {
        let plan = plan(fixture.path(), Some(runner), &["--diff", "edit.diff"]);
        assert_eq!(selected(&plan), expected, "{plan:#}");
        assert_eq!(plan["changed_files"], json!(["labels/en.json"]));
        assert_eq!(plan["warnings"], json!([]));
        let reason = &plan["selected_tests"][0]["reasons"][0];
        assert_eq!(reason["path"][0], "labels/en.json");
        assert_eq!(reason["path"][1], "src/harbor.ts");
        assert_eq!(
            reason["via_details"][0],
            json!({
                "type": "json-asset-key", "keys": ["harbor.title"]
            })
        );
    }
    let union = plan(fixture.path(), None, &["--diff", "edit.diff"]);
    assert_eq!(
        selected(&union),
        json!(["harbor.spec.ts", "harbor.test.ts"])
    );
}

#[test]
fn json_asset_keys_support_nested_objects_and_record_key_overrides() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let union = plan(fixture.path(), None, &["--diff", "record-key.diff"]);
    assert_eq!(selected(&union), json!(["owl.test.ts"]), "{union:#}");
    for (diff, test, key) in [
        ("nested.diff", "amber.test.ts", "colors.amber"),
        ("record-key.diff", "owl.test.ts", "owl"),
    ] {
        let plan = plan(fixture.path(), Some("vitest"), &["--diff", diff]);
        assert_eq!(selected(&plan), json!([test]), "{plan:#}");
        assert_eq!(plan["warnings"], json!([]));
        assert_eq!(
            plan["selected_tests"][0]["reasons"][0]["via_details"][0]["keys"],
            json!([key])
        );
    }
}

#[test]
fn json_asset_keys_ignore_unused_additions_and_formatting_edits() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    for diff in [
        "add-unused.diff",
        "format.diff",
        "add-zero-context.diff",
        "final-newline.diff",
    ] {
        let plan = plan(fixture.path(), Some("vitest"), &["--diff", diff]);
        assert_eq!(selected(&plan), json!([]), "{plan:#}");
        assert_eq!(plan["warnings"], json!([]));
    }
}

#[test]
fn json_asset_keys_fall_back_for_unknown_removed_keys_and_invalid_bases() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    for (diff, reason) in [
        (
            "remove-unused.diff",
            "no static use of changed key \"meadow.title\"",
        ),
        ("malformed.diff", "invalid JSON before the edit"),
        (
            "duplicate.diff",
            "multiple unified diff entries for the asset",
        ),
        (
            "added-asset.diff",
            "asset path was added, removed, renamed, or copied",
        ),
    ] {
        let plan = plan(fixture.path(), Some("vitest"), &["--diff", diff]);
        assert_eq!(
            selected(&plan),
            json!(["forest.test.ts", "harbor.test.ts"]),
            "{plan:#}"
        );
        assert_fallback(&plan, "labels/en.json", reason);
    }
}

#[test]
fn json_asset_keys_fall_back_for_dynamic_keys_and_unparseable_consumers() {
    for (source, target, reason) in [
        (
            "dynamic-fox.txt",
            "src/fox.ts",
            "dynamic key passed to \"describeAnimal\" in src/fox.ts",
        ),
        (
            "unparseable-fox.txt",
            "src/unparseable.ts",
            "cannot analyze key uses in src/unparseable.ts",
        ),
    ] {
        let fixture = gitignore_fixture::materialize_saved(FIXTURE);
        std::fs::copy(fixture.path().join(source), fixture.path().join(target)).unwrap();
        let plan = plan(
            fixture.path(),
            Some("vitest"),
            &["--diff", "record-key.diff"],
        );
        assert_eq!(
            selected(&plan),
            json!(["fox.test.ts", "owl.test.ts"]),
            "{plan:#}"
        );
        assert_fallback(&plan, "labels/computed.json", reason);
    }
}

#[test]
fn json_asset_keys_keep_direct_reads_when_a_stray_literal_matches() {
    for (source, consumer) in [
        ("computed-color.txt", "src/cyan.ts"),
        ("property-color.txt", "src/cyan.ts"),
        ("required-color.txt", "src/cyan.ts"),
        ("imported-color.txt", "src/cyan.ts"),
        ("reexported-color.txt", "src/details.ts"),
    ] {
        let fixture = gitignore_fixture::materialize_saved(FIXTURE);
        let root = fixture.path();
        std::fs::copy(root.join("stray-amber.txt"), root.join("src/amber.ts")).unwrap();
        std::fs::copy(root.join(source), root.join(consumer)).unwrap();

        let plan = plan(root, Some("vitest"), &["--diff", "nested.diff"]);
        assert_eq!(selected(&plan), json!(["amber.test.ts", "cyan.test.ts"]), "{plan:#}");
        assert_fallback(&plan, "labels/details.json", &format!("untraceable catalog access in {consumer}"));
    }
}

#[test]
fn json_asset_keys_keep_untraced_accessor_references() {
    for (source, barrel, untraced) in [
        ("callback-forest.txt", None, "src/forest.ts"),
        ("aliased-forest.txt", None, "src/forest.ts"),
        ("member-forest.txt", None, "src/forest.ts"),
        ("computed-member-forest.txt", None, "src/forest.ts"),
        ("translated-forest.txt", Some("renamed-label.txt"), "src/barrel.ts"),
        ("translated-forest.txt", Some("renamed-local-label.txt"), "src/barrel.ts"),
    ] {
        let fixture = gitignore_fixture::materialize_saved(FIXTURE);
        let root = fixture.path();
        // A computed catalog import gives the planner no asset edge to fall back on.
        std::fs::copy(root.join("computed-labels.txt"), root.join("src/labels.ts")).unwrap();
        std::fs::copy(root.join(source), root.join("src/forest.ts")).unwrap();
        if let Some(barrel) = barrel {
            std::fs::copy(root.join(barrel), root.join("src/barrel.ts")).unwrap();
        }
        let plan = plan(root, Some("vitest"), &["--diff", "edit.diff"]);
        assert_eq!(selected(&plan), json!(["forest.test.ts", "harbor.test.ts"]), "{plan:#}");
        assert_fallback(
            &plan,
            "labels/en.json",
            &format!("untraceable reference to accessor \"label\" in {untraced}"),
        );
    }
}

#[test]
fn json_asset_keys_require_an_opt_in_and_a_diff() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    let disabled = plan(
        root,
        Some("vitest"),
        &[
            "--config",
            "disabled.no-mistakes.yml",
            "--diff",
            "edit.diff",
        ],
    );
    assert_eq!(
        selected(&disabled),
        json!(["forest.test.ts", "harbor.test.ts"])
    );
    assert_eq!(disabled["warnings"], json!([]));
    let missing = plan(root, Some("vitest"), &["--changed-file", "labels/en.json"]);
    assert_eq!(selected(&missing), selected(&disabled));
    assert_fallback(&missing, "labels/en.json", "no unified diff for the asset");
}

#[test]
fn json_asset_keys_use_git_hunks_and_support_computed_catalog_imports() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    git(root, &["init", "-q"]);
    std::fs::copy(root.join("computed-labels.txt"), root.join("src/labels.ts")).unwrap();
    std::fs::copy(root.join("before-catalog.txt"), root.join("labels/en.json")).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "catalog before"]);
    git(root, &["apply", "edit.diff"]);
    git(root, &["add", "labels/en.json"]);
    git(root, &["commit", "-qm", "catalog after"]);
    for args in [["--from-git-diff", "HEAD~1...HEAD"], ["--base", "HEAD~1"]] {
        let plan = plan(root, Some("vitest"), &args);
        assert_eq!(selected(&plan), json!(["harbor.test.ts"]), "{plan:#}");
        assert_eq!(plan["warnings"], json!([]));
    }
    let same_checkout = plan(
        root,
        Some("vitest"),
        &["--base", "HEAD~1", "--changed-file", "labels/en.json"],
    );
    assert_eq!(
        selected(&same_checkout),
        json!(["harbor.test.ts"]),
        "{same_checkout:#}"
    );
    let overlapping = plan(
        root,
        Some("vitest"),
        &["--base", "HEAD~1", "--diff", "edit.diff"],
    );
    assert_fallback(
        &overlapping,
        "labels/en.json",
        "asset occurs in both Git and explicit diff inputs",
    );

    std::fs::copy(root.join("dirty-catalog.txt"), root.join("labels/en.json")).unwrap();
    let dirty = plan(
        root,
        Some("vitest"),
        &["--base", "HEAD~1", "--changed-file", "labels/en.json"],
    );
    assert_eq!(
        selected(&dirty),
        json!(["forest.test.ts", "harbor.test.ts"]),
        "{dirty:#}"
    );
    assert_fallback(
        &dirty,
        "labels/en.json",
        "manually listed asset differs from the Git diff endpoint",
    );
}

#[test]
fn json_asset_keys_keep_computed_catalog_callers_on_fallback() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    std::fs::copy(root.join("computed-labels.txt"), root.join("src/labels.ts")).unwrap();
    std::fs::copy(root.join("dynamic-forest.txt"), root.join("src/forest.ts")).unwrap();
    for (args, reason) in [
        (
            ["--diff", "edit.diff"],
            "dynamic key passed to \"label\" in src/forest.ts",
        ),
        (
            ["--changed-file", "labels/en.json"],
            "no unified diff for the asset",
        ),
    ] {
        let plan = plan(root, Some("vitest"), &args);
        assert_eq!(
            selected(&plan),
            json!(["forest.test.ts", "harbor.test.ts"]),
            "{plan:#}"
        );
        assert_fallback(&plan, "labels/en.json", reason);
    }
}

#[test]
fn json_asset_keys_handle_both_checkouts_of_a_zero_context_deletion() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    let plan_for_diff = || {
        plan(
            root,
            Some("vitest"),
            &["--diff", "delete-zero-context.diff"],
        )
    };
    let before = plan_for_diff();
    assert_eq!(
        selected(&before),
        json!(["amber.test.ts", "cyan.test.ts"]),
        "{before:#}"
    );
    assert_fallback(&before, "labels/details.json", "ambiguous changed keys");

    std::fs::copy(
        root.join("after-deletion.txt"),
        root.join("labels/details.json"),
    )
    .unwrap();
    let after = plan_for_diff();
    assert_eq!(selected(&after), json!(["amber.test.ts"]), "{after:#}");
    assert_eq!(after["warnings"], json!([]));
}

#[test]
fn json_asset_keys_match_diff_hunks_on_crlf_checkouts() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    let crlf = root.join("crlf-catalog.txt");
    assert!(std::fs::read(&crlf)
        .unwrap()
        .windows(2)
        .any(|pair| pair == b"\r\n"));
    std::fs::copy(crlf, root.join("labels/en.json")).unwrap();
    let plan = plan(root, Some("vitest"), &["--diff", "edit.diff"]);
    assert_eq!(selected(&plan), json!(["harbor.test.ts"]), "{plan:#}");
    assert_eq!(plan["warnings"], json!([]));
}

#[test]
fn json_asset_keys_fall_back_for_an_explicit_diff_that_cannot_bound_local_edits() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    let root = fixture.path();
    std::fs::copy(root.join("dirty-catalog.txt"), root.join("labels/en.json")).unwrap();
    let stale = plan(root, Some("vitest"), &["--diff", "edit.diff"]);
    assert_eq!(
        selected(&stale),
        json!(["forest.test.ts", "harbor.test.ts"]),
        "{stale:#}"
    );
    assert_fallback(
        &stale,
        "labels/en.json",
        "unified diff applies to neither checkout side",
    );
    let manual = plan(
        root,
        Some("vitest"),
        &[
            "--diff",
            "final-newline.diff",
            "--changed-file",
            "labels/en.json",
        ],
    );
    assert_eq!(
        selected(&manual),
        json!(["forest.test.ts", "harbor.test.ts"]),
        "{manual:#}"
    );
    assert_fallback(
        &manual,
        "labels/en.json",
        "manually listed asset may include edits outside the explicit diff",
    );
}

fn fixture_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    // Git hooks export repository overrides that otherwise point fixture
    // commands at the parent worktree even after changing directories.
    command
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env_remove("GIT_PREFIX")
        .env_remove("GIT_NAMESPACE");
    command
}

fn git(root: &Path, args: &[&str]) {
    let output = fixture_command("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn json_asset_keys_are_visible_in_plan_explanations() {
    let fixture = gitignore_fixture::materialize_saved(FIXTURE);
    for args in [
        &[
            "tests",
            "plan",
            "vitest",
            "--diff",
            "edit.diff",
            "--format",
            "explain",
        ][..],
        &[
            "tests",
            "why",
            "harbor.test.ts",
            "--plan",
            "reason-plan.json",
        ],
        &["tests", "graph", "reason-plan.json"],
    ] {
        let output = fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
            .current_dir(fixture.path())
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report = String::from_utf8(output.stdout).unwrap();
        assert!(
            report.contains("asset (harbor.title)"),
            "{args:?}: {report}"
        );
    }
}

fn assert_fallback(plan: &Value, file: &str, reason: &str) {
    let warning = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|warning| warning["type"] == "json-asset-key-fallback")
        .unwrap_or_else(|| panic!("{plan:#}"));
    assert_eq!(warning["file"], file);
    assert!(
        warning["message"].as_str().unwrap().contains(reason),
        "{plan:#}"
    );
    assert_eq!(plan["fallback_triggered"], false);
}

fn selected(plan: &Value) -> Value {
    Value::Array(
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].clone())
            .collect(),
    )
}

fn plan(root: &Path, runner: Option<&str>, options: &[&str]) -> Value {
    let output = fixture_command(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(root)
        .args(["tests", "plan"])
        .args(runner)
        .arg("--root")
        .arg(root)
        .args(["--format", "json"])
        .args(options)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
