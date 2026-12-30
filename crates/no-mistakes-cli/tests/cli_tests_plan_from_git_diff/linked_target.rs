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
    // Directory descendants resolve to the real file. The two file links
    // remain distinct inventory nodes, so their importers stay off this list.
    assert_eq!(
        reverse["files"],
        json!([{
            "path": "folder.test.ts",
            "depth": 1,
            "via": ["import"],
            "roles": ["compiler", "runtime"]
        }])
    );
    for (importer, target) in [
        ("folder.test.ts", "src/price.ts"),
        ("file.test.ts", "file.ts"),
    ] {
        let resolved = report(&root, &["resolve-check"], &[importer]);
        let row = &resolved["imports"][0];
        assert_eq!(row["compilerTarget"], target, "{resolved}");
        assert_eq!(row["runtimeTarget"], target, "{resolved}");
    }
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
    let inner = report(
        root,
        &["tests", "plan", "vitest"],
        &["--changed-file", "src/alias.ts"],
    );
    assert_eq!(
        inner["selected_tests"][0]["test_file"], "mixed.test.ts",
        "{inner}"
    );
    assert_eq!(inner["changed_files"], json!(["src/alias.ts"]));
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

fn linked_directory(framework: &str, changed: &str, tests: &[&str], via: &[&str]) {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/native"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    symlink(".", dir.path().join("back")).unwrap();
    symlink(".", dir.path().join("lib")).unwrap();
    assert_linked_plan(dir.path(), framework, changed, tests, via);
}

fn assert_linked_plan(root: &Path, framework: &str, changed: &str, tests: &[&str], via: &[&str]) {
    let plan = report(
        root,
        &["tests", "plan", framework, "--full-suite-threshold", "off"],
        &["--changed-file", changed],
    );
    assert_eq!(plan["changed_files"], json!([changed]));
    // A package fallback can also select the test. Require the import itself.
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let selected = plan["selected_tests"].as_array().unwrap();
    for test in tests {
        assert!(
            selected.iter().any(|item| {
                item["test_file"] == *test
                    && item["reasons"].as_array().unwrap().iter().any(|reason| {
                        reason["changed_file"] == changed && reason["via"] == json!(via)
                    })
            }),
            "{test}: {plan}"
        );
    }
}

#[test]
fn linked_directory_python() {
    linked_directory(
        "python",
        "src/price.py",
        &["test_total.py", "test_nested.py"],
        &["python"],
    );
}

#[test]
fn linked_directory_go() {
    linked_directory("go", "src/price.go", &["total_test.go"], &["go"]);
}

#[test]
fn linked_directory_rails() {
    linked_directory("rails", "src/price.rb", &["test/total_test.rb"], &["ruby"]);
}

#[test]
fn linked_directory_elixir() {
    linked_directory(
        "elixir",
        "src/price.ex",
        &["test/total_test.exs"],
        &["elixir"],
    );
}

#[test]
fn linked_directory_dart() {
    linked_directory(
        "dart",
        "src/price.dart",
        &["test/total_test.dart", "test/package_test.dart"],
        &["dart"],
    );
}

#[test]
fn linked_directory_cargo() {
    linked_directory("cargo", "src/price.rs", &["tests/cart.rs"], &["rust"]);
}

#[test]
fn linked_directory_vitest() {
    linked_directory(
        "vitest",
        "src/price.txt",
        &["read.test.ts", "dir.test.ts", "glob.test.ts", "url.test.ts"],
        &["resource"],
    );
}

#[test]
fn linked_directory_terraform() {
    linked_directory(
        "vitest",
        "src/cost.tf",
        &["check.test.ts"],
        &["terraform-module", "resource"],
    );
}

#[test]
fn linked_directory_go_without_manifest() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/native"), dir.path());
    std::fs::remove_file(dir.path().join("go.mod")).unwrap();
    symlink("src", dir.path().join("alias")).unwrap();
    assert_linked_plan(
        dir.path(),
        "go",
        "src/price.go",
        &["total_test.go"],
        &["go"],
    );
}

#[test]
fn linked_directory_named_python_modules() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/named"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    assert_linked_plan(
        dir.path(),
        "python",
        "src/price.py",
        &["test_direct.py", "test_dynamic.py", "test_patch.py"],
        &["python"],
    );
}

#[test]
fn linked_directory_named_intermediate() {
    let dir = tempfile::tempdir().unwrap();
    copy_dir_all(&fixture_dir("linked-target/named"), dir.path());
    symlink("src", dir.path().join("alias")).unwrap();
    assert_linked_plan(
        dir.path(),
        "vitest",
        "src/price.ts",
        &["helper.test.ts"],
        &["dependency", "dependency"],
    );
}

