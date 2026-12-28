use super::*;

fn dynamic_import_fixture() -> std::path::PathBuf {
    fixture("codebase-analysis/test-no-unmocked-dynamic-imports")
}

#[test]
fn filesystem_rule_ids_are_distinct() {
    let ids = [
        AGENTS_MD_MAX_SIZE,
        CSHARP_MAX_LINES_PER_FILE,
        RUST_MAX_LINES_PER_FILE,
        RUST_NO_INLINE_TESTS,
        RUST_NO_INLINE_ALLOWS,
        SWIFT_MAX_LINES_PER_FILE,
        NEXTJS_NO_API_ROUTES,
        NEXTJS_NO_CACHING,
        NEXTJS_REDIRECT_DESTINATIONS,
    ];
    for (index, id) in ids.iter().enumerate() {
        assert!(!ids[index + 1..].contains(id));
    }
}

#[test]
fn run_filesystem_rules_returns_empty_when_not_configured() {
    // A shared temporary directory can contain unrelated projects and build trees.
    assert!(run_filesystem_rules(
        &fixture("codebase-analysis/filesystem-rules/unconfigured"),
        None
    )
    .unwrap()
    .is_empty());
}

#[test]
fn run_filesystem_rules_execute_enabled_rules() {
    for (fixture_path, rule) in [
        (
            "codebase-analysis/filesystem-rules/agents-md-max-size",
            AGENTS_MD_MAX_SIZE,
        ),
        (
            "rules/csharp-max-lines-per-file/fail",
            CSHARP_MAX_LINES_PER_FILE,
        ),
        (
            "codebase-analysis/filesystem-rules/rust-max-lines-per-file",
            RUST_MAX_LINES_PER_FILE,
        ),
        (
            "codebase-analysis/filesystem-rules/rust-no-inline-tests",
            RUST_NO_INLINE_TESTS,
        ),
        ("rules/rust-no-inline-allows/fail", RUST_NO_INLINE_ALLOWS),
        (
            "rules/swift-max-lines-per-file/fail",
            SWIFT_MAX_LINES_PER_FILE,
        ),
    ] {
        let root = fixture(fixture_path);
        let findings = run_filesystem_rules(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
        assert!(findings.iter().any(|finding| finding.rule == rule));
    }
}

#[test]
fn run_filesystem_rules_applies_shared_suppression() {
    let root = fixture("rules/banned-renamed-files/fail");
    let findings = run_filesystem_rules(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>(),
        vec!["web/middleware.ts", "web/next-line/middleware.ts"]
    );
}

#[test]
fn run_filesystem_rules_with_files_executes_all_enabled_rust_rules() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/facts-and-filesystem/fixture");
    let findings = run_filesystem_rules_with_files(
        &root,
        Some(&root.join(".no-mistakes.yml")),
        &[root.join("src/lib.rs")],
    )
    .unwrap();
    assert!(findings.iter().any(|f| f.rule == RUST_MAX_LINES_PER_FILE));
    assert!(findings.iter().any(|f| f.rule == RUST_NO_INLINE_TESTS));
}

#[test]
fn run_check_with_facts_surfaces_invalid_tsconfig() {
    let root = dynamic_import_fixture();
    let error = run_check_with_facts(
        &root,
        None,
        Some(&root.join("nonexistent-tsconfig.json")),
        &crate::codebase::check_facts::CheckFactMap::default(),
    )
    .unwrap_err();
    assert!(format!("{error:#}").contains("nonexistent-tsconfig.json"));
}

#[test]
fn run_check_with_facts_returns_empty_when_no_codebase_rules_enabled() {
    let tmp = tempfile::tempdir().unwrap();
    let findings = run_check_with_facts(
        tmp.path(),
        None,
        None,
        &crate::codebase::check_facts::CheckFactMap::default(),
    )
    .unwrap();
    assert!(findings.is_empty());
}
