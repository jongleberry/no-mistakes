use super::{bin, copy_dir_all, fixture_dir, git_commit_all, setup_git_repo};
use serde_json::{json, Value};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

fn report(root: &Path, args: &[&str], change: &[&str]) -> Value {
    let output = Command::new(bin())
        .current_dir(root)
        .args(args)
        .args(change)
        .args(["--root", ".", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn linked_target_selects_only_in_root_importers() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    let fixture = fixture_dir("linked-target");
    copy_dir_all(&fixture.join("initial"), &root);
    std::fs::copy(fixture.join("external.ts"), dir.path().join("external.ts")).unwrap();
    for (target, name) in [
        ("src/price.ts", "file.ts"),
        ("file.ts", "chain.ts"),
        ("src", "folder"),
        ("../external.ts", "external.ts"),
        ("loop.ts", "loop.ts"),
    ] {
        symlink(target, root.join(name)).unwrap();
    }
    setup_git_repo(&root);
    std::fs::copy(fixture.join("after.ts"), root.join("src/price.ts")).unwrap();
    git_commit_all(&root, "edit the shared target");

    for (change, input) in [
        (["--changed-file", "src/price.ts"], "src/price.ts"),
        (["--base", "HEAD~1"], "src/price.ts"),
        (["--changed-file", "chain.ts"], "chain.ts"),
    ] {
        let plan = report(&root, &["tests", "plan", "vitest"], &change);
        assert_eq!(plan["changed_files"], json!([input]));
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(
            selected,
            ["chain.test.ts", "file.test.ts", "folder.test.ts"],
            "{plan}"
        );
        assert!(plan.get("unaccounted_changed_files").is_none(), "{plan}");
        let impact = report(&root, &["impacted-checks"], &change);
        assert_eq!(impact["changed_files"], json!([input]));
        assert_eq!(impact["fallback_triggered"], false, "{impact}");
        assert_eq!(impact["checks"][0]["files"], json!(selected), "{impact}");
    }
    let generic = report(
        &root,
        &["impacted-checks", "--generic-only"],
        &["--changed-file", "file.ts"],
    );
    assert_eq!(generic["changed_files"], json!(["file.ts"]));
    let reverse = report(&root, &["dependents"], &["src/price.ts"]);
    assert_eq!(reverse["files"], json!([]));
    let forward = report(&root, &["dependencies"], &["file.test.ts"]);
    let files = forward["files"].as_array().unwrap();
    assert!(
        files.iter().any(|file| file["path"] == "file.ts"),
        "{forward}"
    );
    assert!(
        files.iter().all(|file| file["path"] != "src/price.ts"),
        "{forward}"
    );
}

#[test]
fn linked_regression_manual_deletion_with_one_alias() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fixture = fixture_dir("linked-target");
    copy_dir_all(&fixture.join("initial"), root);
    std::fs::copy(
        fixture.join("removed.test.ts"),
        root.join("removed.test.ts"),
    )
    .unwrap();
    symlink("src/price.ts", root.join("file.ts")).unwrap();
    let removed = root.join("src/removed.ts");
    std::fs::copy(root.join("src/price.ts"), &removed).unwrap();
    setup_git_repo(root);
    std::fs::remove_file(removed).unwrap();
    let plan = report(
        root,
        &["tests", "plan", "vitest"],
        &[
            "--changed-file",
            "src/removed.ts",
            "--changed-file",
            "src/price.ts",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "file.test.ts",
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][1]["test_file"], "removed.test.ts",
        "{plan}"
    );
}

#[test]
fn linked_regression_file_inside_linked_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fixture = fixture_dir("linked-target");
    copy_dir_all(&fixture.join("initial"), root);
    std::fs::copy(fixture.join("mixed.test.ts"), root.join("mixed.test.ts")).unwrap();
    symlink("../unrelated.ts", root.join("src/alias.ts")).unwrap();
    symlink("src", root.join("folder")).unwrap();
    symlink("..", root.join("src/back")).unwrap();
    let plan = report(
        root,
        &["tests", "plan", "vitest"],
        &["--changed-file", "unrelated.ts"],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "mixed.test.ts",
        "{plan}"
    );
    assert_eq!(plan["changed_files"], json!(["unrelated.ts"]));
}

fn parent_link_plan(count: usize, nested: bool) -> Value {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let fixture = fixture_dir("linked-target");
    copy_dir_all(&fixture.join("parents"), root);
    if nested {
        std::fs::copy(fixture.join("nested.test.ts"), root.join("nested.test.ts")).unwrap();
    }
    for index in 0..count {
        symlink(".", root.join(format!("link{index}"))).unwrap();
    }
    report(
        root,
        &["tests", "plan", "vitest"],
        &["--changed-file", "src/price.ts"],
    )
}

#[test]
fn parent_links_do_not_expand_unimported_paths() {
    let plan = parent_link_plan(3, false);
    assert_eq!(plan["selected_tests"], json!([]), "{plan}");
    assert_eq!(plan["inventory"]["sources"]["explicit_inputs"], 0, "{plan}");
    assert_eq!(plan["unaccounted_changed_files"], json!(["src/price.ts"]));
}

#[test]
fn parent_links_select_import_through_two_links() {
    let plan = parent_link_plan(2, true);
    assert_eq!(plan["changed_files"], json!(["src/price.ts"]));
    let tests = plan["selected_tests"].as_array().unwrap();
    assert_eq!(tests.len(), 1, "{plan}");
    assert_eq!(tests[0]["test_file"], "nested.test.ts");
    assert_eq!(tests[0]["reasons"][0]["changed_file"], "src/price.ts");
    assert_eq!(plan["fallback_triggered"], false);
}
