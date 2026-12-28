use super::{changed_lines, ChangedLinesSpec};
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

    let error = changed_lines(root, ChangedLinesSpec::worktree("HEAD"), &paths, label)
        .err()
        .unwrap();
    assert_eq!(
        error.to_string(),
        "open repository for coverage-patch diff scope"
    );

    git_init(root);
    git_commit_all(root, "base");
    assert!(
        changed_lines(root, ChangedLinesSpec::worktree("HEAD"), &paths, label)
            .unwrap()
            .is_empty()
    );

    let error = changed_lines(
        root,
        ChangedLinesSpec::worktree("HEAD"),
        &[base.join("src/main.ts")],
        label,
    )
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
        changed_lines(root, ChangedLinesSpec::worktree("HEAD"), &paths, label)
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
    let error = changed_lines(
        root,
        ChangedLinesSpec::worktree("unrelated"),
        &paths,
        label,
    )
    .err()
    .unwrap();
    assert_eq!(
        error.downcast_ref::<git2::Error>().unwrap().code(),
        git2::ErrorCode::NotFound
    );

    git.set_head("refs/heads/unborn").unwrap();
    let error = changed_lines(root, ChangedLinesSpec::worktree("main"), &paths, label)
        .err()
        .unwrap();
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

    assert!(changed_lines(
        root,
        ChangedLinesSpec::worktree("HEAD"),
        &paths,
        "coverage-patch",
    )
    .unwrap()
    .is_empty());

    let patch = fixture_source("rename-patch");
    std::fs::copy(patch.join("moved.ts"), &moved).unwrap();
    std::fs::copy(
        fixture_source("patch").join("src/no-report.ts"),
        root.join("unselected.ts"),
    )
    .unwrap();
    let changed = changed_lines(
        root,
        ChangedLinesSpec::worktree("HEAD"),
        &paths,
        "coverage-patch",
    )
    .unwrap();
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
        let first = super::changed_lines_cached(
            Some(&session),
            root,
            ChangedLinesSpec::worktree("HEAD"),
            &paths,
            "coverage-patch",
        )
        .unwrap();
        let second = super::changed_lines_cached(
            Some(&session),
            root,
            ChangedLinesSpec::worktree("HEAD"),
            &paths,
            "coverage-patch",
        )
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
        changed_lines(
            root,
            ChangedLinesSpec::worktree("HEAD"),
            &paths,
            "coverage-patch",
        )
        .unwrap()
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
        changed_lines(
            root,
            ChangedLinesSpec::worktree("HEAD"),
            &paths,
            "coverage-patch",
        )
        .unwrap()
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

