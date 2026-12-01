use super::check_with_files;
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

#[test]
fn disable_directive_audit_handles_empty_invalid_and_unresolvable_coverage_patch_scopes() {
    use crate::codebase::rules::disable_directive_audit::PreparedDisableDirectives;
    use crate::codebase::rules::source_store_for_files;

    let saved = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/coverage-patch/fixture/unchanged-scope/base");
    let repository = materialize_saved_fixture(&saved);
    let root = repository.path();
    let files = vec![
        root.join("src/changed.ts"),
        root.join("src/unchanged-directive.ts"),
    ];
    let sources = source_store_for_files(&files);

    // Not a Git repository -> diff scope fails gracefully without reading unchanged files.
    let config = load_v2_config(root, Some(&root.join("config.yml"))).unwrap();
    let prepared = PreparedDisableDirectives::prepare(root, &config, &files, &sources).unwrap();
    assert!(prepared.findings(&[]).is_empty());
    assert_eq!(sources.physical_read_count(), 0);

    // Empty file selection -> no reads.
    let prepared = PreparedDisableDirectives::prepare(root, &config, &[], &sources).unwrap();
    assert!(prepared.findings(&[]).is_empty());
    assert_eq!(sources.physical_read_count(), 0);

    // Disabled coverage-patch rule with invalid options -> skipped cleanly, no reads.
    let mut disabled = config.clone();
    disabled.rules[0].enabled = false;
    disabled.rules[0].options = serde_yaml::Value::Null;
    let prepared = PreparedDisableDirectives::prepare(root, &disabled, &files, &sources).unwrap();
    assert!(prepared.findings(&[]).is_empty());
    assert_eq!(sources.physical_read_count(), 0);
}
