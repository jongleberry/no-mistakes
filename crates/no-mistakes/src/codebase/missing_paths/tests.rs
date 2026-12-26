use super::unknown_paths;
use crate::test_support::{git_commit_all, materialize_missing_paths_fixture};
use std::collections::BTreeSet;
use std::path::Path;

fn unknown(root: &Path, paths: &[&str], base: Option<&str>) -> BTreeSet<String> {
    let paths = paths.iter().map(|path| root.join(path));
    unknown_paths(root, paths, base)
        .unwrap()
        .into_iter()
        .map(|path| path.strip_prefix(root).unwrap().display().to_string())
        .collect()
}

#[test]
fn git_knows_deleted_files_and_directories_but_not_typos() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    std::fs::rename(root.join(".github"), root.join("moved")).unwrap();

    let paths = [
        "src/b.ts",
        "src/new.ts",
        "src/staged.ts",
        "src/unstaged.ts",
        ".github/workflows",
        "src/bb.ts",
        "scr/b.ts",
        // A pathspec would match `src/staged.ts`.
        "src/stage?.ts",
    ];

    assert_eq!(
        unknown(root, &paths, None),
        ["scr/b.ts", "src/bb.ts", "src/stage?.ts"]
            .map(String::from)
            .into()
    );
}

#[test]
fn the_base_knows_a_file_that_an_earlier_commit_deleted() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    git_commit_all(root, "delete");
    let deleted = ["src/staged.ts"];

    assert_eq!(
        unknown(root, &deleted, None),
        ["src/staged.ts".into()].into()
    );
    assert!(unknown(root, &deleted, Some("HEAD~1")).is_empty());
    // An unknown base cannot vouch for the file, and is reported elsewhere.
    assert_eq!(unknown(root, &deleted, Some("no-such-branch")).len(), 1);
}

#[test]
fn classify_missing_paths_separates_earlier_deletions_from_typos() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    git_commit_all(root, "delete");
    let paths = [root.join("src/staged.ts"), root.join("scr/b.ts")];
    let classified = super::classify_missing_paths(root, paths, None).unwrap();
    assert_eq!(
        classified.warned,
        [(root.join("src/staged.ts"), super::DELETED_EARLIER_FILE)].into()
    );
    assert_eq!(classified.unknown, [root.join("scr/b.ts")].into());
    let from_sub = super::classify_missing_paths(
        &root.join("src"),
        [root.join("src/staged.ts"), root.join("src/nope.ts")],
        None,
    )
    .unwrap();
    assert_eq!(
        from_sub.warned,
        [(root.join("src/staged.ts"), super::DELETED_EARLIER_FILE)].into()
    );
    assert_eq!(from_sub.unknown, [root.join("src/nope.ts")].into());
}

#[test]
fn shallow_clone_marks_missing_paths_with_neutral_warning() {
    let fixture = materialize_missing_paths_fixture();
    let src = fixture.path();
    std::fs::remove_file(src.join("src/deleted_earlier.ts")).unwrap();
    git_commit_all(src, "delete earlier");
    let shallow_dir = tempfile::tempdir().unwrap();
    let dst = shallow_dir.path().join("repo");
    let clone = std::process::Command::new("git")
        .args(["clone", "-q", "--depth=1", "--no-local"])
        .arg(src)
        .arg(&dst)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    assert!(clone.status.success(), "{clone:?}");
    let shallow = std::process::Command::new("git")
        .current_dir(&dst)
        .args(["rev-parse", "--is-shallow-repository"])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(shallow.stdout).unwrap().trim(), "true");
    let rm = std::process::Command::new("git")
        .current_dir(&dst)
        .args(["rm", "-q", "src/b.ts"])
        .output()
        .unwrap();
    assert!(rm.status.success(), "{rm:?}");
    let paths = [
        dst.join("src/deleted_earlier.ts"),
        dst.join("scr/b.ts"),
        dst.join("src/b.ts"),
    ];
    let classified = super::classify_missing_paths(&dst, paths, None).unwrap();
    assert_eq!(
        classified.warned,
        [
            (
                dst.join("src/deleted_earlier.ts"),
                super::UNKNOWN_CHANGED_FILE
            ),
            (dst.join("scr/b.ts"), super::UNKNOWN_CHANGED_FILE),
        ]
        .into()
    );
    assert!(classified.unknown.is_empty());
}

#[test]
fn a_path_outside_the_root_is_looked_up_in_its_own_repository() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    let paths = ["staged.ts", "typo.ts"].map(|name| root.join("src").join(name));

    let unknown = unknown_paths(&root.join("moved"), paths, None).unwrap();

    assert_eq!(unknown, [root.join("src/typo.ts")].into());
}

fn run_git(root: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .current_dir(root)
        .args([
            "-c",
            "user.name=no-mistakes tests",
            "-c",
            "user.email=no-mistakes-tests@example.invalid",
        ])
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

#[test]
fn classify_missing_paths_finds_file_added_and_deleted_on_merged_branch() {
    let case = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/missing-paths");
    let fixture = crate::test_support::materialize_saved_fixture(&case.join("fixture"));
    let root = fixture.path();
    crate::test_support::git_init(root);
    git_commit_all(root, "base");
    run_git(root, &["checkout", "-q", "-b", "side"]);
    let fixture =
        crate::test_support::materialize_saved_fixture_into(&case.join("untracked"), fixture);
    let root = fixture.path();
    git_commit_all(root, "add on side");
    std::fs::remove_file(root.join("src/new.ts")).unwrap();
    git_commit_all(root, "delete on side");
    run_git(root, &["checkout", "-q", "-"]);
    run_git(
        root,
        &["merge", "-q", "--no-ff", "side", "-m", "merge side"],
    );

    let classified =
        super::classify_missing_paths(root, [root.join("src/new.ts"), root.join("scr/b.ts")], None)
            .unwrap();
    assert_eq!(
        classified.warned,
        [(root.join("src/new.ts"), super::DELETED_EARLIER_FILE)].into()
    );
    assert_eq!(classified.unknown, [root.join("scr/b.ts")].into());
}