#[test]
fn supports_head_commit_range_eol_ignore_renames_and_cache_isolation() {
    use crate::codebase::analysis_session::AnalysisSession;
    use std::sync::Arc;

    let suite = fixture_source("range-and-eol");
    let repository = materialize_saved_fixture(&suite.join("base"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");

    std::fs::copy(
        suite.join("commit-1").join("src").join("feature.mts"),
        root.join("src").join("feature.mts"),
    )
    .unwrap();
    git_commit_all(root, "feature commit");

    std::fs::copy(
        suite.join("commit-2").join("src").join("ws.mts"),
        root.join("src").join("ws.mts"),
    )
    .unwrap();
    git_commit_all(root, "trailing space commit");

    std::fs::copy(
        suite.join("workdir").join("src").join("worktree.mts"),
        root.join("src").join("worktree.mts"),
    )
    .unwrap();

    let paths = [
        root.join("src").join("ws.mts"),
        root.join("src").join("feature.mts"),
        root.join("src").join("worktree.mts"),
    ];

    let range_spec = ChangedLinesSpec {
        base: "HEAD~2",
        head: Some("HEAD~1"),
        ignore_whitespace_eol: false,
    };
    let range_changed = changed_lines(root, range_spec, &paths, "coverage-patch").unwrap();
    assert_eq!(range_changed.keys().collect::<Vec<_>>(), ["src/feature.mts"]);
    assert_eq!(
        range_changed["src/feature.mts"]
            .added
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [2, 3]
    );

    let eol_strict = changed_lines(
        root,
        ChangedLinesSpec {
            base: "HEAD~1",
            head: Some("HEAD"),
            ignore_whitespace_eol: false,
        },
        &paths,
        "coverage-patch",
    )
    .unwrap();
    assert_eq!(eol_strict.keys().collect::<Vec<_>>(), ["src/ws.mts"]);

    let eol_ignored = changed_lines(
        root,
        ChangedLinesSpec {
            base: "HEAD~1",
            head: Some("HEAD"),
            ignore_whitespace_eol: true,
        },
        &paths,
        "coverage-patch",
    )
    .unwrap();
    assert!(eol_ignored.is_empty());

    let untouched_in_head_range = changed_lines(
        root,
        ChangedLinesSpec {
            base: "HEAD~1",
            head: Some("HEAD"),
            ignore_whitespace_eol: false,
        },
        &[root.join("src").join("feature.mts")],
        "coverage-patch",
    )
    .unwrap();
    assert!(untouched_in_head_range.is_empty());

    // Worktree mode with ignore_whitespace_eol skips trailing whitespace too, but detects leading indent edits.
    std::fs::copy(
        suite.join("commit-2").join("src").join("ws.mts"),
        root.join("src").join("ws.mts"),
    )
    .unwrap();
    let session = AnalysisSession::new(None);
    let head_eol = super::changed_lines_cached(
        Some(&session),
        root,
        ChangedLinesSpec {
            base: "HEAD~1",
            head: Some("HEAD"),
            ignore_whitespace_eol: true,
        },
        &paths,
        "coverage-patch",
    )
    .unwrap();
    let head_strict = super::changed_lines_cached(
        Some(&session),
        root,
        ChangedLinesSpec {
            base: "HEAD~1",
            head: Some("HEAD"),
            ignore_whitespace_eol: false,
        },
        &paths,
        "coverage-patch",
    )
    .unwrap();
    let worktree_range = super::changed_lines_cached(
        Some(&session),
        root,
        ChangedLinesSpec {
            base: "HEAD~2",
            head: None,
            ignore_whitespace_eol: false,
        },
        &paths,
        "coverage-patch",
    )
    .unwrap();
    let head_eol_again = super::changed_lines_cached(
        Some(&session),
        root,
        ChangedLinesSpec {
            base: "HEAD~1",
            head: Some("HEAD"),
            ignore_whitespace_eol: true,
        },
        &paths,
        "coverage-patch",
    )
    .unwrap();
    assert!(head_eol.is_empty());
    assert!(Arc::ptr_eq(&head_eol, &head_eol_again));
    assert_eq!(head_strict.keys().collect::<Vec<_>>(), ["src/ws.mts"]);
    assert!(worktree_range.contains_key("src/worktree.mts"));

    let bad_head = changed_lines(
        root,
        ChangedLinesSpec {
            base: "HEAD~1",
            head: Some("nonexistent"),
            ignore_whitespace_eol: false,
        },
        &paths,
        "coverage-patch",
    )
    .err()
    .unwrap();
    assert!(bad_head
        .to_string()
        .contains("resolve coverage-patch diff head"));

    // Leading indentation edits must still count when ignore_whitespace_eol is enabled.
    std::fs::copy(
        suite.join("commit-2-indent").join("src").join("ws.mts"),
        root.join("src").join("ws.mts"),
    )
    .unwrap();
    let indent = changed_lines(
        root,
        ChangedLinesSpec {
            base: "HEAD",
            head: None,
            ignore_whitespace_eol: true,
        },
        &[root.join("src").join("ws.mts")],
        "coverage-patch",
    )
    .unwrap();
    assert_eq!(
        indent["src/ws.mts"]
            .added
            .iter()
            .copied()
            .collect::<Vec<_>>(),
        [5]
    );
}

#[test]
fn detects_renames_when_diffing_committed_head_range() {
    let fixture = materialize_saved_fixture(&fixture_source("rename-base"));
    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");

    let moved = root.join("moved.ts");
    std::fs::rename(root.join("original.ts"), &moved).unwrap();
    std::fs::copy(fixture_source("rename-patch").join("moved.ts"), &moved).unwrap();
    git_commit_all(root, "rename and edit");

    let changed = changed_lines(
        root,
        ChangedLinesSpec {
            base: "HEAD~1",
            head: Some("HEAD"),
            ignore_whitespace_eol: false,
        },
        &[moved],
        "coverage-patch",
    )
    .unwrap();
    assert_eq!(changed.len(), 1);
    assert_eq!(
        changed["moved.ts"].added.iter().copied().collect::<Vec<_>>(),
        [5]
    );
}

#[test]
fn rejects_invalid_worktree_pathspecs_instead_of_reporting_no_changes() {
    let fixture = materialize_saved_fixture(&fixture_source("base"));
    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");

    let error = changed_lines(
        root,
        ChangedLinesSpec::worktree("HEAD"),
        &[root.join("src/bad\0.ts")],
        "coverage-patch",
    )
    .err()
    .unwrap();
    assert!(error.is::<git2::Error>());
}
