use super::changed_lines;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use git2::{Repository, Signature};
use std::path::{Path, PathBuf};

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

#[test]
fn narrows_diff_paths_to_changed_files_and_reuses_session_cache() {
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::diagnostics::{InvocationGuard, InvocationObserver};
    use std::sync::Arc;

    let base = fixture_source("unchanged-scope/base");
    let patch = fixture_source("unchanged-scope/patch");
    let fixture = materialize_saved_fixture(&base);
    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");

    let mut paths: Vec<PathBuf> = (1..=20)
        .map(|i| root.join(format!("src/unchanged-{i:02}.ts")))
        .collect();
    paths.push(root.join("src/unchanged-directive.ts"));
    paths.push(root.join("src/changed.ts"));

    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(Arc::clone(&observer)));
    {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        let first =
            super::changed_lines_cached(Some(&session), root, "HEAD", &paths, "coverage-patch")
                .unwrap();
        let second =
            super::changed_lines_cached(Some(&session), root, "HEAD", &paths, "coverage-patch")
                .unwrap();
        assert!(first.is_empty());
        assert!(Arc::ptr_eq(&first, &second));
    }
    let work = observer.snapshot().work;
    assert_eq!(work.get("changed_lines.computations").copied(), Some(1));
    assert_eq!(work.get("changed_lines.cache_hits").copied(), Some(1));
    assert_eq!(work.get("changed_lines.diff_paths").copied(), None);

    std::fs::copy(patch.join("src/changed.ts"), root.join("src/changed.ts")).unwrap();
    let observer = InvocationObserver::new(true);
    let changed = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        changed_lines(root, "HEAD", &paths, "coverage-patch").unwrap()
    };
    assert_eq!(changed.keys().collect::<Vec<_>>(), vec!["src/changed.ts"]);
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("changed_lines.diff_paths")
            .copied(),
        Some(1)
    );

    // Added file without deletions only diffs the changed + added paths.
    let added = root.join("src/added.ts");
    std::fs::copy(patch.join("src/added.ts"), &added).unwrap();
    paths.push(added);
    let observer = InvocationObserver::new(true);
    let changed = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        changed_lines(root, "HEAD", &paths, "coverage-patch").unwrap()
    };
    assert!(changed.contains_key("src/added.ts"));
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("changed_lines.diff_paths")
            .copied(),
        Some(2)
    );
}
