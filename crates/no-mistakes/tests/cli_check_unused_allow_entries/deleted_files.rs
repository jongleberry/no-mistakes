use crate::check_json_snapshot::assert_saved_fixture;
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/deleted-exception-files/fixture")
}

/// Exceptions and committed baseline rows whose file was deleted.
#[test]
fn deleted_exception_files_check_json_snapshot() {
    let root = fixture();
    let cases: Vec<_> = [
        ".no-mistakes.yml",
        "ignore.yml",
        "project.yml",
        "source-project.yml",
        "unparsed.yml",
        "file-scope.yml",
        "brackets.yml",
    ]
    .into_iter()
    .map(|name| (name, root.clone(), root.join(name)))
    .collect();
    assert_saved_fixture("deleted_exception_files", &cases);
}

/// The baseline file and line of every row reported as stale.
fn stale_rows(root: &Path) -> Vec<(String, u64)> {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(root)
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let rules = report["rules"].as_array().unwrap().iter();
    rules
        .map(|item| {
            let file = item["file"].as_str().unwrap().to_owned();
            (file, item["line"].as_u64().unwrap())
        })
        .filter(|(file, _)| file.ends_with(".json"))
        .collect()
}

fn without(rows: &[(String, u64)], left_out: &[(&str, u64)]) -> Vec<(String, u64)> {
    let kept = rows
        .iter()
        .filter(|(file, line)| !left_out.contains(&(file.as_str(), *line)));
    kept.cloned().collect()
}

/// A sparse checkout leaves tracked files out of the work tree without deleting them.
#[test]
fn files_left_out_of_a_sparse_checkout_are_not_deleted() {
    let checkout = crate::git_tracked_rule::materialize_tracked(&fixture());
    let root = checkout.path();
    let complete = stale_rows(root);
    let unmatched = [("duplication.json", 5), ("duplication.json", 9)];
    let files = ["src/price.ts", "src/shipping-copy.ts"];
    for file in files {
        crate::git_tracked_rule::git(root, &["update-index", "--skip-worktree", file]);
        std::fs::remove_file(root.join(file)).unwrap();
    }
    // Whether two files still share a clone is unknown while one of them is left out.
    let sparse = stale_rows(root);
    assert_eq!(sparse, without(&complete, &unmatched));
    for file in files {
        crate::git_tracked_rule::git(root, &["update-index", "--force-remove", file]);
    }
    let deleted = stale_rows(root);
    let added: Vec<_> = deleted
        .iter()
        .filter(|row| !sparse.contains(row))
        .map(|(file, line)| (file.as_str(), *line))
        .collect();
    let expected = [
        ("complexity.json", 4),
        ("complexity.json", 10),
        ("crap.json", 4),
        ("duplication.json", 4),
        ("duplication.json", 5),
        ("duplication.json", 9),
    ];
    assert_eq!(added, expected);
}
