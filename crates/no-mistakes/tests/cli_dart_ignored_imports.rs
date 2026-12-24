//! A Dart import of a file that is there and that Git ignores says so.
use super::check_json_snapshot::assert_saved_fixture;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[path = "../src/test_support/git.rs"]
mod git;
#[path = "common/gitignore_fixture.rs"]
mod gitignore_fixture;

const IGNORED: &str = "is there, but Git ignores it";

/// Git keeps a file that was added, also when it matches an ignore pattern.
fn repository() -> (tempfile::TempDir, PathBuf) {
    let copy = gitignore_fixture::materialize("dart-ignored-imports");
    git::git_init(copy.path());
    git::run_git(copy.path(), &["add", "-f", "app/lib/kept.dart"]);
    git::git_add_all(copy.path());
    let root = no_mistakes::codebase::ts_resolver::normalize_path(copy.path());
    (copy, root)
}

fn query(root: &Path, args: &[&str]) -> Value {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .args(["--format", "json", "--lock-timeout", "0", "--root"])
        .arg(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).expect("a JSON report")
}

#[test]
fn a_folder_of_ignored_files_is_one_finding_that_names_the_ways_out() {
    let (_copy, root) = repository();
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture("dart_ignored_imports", &[("report", root, config)]);
}

#[test]
fn the_graph_and_a_plan_say_that_git_ignores_the_file() {
    let (_copy, root) = repository();
    let found = query(
        &root,
        &["dependencies", "app/lib/main.dart", "--depth", "1"],
    );
    assert_eq!(found["files"].as_array().unwrap().len(), 1);
    assert_eq!(found["files"][0]["path"], "app/lib/kept.dart");
    let gaps = found["diagnostics"].as_array().unwrap();
    assert_eq!(gaps.len(), 1);
    let detail = format!("line 1: `firebase_options.dart` {IGNORED}");
    assert_eq!(gaps[0]["detail"], detail);

    let plan = query(
        &root,
        &[
            "tests",
            "plan",
            "dart",
            "--changed-file",
            "app/lib/kept.dart",
        ],
    );
    let selected = plan["selected_tests"].as_array().unwrap().iter();
    let mut selected: Vec<_> = selected
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    selected.sort_unstable();
    let expected = ["app/test/kept_test.dart", "app/test/main_test.dart"];
    assert_eq!(selected, expected);
    let warning = plan["warnings"][0]["message"].as_str().unwrap();
    assert!(warning.contains(IGNORED), "{warning}");
}

#[test]
fn a_file_that_would_not_be_read_anyway_is_not_called_ignored() {
    let (_copy, root) = repository();
    let found = query(&root, &["dependencies", "app/lib/others.dart"]);
    let gaps = found["diagnostics"].as_array().unwrap();
    assert_eq!(gaps.len(), 3);
    for gap in gaps {
        let detail = gap["detail"].as_str().unwrap();
        assert!(
            detail.contains("names a file that was not read"),
            "{detail}"
        );
    }
}
