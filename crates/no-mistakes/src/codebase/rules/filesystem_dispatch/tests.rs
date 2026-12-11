use super::*;

mod fixture_config;
use fixture_config::prepared_rules;

/// Cover all dispatch branches with the saved workflow and test file.
#[test]
fn dispatch_with_files_covers_all_rule_branches() {
    let (fixture, config_path) = prepared_rules(FILESYSTEM_RULE_IDS);
    let files = [
        ".github/workflows/ci.yml",
        "vitest.default-excludes.config.ts",
        "vitest.default-excludes.config.test.ts",
    ]
    .map(|path| fixture.path().join(path));
    let findings =
        run_filesystem_rules_with_files(fixture.path(), Some(&config_path), &files).unwrap();
    assert!(
        findings.is_empty(),
        "clean minimal workflow fixture should produce no findings: {findings:?}"
    );
}

/// Cover all dispatch branches via `run_filesystem_rules`.
/// Each rule's own `check()` fn is called; with an empty/non-git directory
/// discover_files returns nothing, so no findings are emitted.
#[test]
fn dispatch_standalone_covers_all_rule_branches() {
    let (fixture, config_path) = prepared_rules(FILESYSTEM_RULE_IDS);
    let findings = run_filesystem_rules(fixture.path(), Some(&config_path)).unwrap();
    assert!(
        findings.is_empty(),
        "empty directory should produce no findings: {findings:?}"
    );
}

mod coverage;
mod prepared_inputs;
mod source_session;
mod standalone;

#[cfg(feature = "test-instrumentation")]
#[test]
fn duplicate_body_standalone_filesystem_rules_share_comment_and_body_parse() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-duplicate-bodies/review/comments")
        .canonicalize()
        .unwrap();
    crate::ast::begin_parse_count(&root);
    let findings = run_filesystem_rules(&root, None).unwrap();
    let counts = crate::ast::finish_parse_count(&root);
    assert!(findings
        .iter()
        .any(|finding| finding.rule == "test-no-duplicate-bodies"));
    assert_eq!(
        counts.get(&root.join("comments.test.js")),
        Some(&1),
        "{counts:?}"
    );
}
