use crate::codebase::rules::coverage_patch::check_with_files;
use crate::config::v2::load_v2_config;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use std::os::unix::fs::symlink;
use std::path::Path;

#[test]
fn rejects_an_inventory_lcov_symlink_that_leaves_the_repository() {
    let saved =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/coverage-patch/fixture");
    let repository = materialize_saved_fixture(&saved.join("base"));
    let external = materialize_saved_fixture(&saved.join("base"));
    let root = repository.path();
    git_init(root);
    git_commit_all(root, "base");
    let changed = root.join("src/main.ts");
    std::fs::copy(saved.join("patch/src/main.ts"), &changed).unwrap();
    let report = root.join("first.lcov");
    std::fs::remove_file(&report).unwrap();
    symlink(external.path().join("first.lcov"), &report).unwrap();

    let config = load_v2_config(root, Some(&root.join("strict.yml"))).unwrap();
    let error = check_with_files(root, &config, &[changed, report]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "coverage-patch: LCOV report first.lcov is missing or outside the repository"
    );
}
