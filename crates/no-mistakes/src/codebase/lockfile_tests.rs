use super::*;
use crate::codebase::ts_resolver::catalog_membership_work::WORK;

#[test]
fn lockfile_detection_normalizes_each_visible_path_once() {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/unused-allow-string-locations");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    crate::test_support::git_init(&root);
    crate::test_support::git_add_all(&root);
    let visible = crate::codebase::ts_source::discover_visible_paths(&root);
    assert!(visible.len() > 1);

    WORK.set((0, 0));
    let lockfiles = detect_worktree_lockfiles(&root, &root, "HEAD", &visible).unwrap();
    assert_eq!(lockfiles, [root.join("pnpm-lock.yaml")]);
    assert_eq!(WORK.get().0, visible.len());
}
