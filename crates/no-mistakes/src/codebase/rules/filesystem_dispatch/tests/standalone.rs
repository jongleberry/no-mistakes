use super::*;

#[test]
fn standalone_filesystem_rules_share_one_discovered_file_list() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/facts-and-filesystem/fixture");
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let config = root.join(".no-mistakes.yml");

    let loaded = crate::config::v2::load_v2_config(&root, Some(&config)).unwrap();
    let preserved_roots =
        preserved::filesystem_rule_target_roots(&root, &loaded, FILESYSTEM_RULE_IDS).unwrap();
    let files = crate::codebase::ts_source::discover_files_preserving_roots(
        &root,
        &loaded.filesystem.skip_directories,
        &preserved_roots,
    );
    let expected = run_filesystem_rules_with_files(&root, Some(&config), &files).unwrap();
    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();

    let rules: Vec<&str> = findings
        .iter()
        .map(|finding| finding.rule.as_str())
        .collect();
    assert_eq!(
        rules,
        vec![RUST_MAX_LINES_PER_FILE, RUST_NO_INLINE_TESTS],
        "expected both enabled filesystem rules to run with deterministic output: {findings:#?}"
    );
    assert_eq!(
        findings, expected,
        "standalone dispatch should match one shared pre-discovered file list"
    );
}

#[test]
fn standalone_filesystem_rules_preserve_project_roots_under_skipped_dirs() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/filesystem-dispatch/project-under-skipped-dir/fixture");
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let config = root.join(".no-mistakes.yml");

    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, RUST_NO_INLINE_TESTS);
    assert_eq!(findings[0].file, "fixtures/app/src/lib.rs");
}

#[test]
fn forbidden_workspace_closure_preserves_repo_workspace_for_project_rules() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/filesystem-dispatch/forbidden-workspace-project-root/fixture",
    );
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let config = root.join(".no-mistakes.yml");

    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, FORBIDDEN_WORKSPACE_CLOSURE);
    assert_eq!(findings[0].file, "packages/domain/package.json");
    assert_eq!(
        findings[0].import.as_deref(),
        Some("@acme/app -> @acme/domain -> @acme/secret")
    );
}

#[test]
fn combined_rust_rules_emit_all_configured_findings() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/filesystem-dispatch/rust-combined/fixture");
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let config = root.join(".no-mistakes.yml");

    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();
    let rules: Vec<&str> = findings
        .iter()
        .map(|finding| finding.rule.as_str())
        .collect();

    assert_eq!(
        rules,
        vec![
            RUST_MAX_LINES_PER_FILE,
            RUST_NO_INLINE_ALLOWS,
            RUST_NO_INLINE_TESTS,
        ],
        "{findings:#?}"
    );
    assert!(findings.iter().all(|finding| finding.file == "src/lib.rs"));
}
