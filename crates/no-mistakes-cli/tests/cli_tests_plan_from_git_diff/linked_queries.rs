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
