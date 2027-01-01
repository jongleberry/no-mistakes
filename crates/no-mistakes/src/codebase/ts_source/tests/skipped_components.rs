// no-mistakes-disable-file test-correspondence: child module of ts_source/tests.rs covering discovery include fragments
use super::*;

#[test]
fn under_skipped_dir_matches_builtin_and_configured_components() {
    let extra = HashSet::from(["generated", "blocked/subtree"]);
    let root = Path::new("/repo");

    for dir in SKIP_DIRS {
        assert!(is_under_skipped_dir(
            root,
            &root.join("src").join(dir).join("main.mts"),
            &extra
        ));
    }
    assert!(is_under_skipped_dir(
        root,
        Path::new("/repo/src/generated/main.mts"),
        &extra
    ));
    assert!(is_under_skipped_dir(
        root,
        Path::new("/repo/blocked/subtree/main.mts"),
        &extra
    ));
    assert!(!is_under_skipped_dir(
        root,
        Path::new("/repo/src/blocked/subtree/main.mts"),
        &extra
    ));
    assert!(!is_under_skipped_dir(
        root,
        Path::new("/repo/src/distinct/main.mts"),
        &extra
    ));
    assert!(!is_under_skipped_dir(
        root,
        Path::new("/repo/src/blocked/other/main.mts"),
        &extra
    ));
    assert!(!is_under_skipped_dir(
        root,
        Path::new("/elsewhere/dist/main.mts"),
        &extra
    ));

    assert!(is_under_skipped_dir(
        Path::new("/repo/."),
        Path::new("/repo/src/dist/main.mts"),
        &extra
    ));
}
