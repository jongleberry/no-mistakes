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
        classified.deleted_earlier,
        [root.join("src/staged.ts")].into()
    );
    assert_eq!(classified.unknown, [root.join("scr/b.ts")].into());
    let from_sub = super::classify_missing_paths(
        &root.join("src"),
        [root.join("src/staged.ts"), root.join("src/nope.ts")],
        None,
    )
    .unwrap();
    assert_eq!(
        from_sub.deleted_earlier,
        [root.join("src/staged.ts")].into()
    );
    assert_eq!(from_sub.unknown, [root.join("src/nope.ts")].into());
}

#[test]
fn a_path_outside_the_root_is_looked_up_in_its_own_repository() {
    let fixture = materialize_missing_paths_fixture();
    let root = fixture.path();
    let paths = ["staged.ts", "typo.ts"].map(|name| root.join("src").join(name));

    let unknown = unknown_paths(&root.join("moved"), paths, None).unwrap();

    assert_eq!(unknown, [root.join("src/typo.ts")].into());
}
