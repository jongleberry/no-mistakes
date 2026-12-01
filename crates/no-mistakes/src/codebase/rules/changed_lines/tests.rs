use super::{changed_lines_shared, ChangedLines};
use super::super::source_store_for_files;
use std::collections::BTreeMap;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use git2::{Repository, Signature};
use std::path::{Path, PathBuf};

fn changed_lines(
    root: &Path,
    base: &str,
    paths: &[PathBuf],
    label: &str,
) -> anyhow::Result<BTreeMap<String, ChangedLines>> {
    changed_lines_shared(&source_store_for_files(&[]), root, base, paths, label)
}

fn fixture_source(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture")
        .join(name)
}

#[test]
fn validates_repository_and_targets_before_reading_changed_lines() {
    let base = fixture_source("base");
    let fixture = materialize_saved_fixture(&base);
    let root = fixture.path();
    let paths = [root.join("src/main.ts")];
    let label = "coverage-patch";

    let error = changed_lines(root, "HEAD", &paths, label).err().unwrap();
    assert_eq!(
        error.to_string(),
        "open repository for coverage-patch diff scope"
    );

    git_init(root);
    git_commit_all(root, "base");
    assert!(changed_lines(root, "HEAD", &paths, label)
        .unwrap()
        .is_empty());

    let error = changed_lines(root, "HEAD", &[base.join("src/main.ts")], label)
        .err()
        .unwrap();
    assert_eq!(
        error.to_string(),
        "coverage-patch diff target is outside its root"
    );
}

#[test]
fn reports_unavailable_head_and_merge_base() {
    let fixture = materialize_saved_fixture(&fixture_source("base"));
    let root = fixture.path();
    let paths = [root.join("src/main.ts")];
    let label = "coverage-patch";
    let bare = Repository::init_bare(root).unwrap();
    assert_eq!(
        changed_lines(root, "HEAD", &paths, label)
            .err()
            .unwrap()
            .to_string(),
        "coverage-patch diff scope requires a Git worktree"
    );
    drop(bare);

    let fixture = materialize_saved_fixture(&fixture_source("base"));
    let root = fixture.path();
    let paths = [root.join("src/main.ts")];
    git_init(root);
    git_commit_all(root, "base");
    let git = Repository::open(root).unwrap();
    let tree = git.head().unwrap().peel_to_tree().unwrap();
    let author = Signature::now("Fixture", "fixture@example.invalid").unwrap();
    git.commit(
        Some("refs/heads/unrelated"),
        &author,
        &author,
        "unrelated",
        &tree,
        &[],
    )
    .unwrap();
    let error = changed_lines(root, "unrelated", &paths, label)
        .err()
        .unwrap();
    assert_eq!(
        error.downcast_ref::<git2::Error>().unwrap().code(),
        git2::ErrorCode::NotFound
    );

    git.set_head("refs/heads/unborn").unwrap();
    let error = changed_lines(root, "main", &paths, label).err().unwrap();
    assert_eq!(
        error.downcast_ref::<git2::Error>().unwrap().code(),
        git2::ErrorCode::UnbornBranch
    );
}

#[test]
fn counts_only_new_lines_after_a_rename_into_scope() {
    let fixture = materialize_saved_fixture(&fixture_source("rename-base"));
    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");
    let moved = root.join("moved.ts");
    std::fs::rename(root.join("original.ts"), &moved).unwrap();
    let paths = [moved.clone()];

    assert!(changed_lines(root, "HEAD", &paths, "coverage-patch")
        .unwrap()
        .is_empty());

    let patch = fixture_source("rename-patch");
    std::fs::copy(patch.join("moved.ts"), &moved).unwrap();
    std::fs::copy(
        fixture_source("patch").join("src/no-report.ts"),
        root.join("unselected.ts"),
    )
    .unwrap();
    let changed = changed_lines(root, "HEAD", &paths, "coverage-patch").unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(
        changed["moved.ts"]
            .added
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [5]
    );
}
