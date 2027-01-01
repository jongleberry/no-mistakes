use super::{git_commit_all, git_init, materialize_saved_fixture, materialize_saved_fixture_into};
use std::path::PathBuf;
use tempfile::TempDir;

/// A Git repository in which `src/staged.ts` and `src/unstaged.ts` are deleted
/// and `src/new.ts` is not tracked. See the README of the saved case.
pub fn materialize_missing_paths_fixture() -> TempDir {
    let case = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/missing-paths");
    let repository = materialize_saved_fixture(&case.join("fixture"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");
    super::git::run_git(root, &["rm", "-q", "src/staged.ts"]);
    std::fs::remove_file(root.join("src/unstaged.ts")).unwrap();
    materialize_saved_fixture_into(&case.join("untracked"), repository)
}

/// Keep the literal importer in the checkout in every state.
pub fn traversal_root_fixture(state: &str) -> TempDir {
    let case = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/missing-traversal-root");
    let repository = materialize_saved_fixture(&case);
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");
    match state {
        "present" => {}
        "deleted" => std::fs::remove_file(root.join("src/value.mjs")).unwrap(),
        "renamed" => super::git::run_git(root, &["mv", "src/value.mjs", "src/new.mjs"]),
        "sparse" => super::git::run_git(root, &["sparse-checkout", "set", "--cone", "test"]),
        _ => panic!("unknown fixture state {state}"),
    }
    assert!(root.join("test/use.mjs").exists());
    assert_eq!(root.join("src/value.mjs").exists(), state == "present");
    repository
}
