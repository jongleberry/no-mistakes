use super::changed_lines;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};
use std::path::Path;

#[test]
fn validates_repository_and_targets_before_reading_changed_lines() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let base = repository.join("test-cases/rules/coverage-patch/fixture/base");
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
