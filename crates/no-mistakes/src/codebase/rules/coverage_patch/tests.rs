use crate::config::v2::load_v2_config;
use crate::test_support::materialize_saved_fixture;
use std::path::Path;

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
    assert!(super::changed_lines_for_paths(
        root,
        super::ChangedLinesSpec::worktree("HEAD"),
        &files,
        None,
    )
    .is_err());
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