fn parity_project(linked: bool) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let fixture = fixture_dir("linked-target/parity");
    copy_dir_all(&fixture.join("common"), dir.path());
    copy_dir_all(
        &fixture.join(if linked { "linked" } else { "plain" }),
        dir.path(),
    );
    if linked {
        for (target, name) in [
            ("src", "alias"),
            ("sub", "src/inner"),
            ("loose.py", "file.py"),
            ("loose.js", "file.js"),
        ] {
            symlink(target, dir.path().join(name)).unwrap();
        }
    }
    dir
}

#[test]
fn linked_directory_import_parity() {
    let control_project = parity_project(false);
    let linked = parity_project(true);
    let mut differences = Vec::new();
    for (runner, change, count) in [
        ("python", "src/__init__.py", 20),
        ("python", "src/price.py", 6),
        ("python", "src/sub/price.py", 11),
        ("python", "loose.py", 4),
        ("vitest", "src/index.js", 1),
        ("vitest", "src/price.js", 5),
        ("vitest", "src/sub/price.js", 1),
        ("vitest", "loose.js", 1),
    ] {
        let selected = |root: &Path| {
            let plan = report(
                root,
                &["tests", "plan", runner, "--full-suite-threshold", "off"],
                &["--changed-file", change],
            );
            assert_eq!(plan["fallback_triggered"], false, "{plan}");
            if runner == "python" {
                assert_eq!(plan["warnings"], json!([]), "{plan}");
            }
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|test| test["test_file"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let expected = selected(control_project.path());
        assert_eq!(expected.len(), count, "{change}: {expected:?}");
        let actual = selected(linked.path());
        if actual != expected {
            differences.push((change, expected, actual));
        }
    }
    assert!(differences.is_empty(), "{differences:#?}");
}

#[test]
fn linked_directory_missing_patch_still_warns() {
    let linked = parity_project(true);
    std::fs::copy(
        fixture_dir("linked-target/parity/test_missing.py"),
        linked.path().join("test_missing.py"),
    )
    .unwrap();
    let plan = report(
        linked.path(),
        &["tests", "plan", "python"],
        &["--changed-file", "src/sub/price.py"],
    );
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0]["file"], "test_missing.py");
    assert!(warnings[0]["message"]
        .as_str()
        .unwrap()
        .contains("src.inner.missing"));
}

#[test]
fn linked_directory_path_parity() {
    let fixture = fixture_dir("linked-target/paths");
    let project = |name: &str| {
        let dir = tempfile::tempdir().unwrap();
        copy_dir_all(&fixture.join("common"), dir.path());
        copy_dir_all(&fixture.join(name), dir.path());
        dir
    };
    let direct = project("src");
    let linked = project("alias");
    symlink("src", linked.path().join("alias")).unwrap();

    for (file, count, edge) in [
        ("spawn.js", 1, "process"),
        ("exec.js", 1, "process"),
        ("fork.js", 1, "process"),
        ("server.js", 1, "process"),
        ("setup.js", 8, "vitest-setup"),
        ("workflow.js", 1, "workflow-run"),
        ("actions/local/action.yml", 1, "workflow-uses"),
        ("doc.txt", 1, "md"),
        ("app/admin/page.tsx", 1, "route"),
        ("route.js", 1, "dependency"),
        ("trigger.txt", 8, "dependency configuration"),
        ("price.txt", 1, "resource"),
        ("item/__init__.py", 3, "python"),
        ("item.py", 1, "resource"),
    ] {
        let runner = if file.ends_with(".py") {
            "python"
        } else {
            "vitest"
        };
        let changed = format!("src/{file}");
        let selection = |root: &Path| {
            let plan = report(
                root,
                &["tests", "plan", runner, "--full-suite-threshold", "off"],
                &["--changed-file", &changed],
            );
            assert_eq!(plan["changed_files"], json!([changed]), "{plan}");
            assert_eq!(plan["fallback_triggered"], file == "trigger.txt", "{plan}");
            let selected = plan["selected_tests"].as_array().unwrap();
            assert_eq!(selected.len(), count, "{plan}");
            for test in selected {
                let reason = &test["reasons"][0];
                assert_eq!(reason["path"][0], changed, "{plan}");
                assert_eq!(reason["via"][0], edge, "{plan}");
            }
            (plan["selected_tests"].clone(), plan["warnings"].clone())
        };
        assert_eq!(selection(direct.path()), selection(linked.path()), "{file}");
    }
}

#[path = "linked_chains.rs"]
mod linked_chains;
#[path = "linked_classifiers.rs"]
mod linked_classifiers;
#[path = "linked_nested_files.rs"]
mod linked_nested_files;
#[path = "linked_parity.rs"]
mod linked_parity;

#[path = "directory_audit.rs"]
mod directory_audit;

#[path = "linked_readers.rs"]
mod linked_readers;

#[path = "linked_js.rs"]
mod linked_js;
