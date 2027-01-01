use super::{bin, copy_dir_all, fixture_dir};
use serde_json::{json, Value};
use std::os::unix::fs::symlink;
use std::path::Path;
use std::process::Command;

fn query(root: &Path, args: &[&str]) -> Value {
    let output = Command::new(bin())
        .current_dir(root)
        .args(args)
        .args(["--root", ".", "--format", "json"])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report.get("error").is_none(), "{output:?}");
    report
}

#[test]
fn standalone_linked_imports_use_real_targets() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    copy_dir_all(&fixture_dir("linked-target/initial"), &root);
    symlink("src", root.join("folder")).unwrap();
    let resolve = query(&root, &["resolve-check", "folder.test.ts"]);
    assert_eq!(resolve["unresolved"], json!([]));
    let forward = query(&root, &["dependencies", "folder.test.ts"]);
    assert!(forward["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == "src/price.ts"));
    let reverse = query(&root, &["dependents", "src/price.ts"]);
    assert_eq!(reverse["files"][0]["path"], "folder.test.ts");
    let impact = query(
        &root,
        &[
            "symbols",
            "src/price.ts",
            "--mode",
            "signature-impact",
            "--symbol",
            "price",
        ],
    );
    assert_eq!(impact["testCallers"][0]["file"], "folder.test.ts");
    let dead = query(&root, &["dead-exports", "src/price.ts"]);
    assert_eq!(dead["results"][0]["importerCount"], 1);
}

#[test]
fn standalone_linked_imports_follow_helper_and_python_strings() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    copy_dir_all(&fixture_dir("linked-target/named"), root);
    symlink("src", root.join("alias")).unwrap();
    let reverse = query(root, &["dependents", "src/helper.ts"]);
    assert_eq!(reverse["files"][0]["path"], "helper.test.ts");
    for file in ["test_dynamic.py", "test_patch.py"] {
        let forward = query(root, &["dependencies", file]);
        assert_eq!(forward["files"][0]["path"], "src/price.py");
    }
    let reverse = query(root, &["dependents", "src/price.py"]);
    let paths: Vec<_> = reverse["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| &file["path"])
        .collect();
    assert_eq!(
        paths,
        ["test_direct.py", "test_dynamic.py", "test_patch.py"]
    );
}

#[test]
fn standalone_linked_imports_reject_cycles_and_external_directories() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    let fixture = fixture_dir("linked-target/named");
    copy_dir_all(&fixture, &root);
    copy_dir_all(&fixture.join("src"), &dir.path().join("outside"));
    copy_dir_all(&fixture.join("src"), &root.join("node_modules/pkg"));
    symlink("../src", root.join("node_modules/workspace")).unwrap();
    for target in [
        "alias",
        "../outside",
        "node_modules/pkg",
        "node_modules/workspace",
    ] {
        let link = root.join("alias");
        symlink(target, &link).unwrap();
        let resolve = query(&root, &["resolve-check", "helper.test.ts"]);
        assert_eq!(resolve["unresolved"], json!(["./alias/helper"]));
        let forward = query(&root, &["dependencies", "test_dynamic.py"]);
        assert_eq!(forward["files"], json!([]));
        std::fs::remove_file(link).unwrap();
    }
}

#[test]
fn linked_workspace_package_preserves_planner_selection() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    copy_dir_all(&fixture_dir("linked-target/pnpm"), &root);
    copy_dir_all(
        &fixture_dir("linked-target/initial/src"),
        &root.join("node_modules/@scope"),
    );
    symlink("../../packages/pkg", root.join("node_modules/@scope/pkg")).unwrap();
    symlink("node_modules/@scope/pkg", root.join("folder")).unwrap();

    for manual in [false, true] {
        let mut args = vec![
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold",
            "off",
            "--changed-file",
            "packages/pkg/price.ts",
        ];
        if manual {
            args.extend(["--changed-file", "folder"]);
        }
        let plan = query(&root, &args);
        assert_eq!(plan["fallback_triggered"], false);
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "folder.test.ts",
            "{plan}"
        );
        assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    }
    assert_eq!(
        query(&root, &["resolve-check", "folder.test.ts"])["unresolved"],
        json!(["./folder/price"])
    );
}

#[test]
fn linked_workspace_root_preserves_relative_paths() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    copy_dir_all(&fixture_dir("linked-target/initial"), &root);
    symlink("src", root.join("folder")).unwrap();
    symlink("repo", dir.path().join("alias")).unwrap();
    let output = Command::new(bin())
        .current_dir(dir.path())
        .args([
            "dependencies",
            "folder.test.ts",
            "--root",
            "alias",
            "--format",
            "json",
        ])
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["files"][0]["path"], "src/price.ts", "{report}");
}

#[test]
fn linked_workspace_skips_configured_directory() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    copy_dir_all(&fixture_dir("linked-target/initial"), &root);
    copy_dir_all(&fixture_dir("linked-target/skipped"), &root);
    symlink("src", root.join("folder")).unwrap();
    assert_eq!(
        query(&root, &["resolve-check", "folder.test.ts"])["unresolved"],
        json!(["./folder/price"])
    );
    assert_eq!(
        query(&root, &["dead-exports", "src/price.ts"])["results"][0]["referenced"],
        false
    );
}

#[test]
fn linked_import_target_roles() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    copy_dir_all(&fixture_dir("linked-target/roles"), root);
    symlink("src", root.join("folder")).unwrap();

    for importer in ["value.ts", "types.ts"] {
        let report = query(root, &["resolve-check", importer]);
        assert_eq!(report["allResolve"], true, "{report}");
        let row = &report["imports"][0];
        assert_eq!(row["resolved"], "folder/foo.js", "{report}");
        assert_eq!(row["compilerTarget"], "src/foo.d.ts", "{report}");
        if importer == "value.ts" {
            assert_eq!(row["runtimeTarget"], "src/foo.js", "{report}");
        } else {
            assert!(row.get("runtimeTarget").is_none(), "{report}");
        }
    }

    for target in ["src/foo.d.ts", "src/foo.js"] {
        let report = query(root, &["dependents", target]);
        let files = report["files"].as_array().unwrap();
        assert_eq!(files.len(), 2, "{report}");
        assert_eq!(files[0]["path"], "types.ts", "{report}");
        assert_eq!(files[1]["path"], "value.ts", "{report}");
        if target == "src/foo.js" {
            assert!(files[0].get("roles").is_none(), "{report}");
            assert_eq!(files[1]["roles"], json!(["runtime"]), "{report}");
        } else {
            for file in files {
                assert_eq!(file["roles"], json!(["compiler"]), "{report}");
            }
        }
    }
}
